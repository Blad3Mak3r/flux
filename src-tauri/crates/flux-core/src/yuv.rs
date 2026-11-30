//! Semi-planar 4:2:0 pictures (NV12 and P010, what a GPU decoder hands over): a plane of luma, then
//! one of interleaved chroma, a quarter of the size in samples. The pictures are kept as they are
//! for the GPU to convert; [`yuv420_to_rgba`] is the same conversion on the CPU, and the one the
//! shader is checked against. Chroma is interpolated bilinearly, sited as MPEG-2 has it: on the even luma columns, between
//! two luma rows.

/// The colour matrix of a picture: how luma and chroma make red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YuvMatrix {
    /// BT.601 (SMPTE 170M, BT.470 BG), standard definition.
    Bt601,
    /// BT.709, high definition.
    Bt709,
    /// BT.2020 non-constant luminance.
    Bt2020,
}

impl YuvMatrix {
    /// `[red from Cr, green from Cb, green from Cr, blue from Cb]`, the factors of
    /// `R = Y + a Cr`, `G = Y - b Cb - c Cr`, `B = Y + d Cb` with Cb and Cr from -0.5 to 0.5.
    pub fn factors(self) -> [f32; 4] {
        let (kr, kb) = match self {
            Self::Bt601 => (0.299_f32, 0.114_f32),
            Self::Bt709 => (0.2126, 0.0722),
            Self::Bt2020 => (0.2627, 0.0593),
        };
        let kg = 1.0 - kr - kb;
        let (red, blue) = (2.0 * (1.0 - kr), 2.0 * (1.0 - kb));
        [red, blue * kb / kg, red * kr / kg, blue]
    }
}

/// Whether luma and chroma use all their values (full, JPEG) or leave room at both ends (limited,
/// MPEG: 16 to 235 and 16 to 240 in 8 bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YuvRange {
    Limited,
    Full,
}

/// How a semi-planar 4:2:0 picture is laid out and read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yuv420 {
    /// 16-bit samples (P010: 10 bits in the high end), else 8-bit (NV12).
    pub wide: bool,
    pub matrix: YuvMatrix,
    pub range: YuvRange,
}

impl Yuv420 {
    /// What the conversion needs, in the units of a sample (0 to 255, or 0 to 65535): the scale of
    /// a normalised sample, the luma offset and span, the chroma centre and span.
    pub fn levels(self) -> [f32; 5] {
        match (self.wide, self.range) {
            (false, YuvRange::Limited) => [255.0, 16.0, 219.0, 128.0, 224.0],
            (false, YuvRange::Full) => [255.0, 0.0, 255.0, 128.0, 255.0],
            (true, YuvRange::Limited) => [65535.0, 4096.0, 56064.0, 32768.0, 57344.0],
            (true, YuvRange::Full) => [65535.0, 0.0, 65472.0, 32768.0, 65472.0],
        }
    }

    /// Bytes of a sample.
    fn sample(self) -> usize {
        if self.wide { 2 } else { 1 }
    }
}

/// Samples in the chroma plane's rows and its rows, for a picture of `width` x `height`.
pub fn chroma_size(width: u32, height: u32) -> (u32, u32) {
    (width.div_ceil(2), height.div_ceil(2))
}

/// Bytes of a picture: its luma plane then its chroma plane, rows with no padding.
pub fn yuv420_len(width: u32, height: u32, format: Yuv420) -> usize {
    let (cw, ch) = chroma_size(width, height);
    (width as usize * height as usize + cw as usize * ch as usize * 2) * format.sample()
}

/// `data` (see [`yuv420_len`]) as packed RGBA, every pixel opaque, with the values the GPU's
/// conversion gives (sRGB encoded as the picture is, not light).
pub fn yuv420_to_rgba(data: &[u8], width: u32, height: u32, format: Yuv420) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![255u8; w * h * 4];
    if data.len() != yuv420_len(width, height, format) {
        return out;
    }
    let [_, y_offset, y_span, c_centre, c_span] = format.levels();
    let [rv, gu, gv, bu] = format.matrix.factors();
    let sample = |at: usize| -> f32 {
        if format.wide {
            f32::from(u16::from_le_bytes([data[at * 2], data[at * 2 + 1]]))
        } else {
            f32::from(data[at])
        }
    };
    let (cw, ch) = chroma_size(width, height);
    let (cw, ch) = (cw as usize, ch as usize);
    let chroma = w * h;
    let pair = |i: usize, j: usize| {
        let at = chroma + (j * cw + i) * 2;
        (sample(at), sample(at + 1))
    };
    for y in 0..h {
        // Chroma row `j` sits between luma rows 2j and 2j + 1.
        let fy = (y as f32 - 0.5) * 0.5;
        let (j0, ty) = (fy.floor(), fy - fy.floor());
        let rows = [
            (j0.max(0.0) as usize).min(ch - 1),
            ((j0 + 1.0).max(0.0) as usize).min(ch - 1),
        ];
        for x in 0..w {
            let fx = x as f32 * 0.5;
            let (i0, tx) = (fx.floor() as usize, fx.fract());
            let cols = [i0.min(cw - 1), (i0 + 1).min(cw - 1)];
            let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
            let top = (pair(cols[0], rows[0]), pair(cols[1], rows[0]));
            let bottom = (pair(cols[0], rows[1]), pair(cols[1], rows[1]));
            let row = |(l, r): ((f32, f32), (f32, f32))| (mix(l.0, r.0, tx), mix(l.1, r.1, tx));
            let (t, b) = (row(top), row(bottom));
            let cb = (mix(t.0, b.0, ty) - c_centre) / c_span;
            let cr = (mix(t.1, b.1, ty) - c_centre) / c_span;
            let luma = (sample(y * w + x) - y_offset) / y_span;
            let rgb = [luma + rv * cr, luma - gu * cb - gv * cr, luma + bu * cb];
            let p = (y * w + x) * 4;
            for (o, v) in out[p..p + 3].iter_mut().zip(rgb) {
                *o = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITED_709: Yuv420 = Yuv420 {
        wide: false,
        matrix: YuvMatrix::Bt709,
        range: YuvRange::Limited,
    };

    fn flat(y: u8, u: u8, v: u8, format: Yuv420) -> Vec<u8> {
        let mut data = vec![y; 4];
        data.extend([u, v]);
        assert_eq!(data.len(), yuv420_len(2, 2, format));
        data
    }

    #[test]
    fn limited_range_ends_should_be_black_and_white() {
        let white = yuv420_to_rgba(&flat(235, 128, 128, LIMITED_709), 2, 2, LIMITED_709);
        assert_eq!(&white[..4], [255, 255, 255, 255]);
        let black = yuv420_to_rgba(&flat(16, 128, 128, LIMITED_709), 2, 2, LIMITED_709);
        assert_eq!(&black[..4], [0, 0, 0, 255]);
    }

    #[test]
    fn full_range_should_use_every_value() {
        let full = Yuv420 {
            range: YuvRange::Full,
            ..LIMITED_709
        };
        let grey = yuv420_to_rgba(&flat(255, 128, 128, full), 2, 2, full);
        assert_eq!(&grey[..3], [255, 255, 255]);
        let low = yuv420_to_rgba(&flat(16, 128, 128, full), 2, 2, full);
        assert_eq!(&low[..3], [16, 16, 16]);
    }

    /// Red in BT.709 limited range is Y 63, Cb 102, Cr 240.
    #[test]
    fn a_saturated_colour_should_match_the_reference() {
        let red = yuv420_to_rgba(&flat(63, 102, 240, LIMITED_709), 2, 2, LIMITED_709);
        let want = [255i16, 0, 0];
        for (got, want) in red.iter().zip(want) {
            assert!((i16::from(*got) - want).abs() <= 2, "{red:?}");
        }
    }

    #[test]
    fn ten_bit_limited_range_should_match_eight_bit() {
        let wide = Yuv420 {
            wide: true,
            ..LIMITED_709
        };
        let samples = |y: u16, u: u16, v: u16| -> Vec<u8> {
            [y, y, y, y, u, v]
                .iter()
                .flat_map(|s| (s << 6).to_le_bytes())
                .collect()
        };
        let white = yuv420_to_rgba(&samples(940, 512, 512), 2, 2, wide);
        assert_eq!(&white[..4], [255, 255, 255, 255]);
        let black = yuv420_to_rgba(&samples(64, 512, 512), 2, 2, wide);
        assert_eq!(&black[..3], [0, 0, 0]);
        let red = yuv420_to_rgba(&samples(251, 408, 960), 2, 2, wide);
        assert!(red[0] >= 253 && red[1] <= 2 && red[2] <= 2, "{red:?}");
    }

    #[test]
    fn odd_sizes_should_round_chroma_up() {
        assert_eq!(chroma_size(5, 3), (3, 2));
        assert_eq!(yuv420_len(5, 3, LIMITED_709), 15 + 12);
        let mut data = vec![235u8; 15];
        data.extend([128u8; 12]);
        let rgba = yuv420_to_rgba(&data, 5, 3, LIMITED_709);
        assert_eq!(rgba.len(), 5 * 3 * 4);
        assert!(rgba.iter().all(|v| *v == 255));
    }
}
