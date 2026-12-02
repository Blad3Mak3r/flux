use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::decode::{Decoding, Frame, VideoError, VideoFile, VideoInfo};

/// What the decoding thread did, counted for the `xhape-log` lane to write: the thread never logs.
#[derive(Debug, Default)]
pub struct PlayerStats {
    /// Frames handed to `latest`.
    pub decoded: AtomicU64,
    /// Requests dropped because a newer one arrived before they were decoded.
    pub skipped: AtomicU64,
    /// Requests that failed to decode (past the end, a damaged file).
    pub errors: AtomicU64,
    /// Where the frames are decoded now: it changes to the CPU when the GPU fails.
    pub decoding: Mutex<Decoding>,
    /// Time spent in `VideoFile::frame` (decode and conversion) by the frames that decoded.
    timing: TimingCounters,
}

/// How long the frames decoded since the last [`PlayerStats::take_timing`] took.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DecodeTiming {
    pub frames: u64,
    pub total_nanos: u64,
    pub max_nanos: u64,
}

#[derive(Debug, Default)]
struct TimingCounters {
    frames: AtomicU64,
    total_nanos: AtomicU64,
    max_nanos: AtomicU64,
}

impl PlayerStats {
    /// Counts a frame that took `nanos` to decode.
    fn record_decode(&self, nanos: u64) {
        self.timing.frames.fetch_add(1, Ordering::Relaxed);
        self.timing.total_nanos.fetch_add(nanos, Ordering::Relaxed);
        self.timing.max_nanos.fetch_max(nanos, Ordering::Relaxed);
    }

    /// The decode timing since the last call, which starts counting again from zero.
    pub fn take_timing(&self) -> DecodeTiming {
        DecodeTiming {
            frames: self.timing.frames.swap(0, Ordering::Relaxed),
            total_nanos: self.timing.total_nanos.swap(0, Ordering::Relaxed),
            max_nanos: self.timing.max_nanos.swap(0, Ordering::Relaxed),
        }
    }
}

/// How far a player has got opening its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerState {
    /// FFmpeg is still opening the file.
    Pending,
    /// The file is open: [`VideoPlayer::info`] answers and frames are decoded.
    Ready,
    /// The file could not be opened.
    Failed,
}

/// Decodes one video file on a thread of its own. The caller asks for the frame the clock is at
/// ([`VideoPlayer::request`]) and reads the newest decoded one ([`VideoPlayer::latest`]); only the
/// newest request is decoded, so a slow decode drops frames instead of falling behind the clock.
pub struct VideoPlayer {
    requests: Option<Sender<u64>>,
    latest: Arc<Mutex<Option<Arc<Frame>>>>,
    stats: Arc<PlayerStats>,
    /// What the thread found when it opened the file; empty while it is still opening.
    opened: Arc<OnceLock<Result<VideoInfo, VideoError>>>,
    path: PathBuf,
    asset: String,
    thread: Option<JoinHandle<()>>,
}

impl VideoPlayer {
    /// Starts the thread that opens the file (FFmpeg's state stays there) and returns at once:
    /// the open can take long, and this is called on the render path. See [`state`](Self::state).
    pub fn start(path: impl Into<PathBuf>) -> std::io::Result<Self> {
        let path = path.into();
        let (requests, inbox) = mpsc::channel();
        let opened = Arc::new(OnceLock::new());
        let latest = Arc::new(Mutex::new(None));
        let stats = Arc::new(PlayerStats::default());
        let thread = thread::Builder::new().name("xhape-video".into()).spawn({
            let latest = Arc::clone(&latest);
            let stats = Arc::clone(&stats);
            let opened = Arc::clone(&opened);
            let path = path.clone();
            move || match VideoFile::open_accelerated(&path) {
                Ok(file) => {
                    *stats
                        .decoding
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) = file.decoding();
                    let _ = opened.set(Ok(file.info().clone()));
                    run(file, &inbox, &latest, &stats);
                }
                Err(err) => {
                    let _ = opened.set(Err(err));
                }
            }
        })?;
        Ok(Self {
            requests: Some(requests),
            latest,
            stats,
            opened,
            path,
            asset: String::new(),
            thread: Some(thread),
        })
    }

    /// Whether the file is open yet. Never blocks.
    pub fn state(&self) -> PlayerState {
        // Read before the result: a thread that ended has left its result behind.
        let ended = self.thread.as_ref().is_some_and(JoinHandle::is_finished);
        match self.opened.get() {
            Some(Ok(_)) => PlayerState::Ready,
            Some(Err(_)) => PlayerState::Failed,
            // The thread ended without a word: it panicked while opening.
            None if ended => PlayerState::Failed,
            None => PlayerState::Pending,
        }
    }

    /// What the file holds, `None` until it is open (or if it never opens).
    pub fn info(&self) -> Option<&VideoInfo> {
        self.opened.get()?.as_ref().ok()
    }

    /// The file this player opens.
    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    /// Drops the newest decoded frame, so a player taken back after a while does not show the
    /// place it stopped at before the frame asked for is decoded.
    pub fn forget(&self) {
        *self.latest.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Labels the player with the video asset id it plays, for [`crate::VideoDeck`].
    pub fn for_asset(mut self, asset: &str) -> Self {
        asset.clone_into(&mut self.asset);
        self
    }

    /// The asset id given with [`for_asset`](Self::for_asset); empty otherwise.
    pub fn asset(&self) -> &str {
        &self.asset
    }

    /// Asks for the frame at `index` (see [`crate::source_frame`]). Never blocks.
    pub fn request(&self, index: u64) {
        if let Some(requests) = &self.requests {
            // The thread only stops when this player is dropped.
            let _ = requests.send(index);
        }
    }

    /// The newest frame decoded, `None` until the first one is ready.
    pub fn latest(&self) -> Option<Arc<Frame>> {
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn stats(&self) -> &PlayerStats {
        &self.stats
    }

    /// Where its frames are decoded now.
    pub fn decoding(&self) -> Decoding {
        *self
            .stats
            .decoding
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        // Closing the channel ends the thread's loop.
        self.requests = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    mut file: VideoFile,
    inbox: &Receiver<u64>,
    latest: &Mutex<Option<Arc<Frame>>>,
    stats: &PlayerStats,
) {
    while let Ok(mut index) = inbox.recv() {
        // Only the newest request matters: the clock has moved past the others.
        for newer in inbox.try_iter() {
            index = newer;
            stats.skipped.fetch_add(1, Ordering::Relaxed);
        }
        let shown = latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|frame| frame.index);
        if shown == Some(index) {
            continue;
        }
        let started = Instant::now();
        let decoded = file.frame(index);
        let nanos = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        *stats
            .decoding
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = file.decoding();
        match decoded {
            Ok(frame) => {
                *latest.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(frame));
                stats.decoded.fetch_add(1, Ordering::Relaxed);
                stats.record_decode(nanos);
            }
            Err(_) => {
                stats.errors.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

#[cfg(test)]
impl VideoPlayer {
    /// A player whose file never finishes opening, for tests that must not need FFmpeg.
    pub(crate) fn pending(asset: &str) -> Self {
        Self {
            requests: None,
            latest: Arc::default(),
            stats: Arc::default(),
            opened: Arc::default(),
            path: PathBuf::new(),
            asset: asset.to_owned(),
            thread: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_is_read_and_reset() {
        let stats = PlayerStats::default();
        stats.record_decode(4_000_000);
        stats.record_decode(10_000_000);
        assert_eq!(
            stats.take_timing(),
            DecodeTiming {
                frames: 2,
                total_nanos: 14_000_000,
                max_nanos: 10_000_000
            }
        );
        assert_eq!(stats.take_timing(), DecodeTiming::default());
    }
}
