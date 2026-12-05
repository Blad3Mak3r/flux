use super::*;

pub(super) fn pack(size: tauri::PhysicalSize<u32>) -> u64 {
    (u64::from(size.width) << 32) | u64::from(size.height)
}

pub(super) fn unpack(packed: u64) -> (u32, u32) {
    ((packed >> 32) as u32, packed as u32)
}

/// Makes the window's surface again on the main thread and draws on it from now on. On failure
/// the screen stays stale and the next refresh tries again.
fn renew_surface(app: &tauri::AppHandle, screen: &mut Screen) {
    let Some(maker) = screen.surface_maker() else {
        return;
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let sent = app.run_on_main_thread(move || {
        let _ = tx.send(maker.make());
    });
    if sent.is_ok()
        && let Ok(Ok(fresh)) = rx.recv_timeout(Duration::from_secs(2))
    {
        screen.replace_surface(fresh);
    }
}

/// The render thread's state.
pub(super) struct Render {
    /// Runs what the platform wants on the main thread (making the window's surface again).
    pub(super) app: tauri::AppHandle,
    pub(super) screen: Screen,
    /// The id of the screen it draws, whose slices it shows.
    pub(super) screen_id: String,
    /// The open document and display that created this window.
    pub(super) document: String,
    pub(super) assigned_display: String,
    pub(super) deck: SharedDeck,
    pub(super) shared_frame: Arc<SharedFrame>,
    pub(super) session: SharedSession,
    /// Where the project's media is unpacked to be read.
    pub(super) cache: PathBuf,
    pub(super) transport: SharedOutput,
    pub(super) size: Arc<AtomicU64>,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) pattern: Arc<AtomicBool>,
    pub(super) controls: Arc<Controls>,
    /// The screen's name, for the test card.
    pub(super) screen_name: String,
    /// Off, the window stays open and black.
    pub(super) enabled: bool,
    /// The timeline and the slices last copied from the session, and the revision they were
    /// copied at.
    pub(super) timeline: Option<Timeline>,
    pub(super) quads: Vec<Quad>,
    /// The slices of every enabled screen an outline generator draws.
    pub(super) outlines: Vec<(String, xhape_project::mapping::Rect)>,
    pub(super) masks: Vec<Mask>,
    pub(super) seen: (u64, String),
    pub(super) reader: Option<PositionReader>,
    /// The test card of each slice, made when one is shown and again when the slices or their
    /// settings change; each one's frame with its moving part and the id its picture goes by.
    pub(super) cards: Option<Vec<xhape_render::pattern::SliceCard>>,
    pub(super) card_size: (u32, u32),
    pub(super) card_slices: Vec<CardSlice>,
    /// What the card says of the screen, made again when it changes.
    pub(super) card_caption: String,
    pub(super) card_frames: Vec<Vec<u8>>,
    pub(super) card_ids: Vec<u64>,
    /// Counts the pictures the cards made, for their ids.
    pub(super) card_seq: u64,
    /// Where the clips were decoded at the last refresh, written to the log when it changes.
    pub(super) decoding: Option<xhape_video::Decoding>,
    /// Where each clip was decoded the last time it was logged, by clip id.
    pub(super) players: std::collections::HashMap<String, xhape_video::Decoding>,
    /// When the decode timings were last written to the log.
    pub(super) timing_logged: Instant,
    /// What the VJ grid plays, and the grid copied from the session for a VJ project, which
    /// shows its grid instead of a timeline.
    pub(super) grid: crate::vj_commands::SharedGrid,
    pub(super) graph_feed: Arc<graph_feed::GraphFeed>,
    /// Puts the modulated values in the grid it draws.
    pub(super) modulation: crate::modulation::SharedModulation,
    pub(super) vj: Option<Arc<xhape_project::vj::Vj>>,
    /// The grid with its modulated values, kept between frames and patched; reset with `vj`.
    pub(super) drawn: Option<xhape_project::vj::Vj>,
    /// When the last frame was drawn, to tell the effects with a history how long it has been.
    pub(super) last_frame: Option<Instant>,
    /// Successful surface presentations; incrementing it must be the render loop's only stats work.
    pub(super) frames: Arc<AtomicU64>,
}

/// The size the test card is made at when the project has no video; the GPU scales it to each
/// slice.
pub(super) const CARD_SIZE: (u32, u32) = (1920, 1080);

impl Render {
    pub(super) fn run(mut self) {
        while !self.stop.load(Ordering::Relaxed) {
            let (width, height) = unpack(self.size.load(Ordering::Relaxed));
            self.screen.resize(width, height);
            let drawn = self.step();
            if !drawn {
                // Nothing on show, or a window the system is not showing: no need for every refresh.
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// Draws one refresh; `false` when it drew black or nothing.
    fn step(&mut self) -> bool {
        if !self.refresh() {
            let _ = self
                .screen
                .draw(&[], self.card_size, &[], &[], &Default::default());
            return false;
        }
        let bpm = self.timeline.as_ref().map_or(120.0, |t| t.tempo.bpm);
        let at = Instant::now();
        let dt = self
            .last_frame
            .replace(at)
            .map_or(1.0 / 60.0, |last| at.duration_since(last).as_secs_f32());
        let vj = self.vj.clone();
        let frame = match &vj {
            Some(vj) => {
                let frame = grid_frame(
                    vj,
                    bpm,
                    &GridSources {
                        grid: &self.grid,
                        modulation: &self.modulation,
                        deck: &self.deck,
                        shared: Some((&self.shared_frame, self.seen.0)),
                    },
                    &mut self.drawn,
                    self.card_size,
                    &self.outlines,
                    dt,
                );
                self.graph_feed
                    .publish(self.seen.0, || graph_feed::GraphFrame {
                        shown: frame.shown.clone(),
                        looks: frame.looks.clone(),
                        routes: frame.routes.clone(),
                        vj: Arc::clone(vj),
                        time: frame.time,
                        size: self.card_size,
                    });
                frame
            }
            None => Arc::new(GridFrame {
                shown: self.timeline_pictures(),
                ..Default::default()
            }),
        };
        let GridFrame {
            shown,
            looks,
            routes,
            time,
            post,
        } = &*frame;
        if self.screen_id == xhape_project::mapping::MAIN_SCREEN {
            self.note_decoding();
        }
        let disabled = self.controls.disabled.load(Ordering::Relaxed) || !self.enabled;
        let forced = self.controls.card.load(Ordering::Relaxed);
        let media = graph_media(shown);
        let mut pictures = if disabled || forced {
            Vec::new()
        } else {
            routed_items(
                shown,
                &media,
                looks,
                routes,
                vj.as_deref().map(|vj| &vj.graphs),
                self.card_size,
                (*time, post.has_graph_mixer()),
                None,
            )
        };
        // The whole card replaces the picture; a slice that asks for its own is laid over it.
        let everywhere = forced || (pictures.is_empty() && self.pattern.load(Ordering::Relaxed));
        let on = if disabled {
            Vec::new()
        } else {
            self.prepare_cards(everywhere)
        };
        let card = !on.is_empty();
        for &at in &on {
            let [x, y, width, height] = self.cards.as_ref().map_or([0; 4], |cards| cards[at].rect);
            let (cw, ch) = (self.card_size.0 as f32, self.card_size.1 as f32);
            let fixed = self.cards.as_ref().map(|cards| &cards[at].fixed);
            let moving = &self.card_frames[at];
            pictures.push(xhape_render::Item::Picture(Picture {
                id: self.card_ids[at],
                width,
                height,
                pixels: xhape_render::Pixels::Rgba(if moving.is_empty() {
                    fixed.map_or(&[][..], |f| &f[..])
                } else {
                    moving
                }),
                place: [
                    x as f32 / cw,
                    y as f32 / ch,
                    width as f32 / cw,
                    height as f32 / ch,
                ],
                opacity: 1.0,
                blend: xhape_render::Blend::Alpha,
                mixer: None,
                effects: Default::default(),
                graph: None,
                graph_effects: None,
                projection: None,
                nearest: true,
            }));
        }
        let drawn = !pictures.is_empty();
        // The test card is what the slices are lined up with: nothing changes it.
        let plain = xhape_render::Post::default();
        let post = if card || disabled { &plain } else { post };
        // A lost device is replaced at once (counted by `xhape_render::device_resets`, which the
        // log lane writes); until it is, nothing is drawn and the next refresh tries again.
        if self.screen.device_lost() && self.screen.recover().is_err() {
            return false;
        }
        // A lost surface is configured again by the screen (counted by
        // `xhape_render::surface_losses`, which the log lane writes); if that does not help it is
        // made anew from the window, on the thread the platform wants.
        if self.screen.surface_stale() {
            renew_surface(&self.app, &mut self.screen);
        }
        let presented = self
            .screen
            .draw(&pictures, self.card_size, &self.quads, &self.masks, post)
            .unwrap_or(false);
        if presented {
            self.frames.fetch_add(1, Ordering::Relaxed);
        }
        presented && drawn
    }

    /// The layers the timeline shows where the transport is, topmost first.
    fn timeline_pictures(&mut self) -> Vec<xhape_video::Shown> {
        // The transport is locked only while it changes: then the last reader is used.
        if let Ok(output) = self.transport.try_lock() {
            self.reader = output.as_ref().map(|running| running.reader());
        }
        let (timeline, cue) = match &self.reader {
            Some(reader) => {
                let (state, frame) = reader.timeline_frame();
                let cue = if state == TransportState::Stopped {
                    Cue::Black
                } else {
                    Cue::At(frame)
                };
                match reader.show() {
                    Some((plan, tick)) => (Some(plan.entries[tick.entry].timeline.clone()), cue),
                    None => (self.timeline.clone(), cue),
                }
            }
            None => (None, Cue::Black),
        };
        match &timeline {
            // Held only while the deck asks for frames: the pictures are shared, not copied.
            Some(timeline) => self
                .deck
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_mut()
                .map(|deck| deck.show(timeline, cue))
                .unwrap_or_default(),
            None => Vec::new(),
        }
    }

    /// Writes to the log where the clips are decoded when it changes; the main screen's window
    /// does it for all of them, which share one deck.
    fn note_decoding(&mut self) {
        let now = self
            .deck
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .and_then(xhape_video::VideoDeck::decoding);
        if now != self.decoding {
            if let Some(decoding) = now {
                log::info!("video: decoding on {}", decoding_name(decoding));
            }
            self.decoding = now;
        }
        let reports = self
            .deck
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(xhape_video::VideoDeck::players_decoding)
            .unwrap_or_default();
        self.players
            .retain(|clip, _| reports.iter().any(|r| &r.clip == clip));
        for report in reports {
            if self.players.insert(report.clip.clone(), report.decoding) != Some(report.decoding) {
                log::info!("video: {}", decoding_line(&report));
            }
        }
        if self.timing_logged.elapsed() >= TIMING_EVERY {
            let seconds = self.timing_logged.elapsed().as_secs();
            self.timing_logged = Instant::now();
            let timings = self
                .deck
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .map(xhape_video::VideoDeck::take_decode_timings)
                .unwrap_or_default();
            for clip in timings.iter().filter(|clip| clip.timing.frames > 0) {
                log::info!("video: {}", timing_line(clip, seconds));
            }
        }
    }

    /// Makes the cards of the slices to show (all of them when `everywhere`, else those that ask
    /// for it) and their moving part for now; the indexes of the cards to draw.
    fn prepare_cards(&mut self, everywhere: bool) -> Vec<usize> {
        let wanted: Vec<usize> = (0..self.card_slices.len())
            .filter(|&at| everywhere || self.card_slices[at].card.show)
            .collect();
        if wanted.is_empty() {
            return wanted;
        }
        let (window_width, window_height) = unpack(self.size.load(Ordering::Relaxed));
        let caption = card_caption(&self.screen_name, window_width, window_height);
        if caption != self.card_caption {
            self.card_caption = caption;
            self.cards = None;
        }
        if self.cards.is_none() {
            let cards = xhape_render::pattern::layout(
                &self.card_slices,
                self.card_size,
                &self.card_caption,
            );
            self.card_frames = vec![Vec::new(); cards.len()];
            self.card_ids = cards.iter().map(|_| self.next_card_id()).collect();
            self.cards = Some(cards);
        }
        // Timed by the system clock, so the marker crosses every screen together, a minute being a
        // whole number of crossings.
        let millis = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() % 60_000);
        let seconds = millis as f32 / 1000.0;
        let clock = chrono::Local::now().format("%H:%M:%S").to_string();
        for &at in &wanted {
            let moved = self
                .cards
                .as_ref()
                .is_some_and(|cards| cards[at].frame(&mut self.card_frames[at], seconds, &clock));
            if moved {
                // Each refresh is a new picture.
                self.card_ids[at] = self.next_card_id();
            } else {
                self.card_frames[at].clear();
            }
        }
        wanted
    }

    /// An id for a picture of a card: high, apart from the hashes of video frames.
    fn next_card_id(&mut self) -> u64 {
        self.card_seq += 1;
        u64::MAX - self.card_seq
    }

    /// Refreshes the mapping and timeline while the window still belongs to the project’s route.
    fn refresh(&mut self) -> bool {
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        if session.document_id() != Some(self.document.as_str()) {
            return false;
        }
        let (revision, active) = session.revision();
        if (revision, active) == (self.seen.0, self.seen.1.as_str()) {
            return true;
        }
        let screens = session.video_screens();
        let Some(screen) = screens.iter().find(|screen| {
            screen.id == self.screen_id
                && screen.display.as_deref() == Some(self.assigned_display.as_str())
        }) else {
            return false;
        };
        self.seen = (revision, active.to_owned());
        self.timeline = session.active_timeline_copy();
        self.vj = session.grid_shared();
        self.drawn = None;
        self.outlines = xhape_project::mapping::outline_inputs(&screens);
        self.masks = masks_of(&screen.masks);
        self.screen_name.clone_from(&screen.name);
        self.enabled = screen.enabled;
        let shown = screen.slices.iter().filter(|slice| !slice.hidden);
        self.quads = shown.clone().map(quad_of).collect();
        let mut card_slices: Vec<CardSlice> = shown.map(card_slice).collect();
        if card_slices.is_empty() {
            // No slices: the card is of the whole picture, under the screen's name.
            card_slices.push(CardSlice {
                name: self.screen_name.clone(),
                input: [0.0, 0.0, 1.0, 1.0],
                card: Default::default(),
                logo: None,
            });
        }
        drop(session);
        with_logos(&mut card_slices, &self.session, &self.cache);
        let size = composition_size(&self.session);
        if (size, &card_slices) != (self.card_size, &self.card_slices) {
            self.card_size = size;
            self.card_slices = card_slices;
            self.cards = None;
        }
        true
    }
}

/// One clip's file and where it decodes: `WhatsApp Video.mp4 (h264 Baseline 720x1280) decoding on d3d11va`.
pub(super) fn decoding_line(report: &xhape_video::PlayerDecoding) -> String {
    let profile = report
        .profile
        .as_ref()
        .map_or(String::new(), |p| format!(" {p}"));
    format!(
        "{} ({}{} {}x{}) decoding on {}",
        report.file,
        report.codec,
        profile,
        report.width,
        report.height,
        decoding_name(report.decoding)
    )
}

/// How often the decode timings are written to the log.
const TIMING_EVERY: Duration = Duration::from_secs(30);

/// One clip's decode cost over `seconds`:
/// `VP_x.mov (dxv 1920x1080) on cpu: 742 frames in 30 s, decode avg 6.3 ms max 14.1 ms`.
pub(super) fn timing_line(clip: &xhape_video::PlayerTiming, seconds: u64) -> String {
    let report = &clip.player;
    let timing = clip.timing;
    let profile = report
        .profile
        .as_ref()
        .map_or(String::new(), |p| format!(" {p}"));
    let avg = timing.total_nanos as f64 / timing.frames.max(1) as f64 / 1e6;
    format!(
        "{} ({}{} {}x{}) on {}: {} frames in {} s, decode avg {:.1} ms max {:.1} ms",
        report.file,
        report.codec,
        profile,
        report.width,
        report.height,
        decoding_name(report.decoding),
        timing.frames,
        seconds,
        avg,
        timing.max_nanos as f64 / 1e6
    )
}

/// `cpu`, the GPU device's name, or `gpu texture` and the format uploaded as it is.
pub(super) fn decoding_name(decoding: xhape_video::Decoding) -> String {
    match decoding {
        xhape_video::Decoding::Software => "cpu".to_owned(),
        xhape_video::Decoding::Hardware(device) => device.to_owned(),
        xhape_video::Decoding::Texture(format) => format!("gpu texture {format}"),
    }
}

/// Whether a picture at `place` fills the whole composition, hiding what is under it.
pub(super) fn covers(place: [f32; 4]) -> bool {
    const SLACK: f32 = 1e-4;
    let [x, y, w, h] = place;
    x <= SLACK && y <= SLACK && x + w >= 1.0 - SLACK && y + h >= 1.0 - SLACK
}

/// The renderer's sizing for a clip's fit.
pub(super) fn sizing(fit: xhape_project::VideoFit) -> xhape_render::Sizing {
    use xhape_project::VideoFit;
    match fit {
        VideoFit::Fit => xhape_render::Sizing::Fit,
        VideoFit::Fill => xhape_render::Sizing::Fill,
        VideoFit::Stretch => xhape_render::Sizing::Stretch,
        VideoFit::None => xhape_render::Sizing::None,
    }
}

/// The render's blend for a layer's.
pub(super) fn blend(blend: xhape_project::vj::Blend) -> xhape_render::Blend {
    use xhape_project::vj::Blend as B;
    match blend {
        B::Alpha => xhape_render::Blend::Alpha,
        B::Add => xhape_render::Blend::Add,
        B::Subtract => xhape_render::Blend::Subtract,
        B::Multiply => xhape_render::Blend::Multiply,
        B::Screen => xhape_render::Blend::Screen,
        B::Lighten => xhape_render::Blend::Lighten,
        B::Darken => xhape_render::Blend::Darken,
        B::Difference => xhape_render::Blend::Difference,
        B::Exclusion => xhape_render::Blend::Exclusion,
        B::Overlay => xhape_render::Blend::Overlay,
        B::SoftLight => xhape_render::Blend::SoftLight,
        B::HardLight => xhape_render::Blend::HardLight,
        B::ColorDodge => xhape_render::Blend::ColorDodge,
        B::ColorBurn => xhape_render::Blend::ColorBurn,
        B::LinearLight => xhape_render::Blend::LinearLight,
        B::VividLight => xhape_render::Blend::VividLight,
        B::PinLight => xhape_render::Blend::PinLight,
        B::Hue => xhape_render::Blend::Hue,
        B::Saturation => xhape_render::Blend::Saturation,
        B::Color => xhape_render::Blend::Color,
        B::Luminosity => xhape_render::Blend::Luminosity,
        B::AlphaCut => xhape_render::Blend::AlphaCut,
        B::LumaKey => xhape_render::Blend::LumaKey,
        B::LumaKeyInverted => xhape_render::Blend::LumaKeyInverted,
        B::LumaIsAlpha => xhape_render::Blend::LumaIsAlpha,
        B::DifferenceInverted => xhape_render::Blend::DifferenceInverted,
        B::Mask50 => xhape_render::Blend::Mask50,
        B::Rgb => xhape_render::Blend::Rgb,
        B::Displace => xhape_render::Blend::Displace,
    }
}

#[cfg(test)]
mod decoding_line_tests {
    use super::*;

    fn report(
        profile: Option<&str>,
        decoding: xhape_video::Decoding,
    ) -> xhape_video::PlayerDecoding {
        xhape_video::PlayerDecoding {
            clip: "c".into(),
            file: "WhatsApp Video.mp4".into(),
            codec: "h264".into(),
            profile: profile.map(str::to_owned),
            width: 720,
            height: 1280,
            decoding,
        }
    }

    #[test]
    fn the_line_names_the_file_and_where_it_decodes() {
        assert_eq!(
            decoding_line(&report(
                Some("Baseline"),
                xhape_video::Decoding::Hardware("d3d11va")
            )),
            "WhatsApp Video.mp4 (h264 Baseline 720x1280) decoding on d3d11va"
        );
        assert_eq!(
            decoding_line(&report(None, xhape_video::Decoding::Software)),
            "WhatsApp Video.mp4 (h264 720x1280) decoding on cpu"
        );
    }

    #[test]
    fn the_timing_line_gives_the_average_and_the_slowest_frame() {
        let clip = xhape_video::PlayerTiming {
            player: xhape_video::PlayerDecoding {
                profile: None,
                file: "VP_x.mov".into(),
                codec: "dxv".into(),
                width: 1920,
                height: 1080,
                ..report(None, xhape_video::Decoding::Software)
            },
            timing: xhape_video::DecodeTiming {
                frames: 742,
                total_nanos: 742 * 6_300_000,
                max_nanos: 14_100_000,
            },
        };
        assert_eq!(
            timing_line(&clip, 30),
            "VP_x.mov (dxv 1920x1080) on cpu: 742 frames in 30 s, decode avg 6.3 ms max 14.1 ms"
        );
    }
}
