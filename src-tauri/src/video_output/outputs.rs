use super::*;

impl VideoOutputs {
    /// The deck every screen draws from, which the recorder shares.
    pub(crate) fn deck(&self) -> &SharedDeck {
        &self.deck
    }

    /// Media was relinked: clips and logos that could not be opened are tried again.
    pub fn retry_media(&self) {
        retry_logos();
        if let Some(deck) = self
            .deck
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
        {
            deck.retry_failed();
        }
    }

    /// Reconciles the open windows with the assigned screens in this document.
    fn sync(
        &self,
        app: &AppHandle,
        document: Option<&str>,
        routes: &[Route],
        displays: &[(Display, Monitor)],
    ) {
        let (gone, wanted) = {
            let mut outputs = self.outputs.lock().unwrap_or_else(PoisonError::into_inner);
            if self.closing.load(Ordering::Relaxed) {
                return;
            }
            let gone: Vec<_> = outputs
                .extract_if(.., |id, output| {
                    Some(output.document.as_str()) != document
                        || !routes.iter().any(|route| &route.id == id)
                })
                .map(|(_, output)| output)
                .collect();
            let wanted: Vec<_> = document
                .into_iter()
                .flat_map(|document| routes.iter().map(move |route| (document, route)))
                .map(|(document, route)| {
                    let output = outputs.entry(route.id.clone()).or_insert_with(|| {
                        Arc::new(VideoOutput {
                            document: document.into(),
                            screen: route.id.clone(),
                            live: Mutex::default(),
                            error: Mutex::default(),
                            pattern: Arc::clone(&self.pattern),
                            controls: Arc::clone(&self.controls),
                            deck: Arc::clone(&self.deck),
                            frame: Arc::clone(&self.frame),
                        })
                    });
                    Arc::clone(output)
                })
                .collect();
            (gone, wanted)
        };
        for output in gone {
            output.close();
        }
        let session = app.state::<SharedSession>();
        for (output, route) in wanted.into_iter().zip(routes) {
            if self.closing.load(Ordering::Relaxed)
                || session
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .document_id()
                    != document
            {
                break;
            }
            let display = displays.iter().find(|(d, _)| d.id == route.display);
            output.apply(app, route, display);
            if self.closing.load(Ordering::Relaxed) {
                output.close();
            }
        }
    }

    fn status(&self, app: &AppHandle) -> VideoOutputStatus {
        let displays: Vec<Display> = displays(app).into_iter().map(|(d, _)| d).collect();
        let (document, screens) = {
            let session = app.state::<SharedSession>();
            let session = session.lock().unwrap_or_else(PoisonError::into_inner);
            (
                session.document_id().map(str::to_owned),
                session.video_screens(),
            )
        };
        let outputs = self.outputs.lock().unwrap_or_else(PoisonError::into_inner);
        let screens = screens
            .into_iter()
            .map(|screen| {
                let chosen = screen.display;
                let missing = chosen
                    .as_ref()
                    .is_some_and(|id| !displays.iter().any(|d| &d.id == id));
                let (open, error) = outputs
                    .get(&screen.id)
                    .filter(|output| Some(output.document.as_str()) == document.as_deref())
                    .map_or((false, None), |output| output.state());
                ScreenStatus {
                    id: screen.id,
                    name: screen.name,
                    chosen,
                    fullscreen: screen.fullscreen,
                    open,
                    missing,
                    error,
                }
            })
            .collect();
        let decoding = self
            .deck
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .and_then(xhape_video::VideoDeck::decoding)
            .map(decoding_name);
        VideoOutputStatus {
            displays,
            screens,
            decoding,
        }
    }

    /// Snapshots the counters of open output windows without retaining their locks.
    pub(crate) fn hardware_outputs(&self) -> Vec<HardwareOutput> {
        self.outputs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter_map(|(screen, output)| {
                let live = output.live.lock().unwrap_or_else(PoisonError::into_inner);
                let live = live
                    .as_ref()
                    .filter(|live| !live.stop.load(Ordering::Relaxed))?;
                Some(HardwareOutput {
                    screen: screen.clone(),
                    frames: live.frames.load(Ordering::Relaxed),
                    gpu: live.gpu.clone(),
                })
            })
            .collect()
    }

    /// Closes every window for good: the app is quitting.
    fn close_all(&self) {
        self.closing.store(true, Ordering::Relaxed);
        let outputs =
            std::mem::take(&mut *self.outputs.lock().unwrap_or_else(PoisonError::into_inner));
        for output in outputs.into_values() {
            output.close();
        }
    }
}

/// Closes the windows when the last window of the editor goes, so the app quits with it: a window
/// without a webview would otherwise keep it running with nothing to bring the editor back.
pub fn window_gone(app: &AppHandle, label: &str) {
    if !label.starts_with(LABEL_PREFIX) && app.webview_windows().is_empty() {
        app.state::<SharedVideoOutput>().close_all();
        app.exit(0);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Route {
    pub id: String,
    pub name: String,
    pub display: String,
    pub fullscreen: Option<bool>,
    pub index: usize,
}

/// Follows the open project and connected monitors. No project means no output windows.
pub fn restore(app: &AppHandle) {
    let outputs = Arc::clone(&app.state::<SharedVideoOutput>());
    let session = Arc::clone(&app.state::<SharedSession>());
    let mut document = None;
    let mut routes = Vec::new();
    let mut screens = Vec::new();
    let mut revision = None;
    while !outputs.closing.load(Ordering::Relaxed) {
        let update = {
            let session = session.lock().unwrap_or_else(PoisonError::into_inner);
            let key = (session.document_id(), session.revision().0);
            if revision
                .as_ref()
                .is_some_and(|(id, rev): &(Option<String>, u64)| (id.as_deref(), *rev) == key)
            {
                None
            } else {
                revision = Some((key.0.map(str::to_owned), key.1));
                Some(session.video_screens())
            }
        };
        let next_document = revision.as_ref().and_then(|(id, _)| id.as_deref());
        let new_document = document.as_deref() != next_document;
        let next_routes: Option<Vec<_>> = update.map(|current| {
            current
                .into_iter()
                .enumerate()
                .filter_map(|(index, screen)| {
                    Some(Route {
                        id: screen.id,
                        name: screen.name,
                        display: screen.display?,
                        fullscreen: screen.fullscreen,
                        index,
                    })
                })
                .collect()
        });
        let wanted = next_routes.as_deref().unwrap_or(&routes);
        let available = if wanted.is_empty() {
            Vec::new()
        } else {
            displays(app)
        };
        let next_screens: Vec<_> = available
            .iter()
            .map(|(display, _)| display.clone())
            .collect();
        if new_document {
            outputs.pattern.store(false, Ordering::Relaxed);
            outputs.controls.disabled.store(false, Ordering::Relaxed);
            outputs.controls.card.store(false, Ordering::Relaxed);
            document = next_document.map(str::to_owned);
        }
        if new_document || wanted != routes || next_screens != screens {
            outputs.sync(app, next_document, wanted, &available);
            screens = next_screens;
        }
        if let Some(next_routes) = next_routes {
            routes = next_routes;
        }
        thread::sleep(Duration::from_millis(400));
    }
}

/// Sends the displays and the state of each output screen whenever they change.
#[tauri::command]
pub fn video_output_status_watch(
    app: AppHandle,
    output: State<'_, SharedVideoOutput>,
    watches: State<'_, crate::watch::Watches>,
    on_state: tauri::ipc::Channel<VideoOutputStatus>,
) {
    let output = Arc::clone(&output);
    let mut changes = crate::watch::Changes::default();
    watches.start(on_state, Duration::from_secs(2), move || {
        changes.next(output.status(&app))
    });
}
