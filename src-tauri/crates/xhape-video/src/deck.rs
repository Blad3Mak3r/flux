use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use xhape_capture::{Capture, Request};
use xhape_project::playhead::Tick;

use xhape_project::generator::{Generator, LiveRate, LiveSize};
use xhape_project::graph::{Library, NodeMedia, Patch};
use xhape_project::mapping::Rect;
use xhape_project::vj::Vj;
use xhape_project::{Timeline, TrackKind, VideoFit};
use xhape_svg::Svg;

use crate::decode::Frame;
use crate::generate::{self, Moment};
use crate::grid::GridPlay;
use crate::layers::{Cue, Layer, layers, upcoming};
use crate::mapping::Rate;
use crate::player::{DecodeTiming, PlayerState, VideoPlayer};
use crate::still::{SVG_RATE, open_svg};

/// How far ahead a clip's file is opened and its first frame decoded: two seconds at 30 fps.
pub const PRELOAD_FRAMES: u64 = 60;

/// How many pictures of a generator clip the deck keeps.
const KEPT_PICTURES: usize = 4;

/// How many players of clips that stopped playing stay open, so that launching one again is
/// instant. Each holds a decoder (and, hardware decoding, GPU memory); the least recently stopped
/// is closed beyond this.
const WARM_PLAYERS: usize = 8;

/// The longest side an SVG is drawn at: a texture's limit.
const SVG_LONGEST: f32 = 8192.0;

/// Gives the file on disk of a video asset id.
type Resolve = Box<dyn Fn(&str) -> Option<PathBuf> + Send>;

/// A layer and the picture for it.
#[derive(Debug, Clone)]
pub struct Shown {
    pub layer: Layer,
    /// The newest frame its player decoded. Right after a seek or a jump it can still be an
    /// earlier one, or `None` before the first; `frame.index == layer.frame` once it has caught up.
    pub frame: Option<Arc<Frame>>,
    /// The graph that produces the layer on the GPU, if it is available.
    pub graph: Option<xhape_project::graph::Patch>,
    /// The picture of each media node of `graph`, by node id.
    pub media: Vec<ShownMedia>,
}

/// What a media node of a graph shows in a frame.
#[derive(Debug, Clone)]
pub struct ShownMedia {
    pub node: String,
    /// `None` shows nothing: no media, an offline file or a device that is not connected.
    pub frame: Option<Arc<Frame>>,
}

/// The pictures of files the graph editor's preview decoded, by asset and offset, which it keeps
/// so it does not decode them on every tick.
pub type Stills = HashMap<(String, u32), Arc<Frame>>;

/// A file the preview needs a picture of that is not in its [`Stills`]: decode it with
/// [`decode_still`], off the deck's lock, then store it under `(asset, offset.to_bits())`.
#[derive(Debug, Clone)]
pub struct StillWanted {
    /// The media node it is for.
    pub node: String,
    pub asset: String,
    pub offset: f32,
    pub path: PathBuf,
}

/// The picture of the file at `path` at `offset` seconds: a video's frame there, or an image's.
pub fn decode_still(path: &std::path::Path, offset: f32) -> Option<Frame> {
    if xhape_svg::is_svg(path) {
        return crate::still::first_frame(path, 1920).ok();
    }
    let mut file = crate::decode::VideoFile::open(path).ok()?;
    let info = file.info().clone();
    file.frame(media_frame(0.0, 1.0, offset, info.rate, info.frames))
        .ok()
}

/// What a clip's media node is kept under: players, pictures and text are keyed by clip id, so a
/// node's own is the clip's with the node's id.
fn media_key(clip: &str, node: &str) -> String {
    format!("{clip}/{node}")
}

/// Whether `key` is of the clip `clip` or of one of its media nodes.
fn belongs(key: &str, clip: &str) -> bool {
    key == clip
        || key
            .strip_prefix(clip)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The (key, asset id) of each media node of the graph clips of `clips` that shows a file.
fn media_assets(graphs: &Library, clips: &[&xhape_project::vj::Clip]) -> Vec<(String, String)> {
    let mut assets = Vec::new();
    for clip in clips {
        let Some(Generator::Graph { patch, .. }) = &clip.generator else {
            continue;
        };
        for node in graphs.generator(patch).iter().flat_map(|p| p.media_nodes()) {
            if let Some(NodeMedia::Asset { asset }) = &node.media {
                assets.push((media_key(&clip.id, &node.id), asset.clone()));
            }
        }
    }
    assets
}

/// The frame of a video of `frames` at `rate` that a media node shows `seconds` after its clip
/// started, the video looping on that time made `speed` times faster and `offset` seconds later.
fn media_frame(seconds: f64, speed: f32, offset: f32, rate: Rate, frames: u64) -> u64 {
    if frames <= 1 || rate.num == 0 || rate.den == 0 {
        return 0;
    }
    let length = crate::grid::video_seconds(rate, frames);
    let at = (seconds * f64::from(speed) + f64::from(offset)).rem_euclid(length);
    // A little over, so that a place that is a whole frame in theory is not the frame before it.
    (((at / length) * frames as f64 + 1e-6).floor() as u64).min(frames - 1)
}

/// Where one open clip is decoded, with what is needed to say which file it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerDecoding {
    pub clip: String,
    /// The file's name, or the asset id when it has no path.
    pub file: String,
    pub codec: String,
    pub profile: Option<String>,
    pub width: u32,
    pub height: u32,
    pub decoding: crate::Decoding,
}

/// A clip's [`PlayerDecoding`] with how long its frames took to decode since the last read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerTiming {
    pub player: PlayerDecoding,
    pub timing: DecodeTiming,
}

/// Turns where the transport is into pictures: it keeps a decoding player for each clip that is
/// showing or about to, asks each for the frame the position maps to, and closes the rest. Every
/// call is driven by the engine position, never by a timer of its own, so seek, stop and loops stay
/// locked to the clock.
pub struct VideoDeck {
    resolve: Resolve,
    /// One player per clip id, so two clips of the same file never fight over one decoder.
    players: HashMap<String, VideoPlayer>,
    /// One parsed SVG per clip id, with the picture last drawn of it: an SVG is drawn again, as
    /// vectors, only when the size it covers changes.
    svgs: HashMap<String, SvgClip>,
    /// Clips whose file could not be opened, kept so it is not retried on every call.
    failed: HashMap<String, PathBuf>,
    /// The last few pictures of each generator clip shown, made again only when it changes. More
    /// than one, so that screens asking a moment apart for a modulated generator, and the monitor
    /// and the screens, find the picture another of them made instead of making it again.
    generated: HashMap<String, VecDeque<Arc<Frame>>>,
    /// The open live inputs by device name, one for all the clips that show the same device. A
    /// device is closed when no clip shown uses it.
    lives: HashMap<String, Live>,
    /// Players of clips that stopped playing, still open, the least recently stopped first, by clip id.
    idle: VecDeque<(String, VideoPlayer)>,
    /// Takes the players that are no longer wanted to a thread that drops them: dropping one waits
    /// for its decoding thread, which must not happen on the render path.
    closer: Sender<VideoPlayer>,
    /// The last picture of each grid layer's video, by layer id, to show while the clip launched
    /// on it is still opening.
    held: HashMap<String, Shown>,
}

/// An SVG clip: the drawing and the picture of it at the size it covers now.
struct SvgClip {
    asset: String,
    svg: Svg,
    /// The pixel size of `frame`.
    size: (u32, u32),
    frame: Option<Arc<Frame>>,
}

impl SvgClip {
    /// The picture of the drawing as `fit` and `scale` size it into a composition of `composition`
    /// pixels, drawn again only when that size is not the last one. Its `index` counts the
    /// drawings, so the screens know when it is new.
    fn picture(&mut self, composition: (u32, u32), fit: VideoFit, scale: f32) -> Arc<Frame> {
        // Without a composition (a timeline's cue) it is drawn for full HD.
        let (cw, ch) = match composition {
            (0, _) | (_, 0) => (1920.0, 1080.0),
            (w, h) => (w as f32, h as f32),
        };
        let (w, h) = self.svg.size();
        let (width, height, scale) = match fit {
            VideoFit::Fit => {
                let s = (cw / w).min(ch / h);
                (w * s, h * s, scale)
            }
            VideoFit::Fill => {
                let s = (cw / w).max(ch / h);
                (w * s, h * s, scale)
            }
            VideoFit::Stretch => (cw, ch, scale),
            VideoFit::None => (w, h, scale),
        };
        let scale = if scale.is_finite() {
            scale.max(0.0)
        } else {
            1.0
        };
        let (width, height) = (width * scale, height * scale);
        let cap = (SVG_LONGEST / width.max(height)).min(1.0);
        let size = (
            ((width * cap).round() as u32).max(1),
            ((height * cap).round() as u32).max(1),
        );
        if let Some(frame) = self.frame.as_ref().filter(|_| self.size == size) {
            return Arc::clone(frame);
        }
        let index = self.frame.as_ref().map_or(0, |frame| frame.index + 1);
        let frame = Arc::new(Frame {
            texture: None,
            index,
            width: size.0,
            height: size.1,
            rgba: self.svg.rasterise(size.0, size.1, fit != VideoFit::Stretch),
            alpha: true,
        });
        self.size = size;
        self.frame = Some(Arc::clone(&frame));
        frame
    }
}

/// The rate and length the layers are made from, of the video or SVG of `asset` that is open.
fn probe_of(
    players: &HashMap<String, VideoPlayer>,
    svgs: &HashMap<String, SvgClip>,
    asset: &str,
) -> Option<(Rate, u64)> {
    players
        .values()
        .filter(|player| player.asset() == asset)
        .find_map(|player| player.info())
        .map(|info| (info.rate, info.frames))
        .or_else(|| {
            svgs.values()
                .any(|svg| svg.asset == asset)
                .then_some((SVG_RATE, 1))
        })
}

/// A live input and the newest of its pictures made into a [`Frame`].
struct Live {
    capture: Capture,
    /// The format asked, to open it again when a clip asks another.
    request: Request,
    frame: Option<Arc<Frame>>,
}

/// The format a live input clip asks of its device.
fn request(size: LiveSize, rate: LiveRate) -> Request {
    Request {
        size: size.pixels(),
        rate: rate.option(),
    }
}

impl VideoDeck {
    /// `resolve` gives the file on disk of a video asset id, `None` when there is none.
    pub fn new(resolve: impl Fn(&str) -> Option<PathBuf> + Send + 'static) -> Self {
        let (closer, closing) = mpsc::channel::<VideoPlayer>();
        // Ends when the deck is dropped and its sender with it. If it cannot start, sending fails
        // and the player is dropped where it was sent from.
        let _ = std::thread::Builder::new()
            .name("xhape-video-close".into())
            .spawn(move || closing.iter().for_each(drop));
        Self {
            resolve: Box::new(resolve),
            players: HashMap::new(),
            svgs: HashMap::new(),
            failed: HashMap::new(),
            generated: HashMap::new(),
            lives: HashMap::new(),
            idle: VecDeque::new(),
            closer,
            held: HashMap::new(),
        }
    }

    /// Where the open clips are decoded: the GPU device when any of them decodes on one,
    /// `Some(Software)` when they all decode on the CPU, and `None` with no clip open.
    pub fn decoding(&self) -> Option<crate::Decoding> {
        use crate::Decoding::Software;
        let mut all = self
            .players
            .values()
            .filter(|player| player.info().is_some())
            .map(VideoPlayer::decoding)
            .peekable();
        all.peek()?;
        Some(all.find(|d| *d != Software).unwrap_or(Software))
    }

    /// Where each open clip is decoded, for the app to log; the deck itself never does.
    pub fn players_decoding(&self) -> Vec<PlayerDecoding> {
        self.describe_players(|_| ())
            .into_iter()
            .map(|(player, ())| player)
            .collect()
    }

    /// Each open clip with the decode timing since the last call (which resets it), for the app
    /// to log; the deck itself never does.
    pub fn take_decode_timings(&self) -> Vec<PlayerTiming> {
        self.describe_players(|player| player.stats().take_timing())
            .into_iter()
            .map(|(player, timing)| PlayerTiming { player, timing })
            .collect()
    }

    fn describe_players<T>(&self, extra: impl Fn(&VideoPlayer) -> T) -> Vec<(PlayerDecoding, T)> {
        let mut all: Vec<_> = self
            .players
            .iter()
            .filter_map(|(clip, player)| {
                let info = player.info()?;
                let described = PlayerDecoding {
                    clip: clip.clone(),
                    file: (self.resolve)(player.asset())
                        .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
                        .unwrap_or_else(|| player.asset().to_owned()),
                    codec: info.codec.clone(),
                    profile: info.profile.clone(),
                    width: info.width,
                    height: info.height,
                    decoding: player.decoding(),
                };
                Some((described, extra(player)))
            })
            .collect();
        all.sort_by(|a, b| a.0.clip.cmp(&b.0.clip));
        all
    }

    /// The layers to draw for `cue`, topmost first. Call it for every picture the outputs draw.
    pub fn show(&mut self, timeline: &Timeline, cue: Cue) -> Vec<Shown> {
        if let Cue::At(position) = cue {
            self.keep_players_near(timeline, position);
        }
        let (players, svgs) = (&self.players, &self.svgs);
        let probe = |asset: &str| probe_of(players, svgs, asset);
        let shown = layers(timeline, cue, &probe);
        if let Cue::At(position) = cue {
            for next in upcoming(timeline, position, PRELOAD_FRAMES, &probe) {
                if let Some(player) = self.players.get(&next.clip) {
                    player.request(next.frame);
                }
            }
        }
        self.pictures(shown, (0, 0), &Default::default(), &[])
    }

    /// Asks each layer's player for its frame and pairs the layer with the newest one decoded.
    /// A generator's layer gets the picture it makes at its time, for a composition of `size`.
    fn pictures(
        &mut self,
        shown: Vec<Layer>,
        size: (u32, u32),
        graphs: &xhape_project::graph::Library,
        outlines: &[(String, Rect)],
    ) -> Vec<Shown> {
        self.generated
            .retain(|key, _| shown.iter().any(|layer| belongs(key, &layer.clip)));
        let graph_of = |layer: &Layer| match &layer.generator {
            Some(Generator::Graph { patch, .. }) => graphs.generator(patch),
            _ => None,
        };
        // The devices the media nodes of the graphs shown read, asked for in the default format.
        let graph_devices: Vec<String> = shown
            .iter()
            .filter_map(graph_of)
            .flat_map(Patch::media_nodes)
            .filter_map(|node| match &node.media {
                Some(NodeMedia::Live { device }) => Some(device.clone()),
                _ => None,
            })
            .collect();
        self.lives.retain(|device, live| {
            (graph_devices.contains(device)
                && live.request == request(Default::default(), Default::default()))
                || shown.iter().any(|layer| match &layer.generator {
                    Some(Generator::LiveInput {
                        device: d,
                        size: asked,
                        rate,
                    }) => d == device && request(*asked, *rate) == live.request,
                    _ => false,
                })
        });
        shown
            .into_iter()
            .map(|layer| {
                let frame = match &layer.generator {
                    Some(Generator::Graph { .. }) => None,
                    Some(Generator::LiveInput {
                        device,
                        size: asked,
                        rate,
                    }) => self.live(device, request(*asked, *rate), size),
                    Some(generator) => {
                        let moment = Moment {
                            elapsed: Duration::from_millis(layer.frame),
                            beats: layer.beats,
                            size,
                            outlines,
                        };
                        self.generate(&layer.clip, generator, moment)
                    }
                    None => match self.svgs.get_mut(&layer.clip) {
                        Some(svg) => Some(svg.picture(size, layer.fit, layer.clip_transform.scale)),
                        None => self.players.get(&layer.clip).and_then(|player| {
                            player.request(layer.frame);
                            player.latest()
                        }),
                    },
                };
                let (graph, media) = match &layer.generator {
                    Some(Generator::Graph { patch, values }) => {
                        let graph = graphs.generator(patch).cloned();
                        let media = graph
                            .as_ref()
                            .map(|graph| {
                                let time = (layer.frame, layer.beats);
                                self.media(&layer.clip, time, (graph, values), size, None)
                            })
                            .unwrap_or_default();
                        (graph, media)
                    }
                    _ => (None, Vec::new()),
                };
                Shown {
                    layer,
                    frame,
                    graph,
                    media,
                }
            })
            .collect()
    }

    /// The picture of each media node of `graph`, the generator graph of `layer`, whose own
    /// values of the graph's controls are `values`.
    ///
    /// `time` is the milliseconds since the clip was launched and the beats. With `still`, as in the
    /// editor's preview, a file shows its picture at the node's offset, and a device only if a clip
    /// has it open already.
    fn media(
        &mut self,
        clip: &str,
        (millis, beats): (u64, f64),
        (graph, values): (&Patch, &std::collections::BTreeMap<String, f32>),
        size: (u32, u32),
        mut still: Option<(&Stills, &mut Vec<StillWanted>)>,
    ) -> Vec<ShownMedia> {
        // A graph's time is the milliseconds since its clip was launched.
        let seconds = millis as f64 / 1000.0;
        graph
            .media_nodes()
            .into_iter()
            .map(|node| {
                let number = |name: &str, default: f32| {
                    values
                        .get(&format!("{}.{name}", node.id))
                        .or_else(|| node.values.get(name))
                        .copied()
                        .unwrap_or(default)
                };
                let key = media_key(clip, &node.id);
                let frame = match &node.media {
                    Some(NodeMedia::Asset { asset }) if still.is_some() => {
                        let offset = number("offset", 0.0);
                        still.as_mut().and_then(|(cache, wanted)| {
                            if let Some(kept) = cache.get(&(asset.clone(), offset.to_bits())) {
                                return Some(Arc::clone(kept));
                            }
                            if let Some(path) = (self.resolve)(asset) {
                                wanted.push(StillWanted {
                                    node: node.id.clone(),
                                    asset: asset.clone(),
                                    offset,
                                    path,
                                });
                            }
                            None
                        })
                    }
                    Some(NodeMedia::Asset { .. }) => {
                        let (speed, offset) = (number("speed", 1.0), number("offset", 0.0));
                        self.asset_frame(&key, (seconds, speed, offset), size)
                    }
                    Some(NodeMedia::Live { device }) if still.is_some() => {
                        self.lives.get(device).and_then(|live| live.frame.clone())
                    }
                    Some(NodeMedia::Live { device }) => self.graph_live(device, size),
                    Some(text @ NodeMedia::Text { .. }) => text.text_block().and_then(|block| {
                        let moment = Moment {
                            elapsed: Duration::from_millis(millis),
                            beats,
                            size,
                            outlines: &[],
                        };
                        self.generate(&key, &block, moment)
                    }),
                    None => None,
                };
                ShownMedia {
                    node: node.id.clone(),
                    frame,
                }
            })
            .collect()
    }

    /// The pictures of the media nodes of `graph` as the graph editor's preview shows them, for a
    /// composition of `size` pixels: nothing plays, so a file shows its picture at the node's offset,
    /// from `stills`. What is not there is returned to decode off this deck's lock (a device shows
    /// only if a clip has it open already).
    pub fn preview_media(
        &mut self,
        graph: &Patch,
        size: (u32, u32),
        stills: &Stills,
    ) -> (Vec<ShownMedia>, Vec<StillWanted>) {
        let mut wanted = Vec::new();
        let media = self.media(
            "preview",
            (0, 0.0),
            (graph, &Default::default()),
            size,
            Some((stills, &mut wanted)),
        );
        (media, wanted)
    }

    /// The picture of the file the media node under `key` plays, for `(seconds, speed, offset)`
    /// (see [`media_frame`]); `None` while its file is offline or has no picture yet.
    fn asset_frame(
        &mut self,
        key: &str,
        (seconds, speed, offset): (f64, f32, f32),
        size: (u32, u32),
    ) -> Option<Arc<Frame>> {
        if let Some(svg) = self.svgs.get_mut(key) {
            return Some(svg.picture(size, VideoFit::Fit, 1.0));
        }
        let player = self.players.get(key)?;
        let info = player.info()?;
        player.request(media_frame(seconds, speed, offset, info.rate, info.frames));
        player.latest()
    }

    /// The newest picture of the live input `device` for a media node of a graph, opening it if no
    /// clip showed it yet; `None` while it has none, which a graph shows as nothing.
    fn graph_live(&mut self, device: &str, fit: (u32, u32)) -> Option<Arc<Frame>> {
        if device.is_empty() {
            return None;
        }
        self.live(device, request(Default::default(), Default::default()), fit);
        self.lives.get(device)?.frame.clone()
    }

    /// The newest picture of the live input `device`, opening it if no clip showed it yet; black
    /// while it has none (no device chosen, not connected, or the first picture not here yet).
    fn live(&mut self, device: &str, request: Request, fit: (u32, u32)) -> Option<Arc<Frame>> {
        let none = Generator::LiveInput {
            device: device.to_owned(),
            size: Default::default(),
            rate: Default::default(),
        };
        let black = || {
            let moment = Moment {
                elapsed: Duration::ZERO,
                beats: 0.0,
                size: (0, 0),
                outlines: &[],
            };
            Some(Arc::new(generate::picture(&none, 0, moment)))
        };
        if device.is_empty() {
            return black();
        }
        // Without a composition (a timeline's cue) a picture is kept to full HD.
        let fit = if fit == (0, 0) { (1920, 1080) } else { fit };
        let live = self.lives.entry(device.to_owned()).or_insert_with(|| Live {
            capture: Capture::start(device, request, fit),
            request,
            frame: None,
        });
        live.capture.fit(fit);
        if let Some(new) = live.capture.latest() {
            // The index tells the screens a picture is new: the capture's own, which counts up.
            let current = live.frame.as_ref().map(|f| f.index);
            if current != Some(new.index) {
                live.frame = Some(Arc::new(Frame {
                    texture: None,
                    index: new.index,
                    width: new.width,
                    height: new.height,
                    rgba: new.rgba.clone(),
                    alpha: false,
                }));
            }
        }
        live.frame.clone().or_else(black)
    }

    /// The picture of `generator`, the clip `clip`, at `moment`.
    fn generate(
        &mut self,
        clip: &str,
        generator: &Generator,
        moment: Moment<'_>,
    ) -> Option<Arc<Frame>> {
        let index = generate::index(generator, moment)?;
        let made = self.generated.entry(clip.to_owned()).or_default();
        if let Some(frame) = made.iter().find(|f| f.index == index) {
            return Some(Arc::clone(frame));
        }
        let frame = Arc::new(generate::picture(generator, index, moment));
        if made.len() >= KEPT_PICTURES {
            made.pop_front();
        }
        made.push_back(Arc::clone(&frame));
        Some(frame)
    }

    /// The layers of the VJ grid to draw `now` on the grid's clock, topmost first, in a composition
    /// of `size` pixels: it keeps a player for each clip playing and closes the rest. `outlines` are
    /// the slices an outline generator draws, as [`xhape_project::mapping::outline_inputs`] gives them.
    pub fn show_grid(
        &mut self,
        vj: &Vj,
        play: &GridPlay,
        now: Tick,
        size: (u32, u32),
        outlines: &[(String, Rect)],
    ) -> Vec<Shown> {
        let mut playing = play.clips(vj, now.time);
        let media = media_assets(&vj.graphs, &play.graph_clips(vj, now.time));
        playing.extend(
            media
                .iter()
                .map(|(key, asset)| (key.as_str(), asset.as_str())),
        );
        self.keep_players(&playing);
        let (players, svgs) = (&self.players, &self.svgs);
        let probe = |asset: &str| probe_of(players, svgs, asset);
        let shown = play.layers(vj, now, &probe);
        let mut shown = self.pictures(shown, size, &vj.graphs, outlines);
        self.held.retain(|id, _| play.playing().contains_key(id));
        let waiting = self.waiting_layers(play);
        let order: Vec<&str> = vj.layers.iter().rev().map(|l| l.id.as_str()).collect();
        self.hold(&mut shown, &order, &waiting);
        shown
    }

    /// The layers of `play` whose clip was launched but has no picture yet: its player is still
    /// opening or has not decoded its first frame (a clip that failed to open is not waiting).
    fn waiting_layers<'a>(&self, play: &'a GridPlay) -> Vec<&'a str> {
        play.playing()
            .iter()
            .filter(|(_, launched)| {
                let player = launched.clip.as_ref().and_then(|c| self.players.get(c));
                player.is_some_and(|player| {
                    player.state() != PlayerState::Failed
                        && player.latest().is_none()
                        && player.stats().errors.load(Ordering::Relaxed) == 0
                })
            })
            .map(|(layer, _)| layer.as_str())
            .collect()
    }

    /// Remembers the picture of each video layer in `shown` (topmost first, in the order of
    /// `order`, the layers' ids topmost first) and, for each layer of `waiting` that shows no
    /// picture, puts the remembered one back in its place, so a launch does not flash the layer
    /// empty.
    fn hold(&mut self, shown: &mut Vec<Shown>, order: &[&str], waiting: &[&str]) {
        for item in shown.iter() {
            if item.layer.generator.is_none() && item.frame.is_some() {
                self.held.insert(item.layer.track.clone(), item.clone());
            }
        }
        for &layer in waiting {
            if shown
                .iter()
                .any(|item| item.layer.track == layer && item.frame.is_some())
            {
                continue;
            }
            let Some(held) = self.held.get(layer) else {
                continue;
            };
            shown.retain(|item| item.layer.track != layer);
            let place = |id: &str| order.iter().position(|o| *o == id);
            let at = shown
                .iter()
                .position(|item| place(&item.layer.track) > place(layer))
                .unwrap_or(shown.len());
            shown.insert(at, held.clone());
        }
    }

    /// Tries again the clips whose file failed to open: it may have been relinked.
    pub fn retry_failed(&mut self) {
        self.failed.clear();
        // A relinked file would be played from the old player.
        while let Some((_, player)) = self.idle.pop_front() {
            self.close(player);
        }
    }

    /// Drops `player` on the closing thread.
    fn close(&self, player: VideoPlayer) {
        let _ = self.closer.send(player);
    }

    /// Clips whose file failed to open, with the path tried, for Show check to report.
    pub fn failed(&self) -> impl Iterator<Item = (&str, &PathBuf)> {
        self.failed.iter().map(|(clip, path)| (clip.as_str(), path))
    }

    /// Opens a player for every clip that shows at `position` or starts within the preload window,
    /// and closes the others.
    fn keep_players_near(&mut self, timeline: &Timeline, position: u64) {
        let near: Vec<(&str, &str)> = timeline
            .tracks
            .iter()
            .filter(|track| !track.muted)
            .filter_map(|track| match &track.kind {
                TrackKind::Video { clips } => Some(clips),
                _ => None,
            })
            .flatten()
            .filter(|clip| {
                let started = clip.start <= position + PRELOAD_FRAMES;
                let ended = clip
                    .length
                    .is_some_and(|length| clip.start + length <= position);
                started && !ended
            })
            .map(|clip| (clip.id.as_str(), clip.asset.as_str()))
            .collect();
        self.keep_players(&near);
    }

    /// Keeps a player for each `(clip, asset)`: one taken back from the idle ones when there is,
    /// else a new one that opens in the background. The players no longer wanted stay open, idle,
    /// up to [`WARM_PLAYERS`]. Nothing here waits for FFmpeg.
    fn keep_players(&mut self, near: &[(&str, &str)]) {
        let gone: Vec<String> = self
            .players
            .keys()
            .filter(|clip| !near.iter().any(|(id, _)| id == clip))
            .cloned()
            .collect();
        for clip in gone {
            if let Some(player) = self.players.remove(&clip) {
                self.park(clip, player);
            }
        }
        self.svgs
            .retain(|clip, _| near.iter().any(|(id, _)| id == clip));
        for &(clip, asset) in near {
            if let Some(player) = self.players.get(clip) {
                if player.state() == PlayerState::Failed
                    && let Some(player) = self.players.remove(clip)
                {
                    self.failed.insert(clip.to_owned(), player.path().clone());
                    self.close(player);
                }
                continue;
            }
            if self.svgs.contains_key(clip) || self.failed.contains_key(clip) {
                continue;
            }
            if let Some(player) = self.take_idle(clip, asset) {
                self.players.insert(clip.to_owned(), player);
                continue;
            }
            let Some(path) = (self.resolve)(asset) else {
                self.failed.insert(clip.to_owned(), PathBuf::new());
                continue;
            };
            if xhape_svg::is_svg(&path) {
                match open_svg(&path) {
                    Ok(svg) => {
                        self.svgs.insert(
                            clip.to_owned(),
                            SvgClip {
                                asset: asset.to_owned(),
                                svg,
                                size: (0, 0),
                                frame: None,
                            },
                        );
                    }
                    Err(_) => {
                        self.failed.insert(clip.to_owned(), path);
                    }
                }
                continue;
            }
            match VideoPlayer::start(&path) {
                Ok(player) => {
                    self.players
                        .insert(clip.to_owned(), player.for_asset(asset));
                }
                Err(_) => {
                    self.failed.insert(clip.to_owned(), path);
                }
            }
        }
    }

    /// Keeps `player`, of the clip `clip` that stopped, open and idle; the oldest idle ones beyond
    /// [`WARM_PLAYERS`] are closed, and so is one that failed to open.
    fn park(&mut self, clip: String, player: VideoPlayer) {
        if player.state() == PlayerState::Failed {
            return self.close(player);
        }
        if let Some(old) = self.idle.iter().position(|(id, _)| *id == clip) {
            let (_, old) = self.idle.remove(old).expect("the position was just found");
            self.close(old);
        }
        self.idle.push_back((clip, player));
        while self.idle.len() > WARM_PLAYERS {
            if let Some((_, oldest)) = self.idle.pop_front() {
                self.close(oldest);
            }
        }
    }

    /// The idle player of `clip` that plays `asset`, with no picture of where it stopped. An idle
    /// player of the clip with another asset is stale and closed.
    fn take_idle(&mut self, clip: &str, asset: &str) -> Option<VideoPlayer> {
        let at = self.idle.iter().position(|(id, _)| id == clip)?;
        let (_, player) = self.idle.remove(at)?;
        if player.asset() != asset {
            self.close(player);
            return None;
        }
        player.forget();
        Some(player)
    }
}

impl Drop for VideoDeck {
    fn drop(&mut self) {
        let players: Vec<VideoPlayer> = self
            .players
            .drain()
            .map(|(_, player)| player)
            .chain(self.idle.drain(..).map(|(_, player)| player))
            .collect();
        for player in players {
            self.close(player);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_svg_is_drawn_again_only_when_its_size_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("logo.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="#f00"/></svg>"##,
        )
        .unwrap();
        let mut clip = SvgClip {
            asset: "a".into(),
            svg: open_svg(&path).unwrap(),
            size: (0, 0),
            frame: None,
        };
        let first = clip.picture((1920, 1080), VideoFit::Fit, 1.0);
        assert_eq!((first.width, first.height, first.alpha), (1920, 960, true));
        assert!(Arc::ptr_eq(
            &first,
            &clip.picture((1920, 1080), VideoFit::Fit, 1.0)
        ));
        let bigger = clip.picture((1920, 1080), VideoFit::Fit, 2.0);
        assert_eq!((bigger.width, bigger.height, bigger.index), (3840, 1920, 1));
        let capped = clip.picture((1920, 1080), VideoFit::Fit, 100.0);
        assert_eq!(capped.width, 8192);
        let fill = clip.picture((1920, 1080), VideoFit::Fill, 1.0);
        assert_eq!((fill.width, fill.height), (2160, 1080));
        let stretch = clip.picture((1920, 1080), VideoFit::Stretch, 1.0);
        assert_eq!((stretch.width, stretch.height), (1920, 1080));
        assert_eq!(
            &stretch.rgba[..4],
            [255, 0, 0, 255],
            "the whole picture is the drawing"
        );
        let own = clip.picture((1920, 1080), VideoFit::None, 1.0);
        assert_eq!((own.width, own.height), (100, 50));
    }

    #[test]
    fn a_live_input_without_a_device_shows_black_and_opens_nothing() {
        let mut deck = VideoDeck::new(|_| None);
        let none = deck.live("", Request::default(), (0, 0)).unwrap();
        assert_eq!(none.rgba, [0, 0, 0, 255]);
        assert!(deck.lives.is_empty());
    }

    #[test]
    fn a_live_input_not_connected_shows_black_and_closes_with_its_clip() {
        let mut deck = VideoDeck::new(|_| None);
        let shown = deck
            .live("/dev/xhape-no-such-camera", Request::default(), (0, 0))
            .unwrap();
        assert_eq!(shown.rgba, [0, 0, 0, 255]);
        assert_eq!(deck.lives.len(), 1);
        // No layer shows it any more.
        deck.pictures(Vec::new(), (0, 0), &Default::default(), &[]);
        assert!(deck.lives.is_empty());
    }

    #[test]
    fn a_media_node_loops_its_video_on_the_clip_time_made_faster_and_later() {
        let rate = Rate::new(25, 1);
        // A 4 second video of 100 frames.
        let frame = |seconds, speed, offset| media_frame(seconds, speed, offset, rate, 100);
        assert_eq!(frame(1.0, 1.0, 0.0), 25);
        assert_eq!(frame(4.4, 1.0, 0.0), 10, "a loop starts over");
        assert_eq!(frame(1.0, 2.0, 0.0), 50);
        assert_eq!(frame(1.0, 1.0, 1.0), 50);
        assert_eq!(frame(0.5, -1.0, 0.0), 87, "backwards");
        assert_eq!(frame(1.0, f32::NAN, 0.0), 0);
        assert_eq!(media_frame(9.0, 1.0, 0.0, rate, 1), 0, "a still has one");
    }

    #[test]
    fn the_media_of_a_graph_clip_is_kept_under_its_clip_and_closed_with_it() {
        use xhape_project::graph::{Node, NodeKind};
        let node = |id: &str, kind, media| Node {
            id: id.into(),
            kind,
            x: 0.0,
            y: 0.0,
            values: Default::default(),
            code: None,
            media: Some(media),
        };
        let patch = Patch {
            id: "graph".into(),
            name: "Graph".into(),
            kind: xhape_project::graph::PatchKind::Generator,
            duration: 10.0,
            nodes: vec![
                node(
                    "words",
                    NodeKind::Text,
                    NodeMedia::Text {
                        text: "Hi".into(),
                        font: "Inter".into(),
                        size: 0.2,
                        colour: "#ffffff".into(),
                        align: Default::default(),
                    },
                ),
                node(
                    "file",
                    NodeKind::Media,
                    NodeMedia::Asset {
                        asset: "gone".into(),
                    },
                ),
                node(
                    "camera",
                    NodeKind::LiveInput,
                    NodeMedia::Live {
                        device: String::new(),
                    },
                ),
                Node {
                    id: "over".into(),
                    kind: NodeKind::Over,
                    x: 0.0,
                    y: 0.0,
                    values: Default::default(),
                    code: None,
                    media: None,
                },
                Node {
                    id: "out".into(),
                    kind: NodeKind::Over,
                    x: 0.0,
                    y: 0.0,
                    values: Default::default(),
                    code: None,
                    media: None,
                },
            ],
            edges: ["words", "file", "camera"]
                .iter()
                .zip([("over", "a"), ("over", "b"), ("out", "b")])
                .map(|(from, (to, input))| xhape_project::graph::Edge {
                    from: (*from).into(),
                    to: to.into(),
                    input: input.into(),
                })
                .chain([xhape_project::graph::Edge {
                    from: "over".into(),
                    to: "out".into(),
                    input: "a".into(),
                }])
                .collect(),
            output: "out".into(),
            comments: Vec::new(),
            groups: Vec::new(),
            exposed: Vec::new(),
        };
        patch.order().unwrap();
        let graphs = Library {
            patches: vec![patch],
            ..Default::default()
        };
        let layer = Layer {
            track: "t".into(),
            clip: "clip".into(),
            asset: String::new(),
            frame: 0,
            generator: Some(Generator::Graph {
                patch: "graph".into(),
                values: Default::default(),
            }),
            fit: Default::default(),
            opacity: 1.0,
            mixer: None,
            blend: Default::default(),
            clip_transform: Default::default(),
            layer_transform: Default::default(),
            crop: [0.0; 4],
            effects: Vec::new(),
            effect_mix: None,
            elapsed: Duration::ZERO,
            beats: 0.0,
            group: None,
        };
        let mut deck = VideoDeck::new(|_| None);
        let shown = deck.pictures(vec![layer], (1920, 1080), &graphs, &[]);
        let media = &shown[0].media;
        assert_eq!(
            media.iter().map(|m| m.node.as_str()).collect::<Vec<_>>(),
            ["words", "file", "camera"]
        );
        assert!(media[0].frame.is_some(), "the text is drawn");
        assert!(media[1].frame.is_none(), "an offline file shows nothing");
        assert!(media[2].frame.is_none(), "no device shows nothing");
        assert_eq!(
            media_assets(
                &graphs,
                &[&serde_json::from_value(serde_json::json!({
                    "id": "clip",
                    "generator": { "kind": "graph", "patch": "graph" },
                }))
                .unwrap()]
            ),
            [("clip/file".to_owned(), "gone".to_owned())]
        );
        // The editor's preview: the text is drawn, an offline file and a closed device show nothing.
        let (preview, wanted) =
            deck.preview_media(&graphs.patches[0], (1920, 1080), &Default::default());
        assert!(
            wanted.is_empty(),
            "no file to decode when the asset is offline"
        );
        assert_eq!(
            preview
                .iter()
                .map(|m| m.frame.is_some())
                .collect::<Vec<_>>(),
            [true, false, false]
        );
        assert!(deck.generated.contains_key("clip/words"));
        deck.pictures(Vec::new(), (0, 0), &graphs, &[]);
        assert!(deck.generated.is_empty(), "closed with its clip");
    }

    fn fixture_deck() -> VideoDeck {
        VideoDeck::new(|asset| {
            (asset == "v1").then(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gray25.mp4")
            })
        })
    }

    /// Calls `keep_players` until the player of `clip` has opened or `limit` runs out.
    fn open(deck: &mut VideoDeck, wanted: &[(&str, &str)], clip: &str) {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            deck.keep_players(wanted);
            if deck
                .players
                .get(clip)
                .is_some_and(|player| player.state() == PlayerState::Ready)
                || deck.failed.contains_key(clip)
            {
                return;
            }
            assert!(std::time::Instant::now() < deadline, "{clip} never opened");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_pending_player_has_no_probe_and_is_not_reported() {
        let mut deck = VideoDeck::new(|_| None);
        deck.players.insert("c".into(), VideoPlayer::pending("v1"));
        assert_eq!(probe_of(&deck.players, &deck.svgs, "v1"), None);
        assert!(deck.players_decoding().is_empty());
        assert!(deck.take_decode_timings().is_empty());
        assert_eq!(deck.decoding(), None);
    }

    #[test]
    fn a_failed_open_lands_in_failed_without_waiting() {
        let mut deck = VideoDeck::new(|_| Some(PathBuf::from("/nonexistent/xhape.mp4")));
        let started = std::time::Instant::now();
        deck.keep_players(&[("c", "v1")]);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "keeping players does not wait for the open"
        );
        open(&mut deck, &[("c", "v1")], "c");
        assert!(!deck.players.contains_key("c"));
        assert_eq!(
            deck.failed().map(|(clip, _)| clip).collect::<Vec<_>>(),
            ["c"]
        );
    }

    #[test]
    fn a_stopped_clip_goes_idle_and_is_taken_back_open_without_its_picture() {
        let mut deck = fixture_deck();
        open(&mut deck, &[("c", "v1")], "c");
        let player = &deck.players["c"];
        player.request(3);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while player.latest().is_none() {
            assert!(std::time::Instant::now() < deadline, "no frame arrived");
            std::thread::sleep(Duration::from_millis(5));
        }
        let before = std::ptr::from_ref(player.stats());

        deck.keep_players(&[]);
        assert!(deck.players.is_empty());
        assert_eq!(deck.idle.len(), 1);

        deck.keep_players(&[("c", "v1")]);
        assert!(deck.idle.is_empty());
        let player = &deck.players["c"];
        assert_eq!(std::ptr::from_ref(player.stats()), before, "not reopened");
        assert_eq!(player.state(), PlayerState::Ready);
        assert!(player.latest().is_none(), "the old place is not shown");
    }

    #[test]
    fn an_idle_player_of_another_file_is_not_reused_and_relinking_closes_them() {
        let mut deck = fixture_deck();
        deck.players.insert("c".into(), VideoPlayer::pending("old"));
        deck.keep_players(&[]);
        assert_eq!(deck.idle.len(), 1);
        deck.keep_players(&[("c", "v1")]);
        assert!(deck.idle.is_empty(), "the stale one was closed");
        assert_eq!(deck.players["c"].asset(), "v1");
        deck.keep_players(&[]);
        assert_eq!(deck.idle.len(), 1);
        deck.retry_failed();
        assert!(deck.idle.is_empty());
    }

    #[test]
    fn the_warm_pool_closes_the_oldest_beyond_its_cap() {
        let mut deck = VideoDeck::new(|_| None);
        for clip in 0..WARM_PLAYERS + 2 {
            deck.players
                .insert(clip.to_string(), VideoPlayer::pending("v1"));
            deck.keep_players(&[]);
        }
        assert_eq!(deck.idle.len(), WARM_PLAYERS);
        let kept: Vec<_> = deck.idle.iter().map(|(clip, _)| clip.as_str()).collect();
        assert_eq!(kept.first(), Some(&"2"), "0 and 1 were the oldest");
        assert_eq!(kept.last(), Some(&"9"));
    }

    fn vj() -> Vj {
        serde_json::from_value(serde_json::json!({
            "decks": [],
            "layers": [{
                "id": "l",
                "clips": [
                    { "id": "c", "asset": "v1" },
                    { "id": "c2", "asset": "v1" },
                    { "id": "c3", "asset": "gone" },
                ],
            }],
        }))
        .unwrap()
    }

    #[test]
    fn a_layer_whose_clip_is_still_opening_keeps_showing_the_last_picture() {
        let vj = vj();
        let mut deck = fixture_deck();
        let mut play = GridPlay::default();
        let tick = |secs| Tick::from(Duration::from_secs_f64(secs));
        play.launch(&vj, "c", tick(0.0));
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let shown = loop {
            let shown = deck.show_grid(&vj, &play, tick(0.1), (0, 0), &[]);
            if shown.iter().all(|s| s.frame.is_some()) && !shown.is_empty() {
                break shown;
            }
            assert!(std::time::Instant::now() < deadline, "no picture");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(shown[0].layer.clip, "c");

        // The next clip's file never finishes opening.
        deck.players.insert("c2".into(), VideoPlayer::pending("v1"));
        play.launch(&vj, "c2", tick(1.0));
        let shown = deck.show_grid(&vj, &play, tick(1.1), (0, 0), &[]);
        assert_eq!(shown.len(), 1, "the layer is not left empty");
        assert_eq!(shown[0].layer.clip, "c", "the last picture is held");
        assert!(shown[0].frame.is_some());

        // A clip whose file cannot be opened is not waited for.
        play.launch(&vj, "c3", tick(2.0));
        assert!(
            deck.show_grid(&vj, &play, tick(2.1), (0, 0), &[])
                .is_empty()
        );
    }
}
