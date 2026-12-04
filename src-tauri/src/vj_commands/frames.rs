use super::*;
use crate::video_output::{Scope, SharedVideoOutput};
use std::collections::HashMap;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;
use tauri::ipc::Response;

/// The pace of a monitor stream: one sixtieth of a second.
const FRAME_EVERY: Duration = Duration::from_micros(16_667);
const UNACKNOWLEDGED: Duration = Duration::from_secs(2);
/// How often a stream writes its timing summary to the log.
const REPORT_EVERY: Duration = Duration::from_secs(30);

/// One stream's timings over a window, written to the log as a single line.
struct StreamStats {
    since: Instant,
    frames: u32,
    bytes: usize,
    size: Option<(u16, u16)>,
    render: (Duration, Duration),
    ack: (Duration, Duration),
    trace: crate::video_output::trace::MonitorTrace,
}

impl StreamStats {
    fn new() -> Self {
        Self {
            since: Instant::now(),
            frames: 0,
            bytes: 0,
            size: None,
            render: (Duration::ZERO, Duration::ZERO),
            ack: (Duration::ZERO, Duration::ZERO),
            trace: Default::default(),
        }
    }

    /// Records one frame: its first four bytes and size, the render time and the
    /// send-to-acknowledgement time.
    fn add(&mut self, head: Option<[u8; 4]>, len: usize, render: Duration, ack: Duration) {
        self.frames += 1;
        self.bytes += len;
        if let Some([w0, w1, h0, h1]) = head {
            self.size = Some((u16::from_le_bytes([w0, w1]), u16::from_le_bytes([h0, h1])));
        }
        self.render = (self.render.0 + render, self.render.1.max(render));
        self.ack = (self.ack.0 + ack, self.ack.1.max(ack));
        let trace = crate::video_output::trace::take();
        self.trace.lock_wait += trace.lock_wait;
        self.trace.cached += trace.cached;
        self.trace.gpu += trace.gpu;
        self.trace.cpu += trace.cpu;
    }

    /// The summary line, or `None` when no frame was sent.
    fn line(&self, name: &str, elapsed: Duration) -> Option<String> {
        if self.frames == 0 {
            return None;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let frames = f64::from(self.frames);
        let secs = elapsed.as_secs_f64().max(f64::EPSILON);
        let (width, height) = self.size.unwrap_or_default();
        Some(format!(
            "VJ monitor {name}: {:.1} fps over {:.0} s, frame {width}x{height} {} KB; \
             render avg {:.1} ms max {:.1} ms (lock wait avg {:.1} ms), \
             ipc+paint avg {:.1} ms max {:.1} ms; frames gpu {} cpu {} cached {}",
            frames / secs,
            secs,
            self.bytes / self.frames as usize / 1000,
            ms(self.render.0) / frames,
            ms(self.render.1),
            ms(self.trace.lock_wait) / frames,
            ms(self.ack.0) / frames,
            ms(self.ack.1),
            self.trace.gpu,
            self.trace.cpu,
            self.trace.cached,
        ))
    }

    /// Writes the line and starts a new window.
    fn report(&mut self, name: &str) {
        if let Some(line) = self.line(name, self.since.elapsed()) {
            log::info!("{line}");
        }
        *self = Self::new();
    }
}

#[derive(Default)]
pub struct FrameStreams(Arc<Mutex<HashMap<u32, SyncSender<()>>>>);

/// The subject of a monitor, before it is converted to a small RGBA frame.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", content = "id", rename_all = "camelCase")]
pub enum FrameSource {
    Composition,
    Mapping,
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
            Self::Mapping => Ok(output.mapping_composition(app)?.unwrap_or_default()),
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
        .name("xhape-vj-monitor".into())
        .spawn(move || {
            let mut failed = false;
            let name = format!("{source:?}");
            let mut stats = StreamStats::new();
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
                let rendered = started.elapsed();
                let sent = Instant::now();
                let (head, len) = (bytes.first_chunk::<4>().copied(), bytes.len());
                if on_frame.send(Response::new(bytes)).is_err()
                    || canvas.recv_timeout(UNACKNOWLEDGED).is_err()
                {
                    break;
                }
                stats.add(head, len, rendered, sent.elapsed());
                if stats.since.elapsed() >= REPORT_EVERY {
                    stats.report(&name);
                }
                thread::sleep(FRAME_EVERY.saturating_sub(started.elapsed()));
            }
            stats.report(&name);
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
    fn stats_should_format_averages_and_maxima() {
        let mut stats = StreamStats::new();
        let ms = Duration::from_millis;
        let head = Some([0xE0, 0x01, 0x0E, 0x01]);
        stats.add(head, 518_400, ms(2), ms(4));
        stats.add(head, 518_400, ms(6), ms(8));
        let line = stats.line("Composition", Duration::from_secs(1)).unwrap();
        assert_eq!(
            line,
            "VJ monitor Composition: 2.0 fps over 1 s, frame 480x270 518 KB; \
             render avg 4.0 ms max 6.0 ms (lock wait avg 0.0 ms), \
             ipc+paint avg 6.0 ms max 8.0 ms; frames gpu 0 cpu 0 cached 0"
        );
        assert!(
            StreamStats::new()
                .line("x", Duration::from_secs(1))
                .is_none()
        );
    }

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
