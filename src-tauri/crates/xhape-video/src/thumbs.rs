//! Small pictures of a video, for its clips on the timeline: one every second or so, side by side in
//! one JPEG strip, so the window loads a single image per video.

use std::path::Path;

use crate::decode::{VideoError, VideoFile};

/// Height of a thumbnail in pixels; its width follows the shape of the video.
pub const THUMB_HEIGHT: u32 = 54;
/// A JPEG is at most 65 535 pixels wide, so a long video gets fewer, further apart.
const MAX_THUMBS: u64 = 600;
/// Height of the one picture a VJ clip shows, large enough for a cell of the grid.
pub const POSTER_HEIGHT: u32 = 180;

/// A strip of thumbnails: `count` pictures of `width` x `height`, left to right, the `i`th of
/// them showing frame `i * every` of the video.
#[derive(Debug, Clone)]
pub struct Thumbs {
    pub width: u32,
    pub height: u32,
    pub count: u32,
    /// Frames of the video between two thumbnails.
    pub every: u64,
    /// Seconds of the video between two thumbnails.
    pub seconds: f64,
    pub jpeg: Vec<u8>,
}

/// Decodes the thumbnails of the video at `path`. It seeks to each one, so it reads a fraction of a
/// long video; it still takes a moment, so call it off the UI thread.
pub fn thumbnails(path: &Path) -> Result<Thumbs, VideoError> {
    thumbnails_with(path, &mut |_| ())
}

/// Like [`thumbnails`], telling `progress` how far it is (0 to 1) after each picture.
pub fn thumbnails_with(path: &Path, progress: &mut dyn FnMut(f32)) -> Result<Thumbs, VideoError> {
    strip(path, THUMB_HEIGHT, Sampling::Spread(MAX_THUMBS), progress)
}

/// Decodes only the first frame of the video at `path`, as a strip of one: what a VJ clip shows.
pub fn poster(path: &Path) -> Result<Thumbs, VideoError> {
    strip(path, POSTER_HEIGHT, Sampling::Spread(1), &mut |_| ())
}

/// Up to two seconds at thumbnail resolution for a silent VJ browser preview.
pub fn hover_preview(path: &Path) -> Result<Thumbs, VideoError> {
    strip(path, 90, Sampling::Intro, &mut |_| ())
}

enum Sampling {
    Spread(u64),
    Intro,
}

fn strip(
    path: &Path,
    height: u32,
    sampling: Sampling,
    progress: &mut dyn FnMut(f32),
) -> Result<Thumbs, VideoError> {
    if xhape_svg::is_svg(path) {
        return svg_strip(path, height);
    }
    let mut file = VideoFile::open(path)?;
    let info = file.info().clone();
    let width = (u64::from(info.width) * u64::from(height))
        .div_ceil(u64::from(info.height.max(1)))
        .clamp(1, u64::from(height) * 4) as u32;
    let per_second = u64::from(info.rate.num).div_ceil(u64::from(info.rate.den.max(1)));
    let (every, frames) = match sampling {
        Sampling::Spread(max) => (per_second.max(info.frames.div_ceil(max)), info.frames),
        Sampling::Intro => (per_second.div_ceil(12), info.frames.min(per_second * 2)),
    };
    let every = every.max(1);
    let count = frames.div_ceil(every).max(1);
    file.set_output_size(width, height);

    let row = width as usize * 4;
    let strip_row = row * count as usize;
    let mut strip = vec![0u8; strip_row * height as usize];
    for i in 0..count {
        progress(i as f32 / count as f32);
        // A frame that cannot be decoded leaves its place black.
        let Ok(frame) = file.frame((i * every).min(info.frames.saturating_sub(1))) else {
            continue;
        };
        let rgba = frame.rgba();
        for y in 0..height as usize {
            let from = &rgba[y * row..(y + 1) * row];
            let at = y * strip_row + i as usize * row;
            let to = &mut strip[at..at + row];
            to.copy_from_slice(from);
            // A transparent picture is shown over black, as the output shows it on its own.
            if frame.alpha {
                for pixel in to.as_chunks_mut::<4>().0 {
                    let a = u16::from(pixel[3]);
                    for c in &mut pixel[..3] {
                        *c = (u16::from(*c) * a / 255) as u8;
                    }
                }
            }
        }
    }
    let jpeg = jpeg(
        &strip,
        u16::try_from(width as u64 * count).unwrap_or(u16::MAX),
        height as u16,
    )?;
    Ok(Thumbs {
        width,
        height,
        count: count as u32,
        every,
        seconds: every as f64 * f64::from(info.rate.den) / f64::from(info.rate.num.max(1)),
        jpeg,
    })
}

/// A strip of one picture for an SVG, drawn at the thumbnail's size, over black.
fn svg_strip(path: &Path, height: u32) -> Result<Thumbs, VideoError> {
    let svg = crate::still::open_svg(path)?;
    let (w, h) = svg.size();
    let width = ((w * height as f32 / h).round() as u32).clamp(1, height * 4);
    let mut rgba = svg.rasterise(width, height, true);
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(pixel[3]);
        for c in &mut pixel[..3] {
            *c = (u16::from(*c) * a / 255) as u8;
        }
    }
    Ok(Thumbs {
        width,
        height,
        count: 1,
        every: 1,
        seconds: 0.0,
        jpeg: jpeg(&rgba, width.min(u32::from(u16::MAX)) as u16, height as u16)?,
    })
}

/// `width` x `height` pixels of RGBA as a JPEG, its alpha left out.
pub fn jpeg(rgba: &[u8], width: u16, height: u16) -> Result<Vec<u8>, VideoError> {
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 70)
        .encode(rgba, width, height, jpeg_encoder::ColorType::Rgba)
        .map_err(|err| VideoError::Encode(err.to_string()))?;
    Ok(jpeg)
}
