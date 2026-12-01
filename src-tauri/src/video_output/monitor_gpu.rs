use super::*;
use xhape_render::{Captured, Item, Post};

/// The editor submits a small render and uses the latest completed readback without waiting.
/// A snapshot waits for its own full-resolution readback.
/// A GPU that never completes a copy falls back to the CPU for the rest of this monitor session.
#[derive(Default)]
pub(super) struct MonitorGpu {
    screen: Option<Screen>,
    unavailable: bool,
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
        if self.unavailable {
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
        if progress.elapsed() >= Duration::from_secs(1) {
            self.fallback("GPU readback timed out");
            return None;
        }
        let frame = self.ready.get(key)?;
        let picture = ((frame.width, frame.height) == size && (!wait || frame.tag == self.tag))
            .then(|| pack_picture(size, &frame.rgba))?;
        static ANNOUNCED: std::sync::Once = std::sync::Once::new();
        ANNOUNCED.call_once(|| log::info!("VJ monitor: drawing on the GPU"));
        Some(picture)
    }

    fn fallback(&mut self, error: impl std::fmt::Display) {
        log::warn!("VJ monitor: falling back to CPU: {error}");
        *self = Self {
            unavailable: true,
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
