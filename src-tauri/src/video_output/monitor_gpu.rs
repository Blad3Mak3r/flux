use super::*;
use xhape_render::{Captured, Item, Post};

/// How long the first readback of a screen may take: it includes making the shaders and pipelines.
const FIRST_READBACK: Duration = Duration::from_secs(5);
/// How long any later readback may take before the GPU is given up for a while.
const READBACK: Duration = Duration::from_secs(1);
/// How long the CPU draws after the first fallback before the GPU is tried again.
const RETRY_AFTER: Duration = Duration::from_secs(10);
/// The longest the CPU draws before the GPU is tried again; each fallback in a row doubles the wait.
const RETRY_MAX: Duration = Duration::from_secs(300);

/// When a monitor that fell back to the CPU may try the GPU again.
#[derive(Default)]
struct Cooldown {
    /// The failures since the GPU last worked.
    failures: u32,
    until: Option<Instant>,
}

impl Cooldown {
    /// The GPU failed at `now`: wait [`RETRY_AFTER`], doubled for each failure before, at most
    /// [`RETRY_MAX`].
    fn fail(&mut self, now: Instant) {
        let wait = RETRY_AFTER
            .saturating_mul(1u32.checked_shl(self.failures).unwrap_or(u32::MAX))
            .min(RETRY_MAX);
        self.until = Some(now + wait);
        self.failures = self.failures.saturating_add(1);
    }

    /// Whether the GPU is not waiting out a failure at `now`.
    fn ready(&self, now: Instant) -> bool {
        self.until.is_none_or(|until| now >= until)
    }

    /// The GPU delivered a picture: forget the failures; `true` when it had failed before.
    fn worked(&mut self) -> bool {
        let retried = self.failures > 0;
        *self = Self::default();
        retried
    }
}

/// The editor submits a small render and uses the latest completed readback without waiting.
/// A snapshot waits for its own full-resolution readback.
/// A GPU that fails or is too slow falls back to the CPU for a while (see [`Cooldown`]).
#[derive(Default)]
pub(super) struct MonitorGpu {
    screen: Option<Screen>,
    cooldown: Cooldown,
    /// Whether this screen has delivered a picture; the first readback is allowed longer.
    warmed: bool,
    tag: u64,
    pending: Vec<(u64, String)>,
    ready: HashMap<String, Captured>,
    progress: Option<Instant>,
}

impl MonitorGpu {
    /// Drop old replies when the grid changes, while retaining textures and feedback history.
    pub(super) fn invalidate(&mut self) {
        self.pending.clear();
        self.ready.clear();
        self.progress = None;
    }

    pub(super) fn forget_history(&mut self) {
        if let Some(screen) = &mut self.screen {
            screen.forget_capture_history();
        }
    }

    pub(super) fn draw(
        &mut self,
        key: &str,
        items: &[Item<'_>],
        size: (u32, u32),
        post: &Post,
        wait: bool,
    ) -> Option<Vec<u8>> {
        if !self.cooldown.ready(Instant::now()) {
            return None;
        }
        if let Some(screen) = &mut self.screen
            && screen.device_lost()
            && screen.recover().is_err()
        {
            self.screen = None;
        }
        if self.screen.is_none() {
            match Screen::offscreen() {
                Ok(screen) => self.screen = Some(screen),
                Err(error) => {
                    self.fallback(error);
                    return None;
                }
            }
        }
        let screen = self.screen.as_mut()?;
        self.tag += 1;
        self.pending.push((self.tag, key.to_owned()));
        let mut frames = screen.capture(items, size, post, self.tag);
        if wait {
            frames.extend(screen.capture_finish());
        }
        for frame in frames {
            if let Some((_, scope)) = self.pending.iter().find(|(tag, _)| *tag == frame.tag)
                && self
                    .ready
                    .get(scope)
                    .is_none_or(|previous| previous.tag < frame.tag)
            {
                self.ready.insert(scope.clone(), frame);
                self.progress = Some(Instant::now());
                self.warmed = true;
            }
        }
        self.pending.retain(|(tag, _)| screen.capture_pending(*tag));
        let progress = self.progress.get_or_insert_with(Instant::now);
        let error = screen
            .errors()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(error) = error {
            self.fallback(error);
            return None;
        }
        let allowed = if self.warmed {
            READBACK
        } else {
            FIRST_READBACK
        };
        if progress.elapsed() >= allowed {
            self.fallback("GPU readback timed out");
            return None;
        }
        let frame = self.ready.get(key)?;
        let picture = ((frame.width, frame.height) == size && (!wait || frame.tag == self.tag))
            .then(|| pack_picture(size, &frame.rgba))?;
        if self.cooldown.worked() {
            log::info!("VJ monitor: the GPU works again");
        }
        static ANNOUNCED: std::sync::Once = std::sync::Once::new();
        ANNOUNCED.call_once(|| log::info!("VJ monitor: drawing on the GPU"));
        Some(picture)
    }

    fn fallback(&mut self, error: impl std::fmt::Display) {
        log::warn!("VJ monitor: falling back to CPU: {error}");
        let mut cooldown = std::mem::take(&mut self.cooldown);
        cooldown.fail(Instant::now());
        *self = Self {
            cooldown,
            ..Self::default()
        };
    }
}

pub(super) fn pack_picture((width, height): (u32, u32), rgba: &[u8]) -> Vec<u8> {
    let mut picture = Vec::with_capacity(4 + rgba.len());
    picture.extend_from_slice(&(width as u16).to_le_bytes());
    picture.extend_from_slice(&(height as u16).to_le_bytes());
    picture.extend_from_slice(rgba);
    picture
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_gpu_is_tried_again_after_a_growing_wait() {
        let start = Instant::now();
        let mut cooldown = Cooldown::default();
        assert!(cooldown.ready(start));
        cooldown.fail(start);
        assert!(!cooldown.ready(start + RETRY_AFTER - Duration::from_millis(1)));
        assert!(cooldown.ready(start + RETRY_AFTER));
        cooldown.fail(start);
        assert!(!cooldown.ready(start + RETRY_AFTER));
        assert!(cooldown.ready(start + RETRY_AFTER * 2));
        for _ in 0..40 {
            cooldown.fail(start);
        }
        assert!(cooldown.ready(start + RETRY_MAX));
        assert!(!cooldown.ready(start + RETRY_MAX - Duration::from_millis(1)));
    }

    #[test]
    fn a_gpu_that_works_forgets_its_failures() {
        let start = Instant::now();
        let mut cooldown = Cooldown::default();
        assert!(!cooldown.worked());
        cooldown.fail(start);
        assert!(cooldown.worked());
        assert!(cooldown.ready(start));
        assert!(!cooldown.worked());
    }
}
