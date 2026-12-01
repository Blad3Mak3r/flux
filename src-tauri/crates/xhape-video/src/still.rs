//! Files that are one picture. An SVG is not FFmpeg's: it is drawn as vectors by `xhape-svg`, so
//! these ask it first and leave every other file to [`VideoFile`].

use std::path::Path;

use xhape_svg::Svg;

use crate::decode::{Frame, VideoError, VideoFile, VideoInfo};
use crate::mapping::Rate;

/// The rate an SVG is given: it is one frame, so only the shape of the number matters.
pub(crate) const SVG_RATE: Rate = Rate::new(25, 1);

pub(crate) fn open_svg(path: &Path) -> Result<Svg, VideoError> {
    Svg::open(path).map_err(|err| VideoError::Svg(err.to_string()))
}

/// What the file at `path` is: FFmpeg's reading of a video or image, or an SVG's one frame at its
/// own size.
pub fn info(path: &Path) -> Result<VideoInfo, VideoError> {
    if !xhape_svg::is_svg(path) {
        return Ok(VideoFile::open(path)?.info().clone());
    }
    let (width, height) = open_svg(path)?.size();
    Ok(VideoInfo {
        width: width.round().max(1.0) as u32,
        height: height.round().max(1.0) as u32,
        rate: SVG_RATE,
        frames: 1,
        codec: "svg".into(),
        profile: None,
        has_audio: false,
        alpha: true,
    })
}

/// The first picture of the file at `path`; an SVG is drawn with its longest side `longest` pixels
/// (FFmpeg's files come at their own size).
pub fn first_frame(path: &Path, longest: u32) -> Result<Frame, VideoError> {
    if !xhape_svg::is_svg(path) {
        return VideoFile::open(path)?.frame(0);
    }
    let svg = open_svg(path)?;
    let (w, h) = svg.size();
    let scale = longest.max(1) as f32 / w.max(h);
    let (width, height) = (
        ((w * scale).round() as u32).max(1),
        ((h * scale).round() as u32).max(1),
    );
    Ok(Frame {
        texture: None,
        index: 0,
        width,
        height,
        rgba: svg.rasterise(width, height, true),
        alpha: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_svg_is_one_transparent_frame() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("logo.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="10" height="10" fill="#fff"/></svg>"##,
        )
        .unwrap();
        let info = info(&path).unwrap();
        assert_eq!((info.width, info.height, info.frames), (40, 20, 1));
        let frame = first_frame(&path, 100).unwrap();
        assert_eq!((frame.width, frame.height), (100, 50));
        assert!(frame.alpha);
        assert_eq!(frame.rgba.len(), 100 * 50 * 4);
    }
}
