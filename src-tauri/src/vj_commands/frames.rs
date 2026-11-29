use super::*;
use crate::video_output::{Scope, SharedVideoOutput};
use std::collections::HashMap;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;
use tauri::ipc::Response;

const FRAME_EVERY: Duration = Duration::from_millis(33);
const UNACKNOWLEDGED: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct FrameStreams(Arc<Mutex<HashMap<u32, SyncSender<()>>>>);

/// The subject of a monitor, before it is converted to a small RGBA frame.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", content = "id", rename_all = "camelCase")]
pub enum FrameSource {
    Composition,
    Layer(String),
    Group(String),
    Preview(String),
    Screen(String),
}

impl FrameSource {
    fn picture(
        &self,
        output: &SharedVideoOutput,
        app: &AppHandle,
    ) -> std::result::Result<Vec<u8>, String> {
        match self {
            Self::Composition => Ok(output.composition(app)?.unwrap_or_default()),
            Self::Layer(id) => output.scoped(app, &Scope::Layer(id.clone())),
            Self::Group(id) => output.scoped(app, &Scope::Group(id.clone())),
            Self::Preview(clip) => output.preview(app, Some(clip)),
            Self::Screen(id) => output.screen_frame(app, id),
        }
    }
}

/// Sends one binary picture at a time, with the canvas acknowledging each before we render again.
#[tauri::command]
pub fn vj_frames_watch(
    app: AppHandle,
    output: State<'_, SharedVideoOutput>,
    streams: State<'_, FrameStreams>,
    source: FrameSource,
    on_frame: Channel<Response>,
) -> std::result::Result<(), String> {
    let id = on_frame.id();
    let output = Arc::clone(&output);
    let streams = Arc::clone(&streams.0);
    let (ready, canvas) = sync_channel(1);
    streams
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id, ready);
    let active = Arc::clone(&streams);
    let worker_output = Arc::clone(&output);
    let worker = thread::Builder::new()
        .name("flux-vj-monitor".into())
        .spawn(move || {
            let mut failed = false;
            while active
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contains_key(&id)
            {
                let started = Instant::now();
                let bytes = match source.picture(&worker_output, &app) {
                    Ok(bytes) => {
                        if std::mem::take(&mut failed) {
                            log::info!("VJ monitor {source:?}: frame rendering recovered");
                        }
                        bytes
                    }
                    Err(error) => {
                        if !failed {
                            log::warn!("VJ monitor {source:?}: frame rendering failed: {error}");
                            failed = true;
                        }
                        Vec::new()
                    }
                };
                if on_frame.send(Response::new(bytes)).is_err()
                    || canvas.recv_timeout(UNACKNOWLEDGED).is_err()
                {
                    break;
                }
                thread::sleep(FRAME_EVERY.saturating_sub(started.elapsed()));
            }
            finish(&active, &worker_output, id);
        });
    if let Err(error) = worker {
        finish(&streams, &output, id);
        return Err(error.to_string());
    }
    Ok(())
}

fn finish(streams: &Mutex<HashMap<u32, SyncSender<()>>>, output: &SharedVideoOutput, id: u32) {
    let mut streams = streams.lock().unwrap_or_else(PoisonError::into_inner);
    streams.remove(&id);
    if streams.is_empty() {
        output.release_monitor_gpu();
    }
}

#[tauri::command]
pub fn vj_frames_ready(streams: State<'_, FrameStreams>, id: u32) {
    if let Some(stream) = streams
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&id)
    {
        let _ = stream.try_send(());
    }
}

#[tauri::command]
pub fn vj_frames_stop(streams: State<'_, FrameStreams>, id: u32) {
    streams
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::TryRecvError;

    #[test]
    fn ending_a_stream_should_disconnect_its_credit_receiver() {
        let streams = FrameStreams::default();
        let (ready, canvas) = sync_channel(1);
        streams.0.lock().unwrap().insert(7, ready);
        let output = SharedVideoOutput::default();
        finish(&streams.0, &output, 7);
        assert_eq!(canvas.try_recv(), Err(TryRecvError::Disconnected));
        assert!(streams.0.lock().unwrap().is_empty());
    }
}
