use super::*;

impl VideoOutput {
    pub(super) fn close(&self) {
        let live = self
            .live
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(mut live) = live {
            live.stop.store(true, Ordering::Relaxed);
            if let Some(thread) = live.thread.take() {
                let _ = thread.join();
            }
            let _ = live.window.destroy();
        }
    }

    /// Reopens only when the connected display or fullscreen mode changes.
    pub(super) fn apply(
        self: &Arc<Self>,
        app: &AppHandle,
        route: &super::outputs::Route,
        target: Option<&(Display, Monitor)>,
    ) {
        let Some((display, monitor)) = target else {
            self.close();
            *self.error.lock().unwrap_or_else(PoisonError::into_inner) = None;
            return;
        };
        let fullscreen = route.fullscreen.unwrap_or(!display.main);
        {
            let mut live = self.live.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(live) = live.as_mut()
                && display.id == live.display
                && fullscreen == live.fullscreen
            {
                if live.name != route.name {
                    let _ = live.window.set_title(&title(&route.name));
                    live.name.clone_from(&route.name);
                }
                return;
            }
        }
        self.close();
        let name = &route.name;
        let result = self.open(app, display, monitor, route, fullscreen);
        if let Err(err) = &result {
            log::warn!(
                "video output {name} could not open on {}: {err}",
                display.id
            );
        } else {
            log::info!("video output {name} open on {}", display.id);
        }
        *self.error.lock().unwrap_or_else(PoisonError::into_inner) = result.err();
    }

    fn open(
        self: &Arc<Self>,
        app: &AppHandle,
        display: &Display,
        monitor: &Monitor,
        route: &super::outputs::Route,
        fullscreen: bool,
    ) -> Result<(), String> {
        let name = &route.name;
        let scale = monitor.scale_factor();
        let at = monitor.position();
        let (x, y) = (f64::from(at.x) / scale, f64::from(at.y) / scale);
        // On the editor's own display it is a window that can be moved aside, so a single screen
        // is not covered; on any other it fills the display.
        let label = format!("{LABEL_PREFIX}{}", uuid::Uuid::new_v4());
        let mut builder = Window::builder(app, label)
            .title(title(name))
            .visible(true)
            .focused(false);
        if let Some(icon) = app.default_window_icon().cloned() {
            builder = builder.icon(icon).map_err(|err| err.to_string())?;
        }
        let window = if !fullscreen {
            // Each screen a little further in, so windows on one display do not hide each other.
            let step = 80.0 + 40.0 * route.index as f64;
            builder
                .inner_size(960.0, 540.0)
                .position(x + step, y + step)
                .build()
        } else {
            builder
                .decorations(false)
                .position(x, y)
                .inner_size(
                    f64::from(display.width) / scale,
                    f64::from(display.height) / scale,
                )
                .fullscreen(true)
                .build()
        }
        .map_err(|err| err.to_string())?;

        let result = self.start_render(app, window.clone(), display, name, fullscreen);
        if result.is_err() {
            let _ = window.destroy();
        }
        result
    }

    fn start_render(
        self: &Arc<Self>,
        app: &AppHandle,
        window: Window,
        display: &Display,
        name: &str,
        fullscreen: bool,
    ) -> Result<(), String> {
        let size = Arc::new(AtomicU64::new(pack(
            window.inner_size().unwrap_or_default(),
        )));
        let stop = Arc::new(AtomicBool::new(false));
        {
            let (size, stop, output) = (Arc::clone(&size), Arc::clone(&stop), Arc::clone(self));
            window.on_window_event(move |event| match event {
                WindowEvent::Resized(new) => size.store(pack(*new), Ordering::Relaxed),
                WindowEvent::Destroyed => {
                    stop.store(true, Ordering::Relaxed);
                    // Closed by the user: it stays closed until the display is chosen again.
                    if let Ok(mut live) = output.live.try_lock()
                        && live
                            .as_ref()
                            .is_some_and(|l| l.stop.load(Ordering::Relaxed))
                    {
                        *live = None;
                    }
                }
                _ => {}
            });
        }

        // The GPU surface is made on the main thread, as macOS requires; the device is started on
        // the render thread, which answers once it can draw.
        let (target_tx, target_rx) = std::sync::mpsc::channel();
        let target = window.clone();
        app.run_on_main_thread(move || {
            let _ = target_tx.send(Screen::target(target));
        })
        .map_err(|err| err.to_string())?;
        let target = match target_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(target)) => target,
            Ok(Err(err)) => return Err(err.to_string()),
            Err(_) => return Err("the window did not answer".into()),
        };

        let session = Arc::clone(&app.state::<SharedSession>());
        let cache = crate::video_commands::video_cache(app).map_err(|err| err.to_string())?;
        ensure_deck(&self.deck, app)?;
        let deck = Arc::clone(&self.deck);
        let shared_frame = Arc::clone(&self.frame);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (width, height) = unpack(size.load(Ordering::Relaxed));
        let transport = Arc::clone(&app.state::<SharedOutput>());
        let grid = Arc::clone(&app.state::<crate::vj_commands::SharedGrid>());
        let graph_feed = Arc::clone(&app.state::<SharedVideoOutput>().graph_feed);
        let modulation = Arc::clone(&app.state::<crate::modulation::SharedModulation>());
        let render_stop = Arc::clone(&stop);
        let frames = Arc::new(AtomicU64::new(0));
        let render_frames = Arc::clone(&frames);
        let pattern = Arc::clone(&self.pattern);
        let controls = Arc::clone(&self.controls);
        let screen_id = self.screen.clone();
        let document = self.document.clone();
        let assigned_display = display.id.clone();
        let app = app.clone();
        let render = move |screen| Render {
            app,
            screen,
            screen_id,
            document,
            assigned_display,
            deck,
            shared_frame,
            session,
            cache,
            transport,
            size,
            stop: render_stop,
            pattern,
            controls,
            screen_name: String::new(),
            enabled: true,
            timeline: None,
            quads: Vec::new(),
            outlines: Vec::new(),
            masks: Vec::new(),
            seen: (u64::MAX, String::new()),
            reader: None,
            cards: None,
            card_size: CARD_SIZE,
            card_slices: Vec::new(),
            card_caption: String::new(),
            card_frames: Vec::new(),
            card_ids: Vec::new(),
            card_seq: 0,
            decoding: None,
            players: Default::default(),
            timing_logged: Instant::now(),
            grid,
            graph_feed,
            modulation,
            vj: None,
            drawn: None,
            last_frame: None,
            frames: render_frames,
        };
        let thread = thread::Builder::new()
            .name("xhape-video-output".into())
            .spawn(move || match Screen::new(target, width, height) {
                Ok(screen) => {
                    if let Some(note) = xhape_render::backend_note() {
                        log::info!("{note}");
                    }
                    let adapter = screen.adapter();
                    let gpu = xhape_hardware::Gpu {
                        name: adapter.name.clone(),
                        vendor: adapter.vendor,
                        device: adapter.device,
                    };
                    let _ = ready_tx.send(Ok((screen.errors(), gpu)));
                    render(screen).run();
                }
                Err(err) => {
                    let _ = ready_tx.send(Err(err.to_string()));
                }
            })
            .map_err(|err| err.to_string())?;
        let started = ready_rx
            .recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|_| Err("the graphics device did not answer".into()));
        let (gpu_errors, gpu) = match started {
            Ok(started) => started,
            Err(err) => {
                stop.store(true, Ordering::Relaxed);
                return Err(err);
            }
        };
        *self.live.lock().unwrap_or_else(PoisonError::into_inner) = Some(Live {
            window,
            display: display.id.clone(),
            name: name.to_owned(),
            stop,
            thread: Some(thread),
            gpu_errors,
            fullscreen,
            frames,
            gpu,
        });
        Ok(())
    }

    /// Whether the window is open, and the last error it met.
    pub(super) fn state(&self) -> (bool, Option<String>) {
        let (open, gpu_error) = self
            .live
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .filter(|live| !live.stop.load(Ordering::Relaxed))
            .map_or((false, None), |live| {
                let error = live
                    .gpu_errors
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                (true, error)
            });
        let error = self
            .error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .or(gpu_error);
        (open, error)
    }
}
