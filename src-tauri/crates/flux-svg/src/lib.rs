//! SVG files as pictures. A file is parsed once into an [`Svg`] and rasterised as vectors, at
//! whatever size it will be drawn, so a logo stays sharp on any output. This crate never logs: it
//! runs on the render path.

use std::path::Path;
use std::sync::Arc;

use resvg::{tiny_skia, usvg};

/// Why an SVG could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SvgError {
    #[error("cannot read the file: {0}")]
    Io(#[from] std::io::Error),
    #[error("not a valid SVG: {0}")]
    Parse(String),
}

/// Whether `path` names an SVG file, by its extension.
pub fn is_svg(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
}

/// A parsed SVG drawing.
pub struct Svg {
    tree: usvg::Tree,
}

impl Svg {
    /// Reads and parses the file at `path`. Relative `<image>` links resolve from its folder, and
    /// `<text>` uses the system fonts.
    pub fn open(path: &Path) -> Result<Self, SvgError> {
        let data = std::fs::read(path)?;
        let mut fontdb = usvg::fontdb::Database::new();
        fontdb.load_system_fonts();
        let options = usvg::Options {
            resources_dir: path.parent().map(Path::to_path_buf),
            fontdb: Arc::new(fontdb),
            ..Default::default()
        };
        Self::parse(&data, &options)
    }

    /// Parses SVG `data` with the default options.
    pub fn from_data(data: &[u8]) -> Result<Self, SvgError> {
        Self::parse(data, &usvg::Options::default())
    }

    fn parse(data: &[u8], options: &usvg::Options) -> Result<Self, SvgError> {
        let tree =
            usvg::Tree::from_data(data, options).map_err(|e| SvgError::Parse(e.to_string()))?;
        Ok(Self { tree })
    }

    /// The drawing's own size in pixels.
    pub fn size(&self) -> (f32, f32) {
        let size = self.tree.size();
        (size.width(), size.height())
    }

    /// The drawing as straight (not premultiplied) RGBA of `width` x `height`, transparent where
    /// nothing is drawn. With `keep_aspect` the drawing is fitted whole and centred with its shape
    /// kept; without it, it is stretched to fill the whole of `width` x `height`.
    pub fn rasterise(&self, width: u32, height: u32, keep_aspect: bool) -> Vec<u8> {
        let (width, height) = (width.max(1), height.max(1));
        let Some(mut pixmap) = tiny_skia::Pixmap::new(width, height) else {
            return vec![0; width as usize * height as usize * 4];
        };
        let (w, h) = self.size();
        let (sx, sy) = (width as f32 / w, height as f32 / h);
        let (sx, sy) = if keep_aspect {
            let s = sx.min(sy);
            (s, s)
        } else {
            (sx, sy)
        };
        let transform = tiny_skia::Transform::from_translate(
            (width as f32 - w * sx) / 2.0,
            (height as f32 - h * sy) / 2.0,
        )
        .pre_scale(sx, sy);
        resvg::render(&self.tree, transform, &mut pixmap.as_mut());
        let mut rgba = pixmap.take();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let a = u16::from(pixel[3]);
            if a != 0 && a != 255 {
                for c in &mut pixel[..3] {
                    *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        rgba
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"
        viewBox="0 0 20 10"><rect x="5" y="0" width="10" height="10" fill="#ff0000"/></svg>"##;

    fn at(rgba: &[u8], width: u32, x: u32, y: u32) -> &[u8] {
        let i = ((y * width + x) * 4) as usize;
        &rgba[i..i + 4]
    }

    #[test]
    fn it_rasterises_with_transparency_and_the_right_colour() {
        let svg = Svg::from_data(RECT.as_bytes()).unwrap();
        assert_eq!(svg.size(), (20.0, 10.0));
        let rgba = svg.rasterise(40, 20, true);
        assert_eq!(rgba.len(), 40 * 20 * 4);
        assert_eq!(at(&rgba, 40, 0, 0), [0, 0, 0, 0]);
        assert_eq!(at(&rgba, 40, 39, 19), [0, 0, 0, 0]);
        assert_eq!(at(&rgba, 40, 20, 10), [255, 0, 0, 255]);
    }

    #[test]
    fn it_keeps_its_shape_and_centres_in_a_different_box() {
        let svg = Svg::from_data(RECT.as_bytes()).unwrap();
        // 20x10 into 20x20: drawn 20x10, with 5 transparent rows above and below.
        let rgba = svg.rasterise(20, 20, true);
        assert_eq!(at(&rgba, 20, 10, 2), [0, 0, 0, 0]);
        assert_eq!(at(&rgba, 20, 10, 10), [255, 0, 0, 255]);
        assert_eq!(at(&rgba, 20, 10, 17), [0, 0, 0, 0]);
    }

    #[test]
    fn it_stretches_when_the_shape_is_not_kept() {
        let svg = Svg::from_data(RECT.as_bytes()).unwrap();
        // The rect covers x 5..15 of 20: in a 20x20 box it now spans all rows.
        let rgba = svg.rasterise(20, 20, false);
        assert_eq!(at(&rgba, 20, 10, 1), [255, 0, 0, 255]);
        assert_eq!(at(&rgba, 20, 10, 18), [255, 0, 0, 255]);
        assert_eq!(at(&rgba, 20, 2, 10), [0, 0, 0, 0]);
    }

    #[test]
    fn it_gives_straight_alpha() {
        let half = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">
            <rect width="4" height="4" fill="#ff0000" fill-opacity="0.5"/></svg>"##;
        let rgba = Svg::from_data(half.as_bytes())
            .unwrap()
            .rasterise(4, 4, true);
        let pixel = at(&rgba, 4, 1, 1);
        assert_eq!(pixel[0], 255);
        assert!((127..=129).contains(&pixel[3]));
    }

    #[test]
    fn an_invalid_file_is_an_error() {
        assert!(Svg::from_data(b"not an svg").is_err());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.svg");
        std::fs::write(&path, "<svg").unwrap();
        assert!(Svg::open(&path).is_err());
        assert!(Svg::open(&dir.path().join("missing.svg")).is_err());
    }

    #[test]
    fn it_opens_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.SVG");
        std::fs::write(&path, RECT).unwrap();
        assert!(is_svg(&path));
        assert!(Svg::open(&path).is_ok());
    }
}
