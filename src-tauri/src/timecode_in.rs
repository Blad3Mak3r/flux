//! The external timecode the VJ clock shows: LTC from an audio input or MTC from a MIDI input,
//! as the preferences choose. A reader is shared while the clock or Preferences watches it.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use xhape_engine::chase::{Latest, LtcReader, MtcReader, Reading};
use xhape_engine::control_in::ListenError;

use crate::preferences::{Microphone, commands::timecode_inputs};
use crate::watch::{Changes, Watches};

/// How long to wait before trying again to open an input that failed.
const RETRY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Ltc,
    Mtc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InputState {
    /// No input is chosen in the preferences.
    Unset,
    /// The chosen input is not connected.
    Missing,
    /// The input is open and listening.
    Listening,
    /// The input could not be opened or stopped delivering.
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputStatus {
    pub state: InputState,
    /// What came in last, once something has.
    pub reading: Option<Reading>,
}

/// One open input, with the choice it was opened for.
struct Open<K, R> {
    choice: K,
    reader: Result<R, (InputState, Instant)>,
    latest: Arc<Latest>,
}

#[derive(Default)]
pub struct TimecodeIn {
    watchers: [usize; 2],
    ltc: Option<Open<Microphone, LtcReader>>,
    mtc: Option<Open<String, MtcReader>>,
}

pub type SharedTimecodeIn = Mutex<TimecodeIn>;

/// Keeps `slot` open on `choice`: opens it when the choice changed, or retries a failed one.
fn keep_open<'a, K: PartialEq + Clone, R>(
    slot: &'a mut Option<Open<K, R>>,
    choice: Option<&K>,
    open: impl FnOnce(&K, Arc<Latest>) -> Result<R, InputState>,
) -> Option<&'a Open<K, R>> {
    let Some(choice) = choice else {
        *slot = None;
        return None;
    };
    let stale = match slot {
        Some(current) if current.choice == *choice => {
            matches!(current.reader, Err((_, at)) if at.elapsed() >= RETRY)
        }
        _ => true,
    };
    if stale {
        // Drop the old reader first, so the device is free to open again.
        *slot = None;
        let latest = Arc::new(Latest::default());
        let reader = open(choice, Arc::clone(&latest)).map_err(|state| (state, Instant::now()));
        *slot = Some(Open {
            choice: choice.clone(),
            reader,
            latest,
        });
    }
    slot.as_ref()
}

fn status<K, R>(open: Option<&Open<K, R>>, failed: impl Fn(&R) -> bool) -> InputStatus {
    let Some(open) = open else {
        return InputStatus {
            state: InputState::Unset,
            reading: None,
        };
    };
    let state = match &open.reader {
        Ok(reader) if failed(reader) => InputState::Error,
        Ok(_) => InputState::Listening,
        Err((state, _)) => *state,
    };
    InputStatus {
        state,
        reading: open.latest.read(),
    }
}

/// Keeps the source open until its last watch ends.
struct Subscription {
    app: AppHandle,
    source: Source,
}

impl Subscription {
    fn new(app: AppHandle, source: Source) -> Self {
        app.state::<SharedTimecodeIn>()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .watchers[source as usize] += 1;
        Self { app, source }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.app
            .state::<SharedTimecodeIn>()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .unsubscribe(self.source);
    }
}

impl TimecodeIn {
    fn unsubscribe(&mut self, source: Source) {
        let count = &mut self.watchers[source as usize];
        *count -= 1;
        if *count == 0 {
            match source {
                Source::Ltc => self.ltc = None,
                Source::Mtc => self.mtc = None,
            }
        }
    }
}

/// Sends changes in the reading or input state, opening devices on the watch thread.
#[tauri::command]
pub fn timecode_in_watch(
    app: AppHandle,
    source: Source,
    watches: State<'_, Watches>,
    on_state: Channel<InputStatus>,
) {
    let mut subscription = None;
    let mut changes = Changes::default();
    watches.start(on_state, Duration::from_millis(30), move || {
        let input = subscription.get_or_insert_with(|| Subscription::new(app.clone(), source));
        changes.next(status_of(&input.app, source))
    });
}

fn status_of(app: &AppHandle, source: Source) -> InputStatus {
    let (ltc, mtc) = timecode_inputs(app);
    let inputs = app.state::<SharedTimecodeIn>();
    let mut inputs = inputs.lock().unwrap_or_else(PoisonError::into_inner);
    match source {
        Source::Ltc => {
            let open = keep_open(&mut inputs.ltc, ltc.as_ref(), |input, latest| {
                LtcReader::open(
                    input.driver.clone(),
                    input.device.clone(),
                    input.channel,
                    latest,
                )
                .map_err(|_| InputState::Missing)
            });
            status(open, LtcReader::failed)
        }
        Source::Mtc => {
            let open = keep_open(&mut inputs.mtc, mtc.as_ref(), |port, latest| {
                MtcReader::open(port, latest).map_err(|error| match error {
                    ListenError::Missing => InputState::Missing,
                    ListenError::Unavailable(_) => InputState::Error,
                })
            });
            status(open, |_| false)
        }
    }
}

/// The MIDI inputs MTC can come in on.
#[tauri::command]
pub fn timecode_midi_inputs() -> Result<Vec<String>, String> {
    xhape_engine::devices::list_midi_inputs()
        .map(|ports| ports.into_iter().map(|port| port.name).collect())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_watch_releases_only_its_source() {
        let mut inputs = TimecodeIn {
            watchers: [2, 1],
            ..TimecodeIn::default()
        };
        let microphone = Microphone {
            driver: None,
            device: "test input".into(),
            channel: 1,
        };
        keep_open(&mut inputs.ltc, Some(&microphone), |_, _| {
            Err(InputState::Missing)
        });
        keep_open(&mut inputs.mtc, Some(&"test port".to_owned()), |_, _| {
            Err(InputState::Missing)
        });

        inputs.unsubscribe(Source::Ltc);
        assert!(inputs.ltc.is_some());
        inputs.unsubscribe(Source::Ltc);
        assert!(inputs.ltc.is_none());
        assert!(inputs.mtc.is_some());
    }
}
