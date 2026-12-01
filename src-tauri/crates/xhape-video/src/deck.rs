use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use std::time::Duration;

use xhape_capture::{Capture, Request};
use xhape_project::playhead::Tick;

use xhape_project::generator::{Generator, LiveRate, LiveSize};
use xhape_project::mapping::Rect;
use xhape_project::vj::Vj;
use xhape_project::{Timeline, TrackKind, VideoFit};
use xhape_svg::Svg;

use crate::decode::Frame;
use crate::generate::{self, Moment};
use crate::grid::GridPlay;
use crate::layers::{Cue, Layer, layers, upcoming};
use crate::mapping::Rate;
use crate::player::{DecodeTiming, VideoPlayer};
use crate::still::{SVG_RATE, open_svg};

/// How far ahead a clip's file is opened and its first frame decoded: two seconds at 30 fps.
pub const PRELOAD_FRAMES: u64 = 60;

/// How many pictures of a generator clip the deck keeps.
const KEPT_PICTURES: usize = 4;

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
        .find(|player| player.asset() == asset)
        .map(|player| (player.info().rate, player.info().frames))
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
        Self {
            resolve: Box::new(resolve),
            players: HashMap::new(),
            svgs: HashMap::new(),
            failed: HashMap::new(),
            generated: HashMap::new(),
            lives: HashMap::new(),
        }
    }

    /// Where the open clips are decoded: the GPU device when any of them decodes on one,
    /// `Some(Software)` when they all decode on the CPU, and `None` with no clip open.
    pub fn decoding(&self) -> Option<crate::Decoding> {
        use crate::Decoding::Software;
        let mut all = self.players.values().map(VideoPlayer::decoding).peekable();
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
            .map(|(clip, player)| {
                let described = PlayerDecoding {
                    clip: clip.clone(),
                    file: (self.resolve)(player.asset())
                        .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
                        .unwrap_or_else(|| player.asset().to_owned()),
                    codec: player.info().codec.clone(),
                    profile: player.info().profile.clone(),
                    width: player.info().width,
                    height: player.info().height,
                    decoding: player.decoding(),
                };
                (described, extra(player))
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
            .retain(|clip, _| shown.iter().any(|layer| &layer.clip == clip));
        self.lives.retain(|device, live| {
            shown.iter().any(|layer| match &layer.generator {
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
                        Some(svg) => Some(svg.picture(size, layer.fit, layer.scale)),
                        None => self.players.get(&layer.clip).and_then(|player| {
                            player.request(layer.frame);
                            player.latest()
                        }),
                    },
                };
                let graph = match &layer.generator {
                    Some(Generator::Graph { patch, .. }) => graphs.generator(patch).cloned(),
                    _ => None,
                };
                Shown {
                    layer,
                    frame,
                    graph,
                }
            })
            .collect()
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
        let playing = play.clips(vj, now.time);
        self.keep_players(&playing);
        let (players, svgs) = (&self.players, &self.svgs);
        let probe = |asset: &str| probe_of(players, svgs, asset);
        let shown = play.layers(vj, now, &probe);
        self.pictures(shown, size, &vj.graphs, outlines)
    }

    /// Tries again the clips whose file failed to open: it may have been relinked.
    pub fn retry_failed(&mut self) {
        self.failed.clear();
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

    /// Keeps a player open for each `(clip, asset)` and closes the others.
    fn keep_players(&mut self, near: &[(&str, &str)]) {
        self.players
            .retain(|clip, _| near.iter().any(|(id, _)| id == clip));
        self.svgs
            .retain(|clip, _| near.iter().any(|(id, _)| id == clip));
        for &(clip, asset) in near {
            if self.players.contains_key(clip)
                || self.svgs.contains_key(clip)
                || self.failed.contains_key(clip)
            {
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
            match VideoPlayer::open(&path) {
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
}
