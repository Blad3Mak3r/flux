//! BC1 (DXT1) textures: 4x4 pixel blocks of 8 bytes. Decoded here, on the CPU, for the consumers
//! that need RGBA (the monitor, thumbnails) and for GPUs without BC textures.

/// Bytes of a BC1 texture of `width` x `height` pixels, both multiples of 4.
pub fn bc1_len(width: u32, height: u32) -> usize {
    (width / 4) as usize * (height / 4) as usize * 8
}

/// The 5/6/5 bit channel scaled to 8 bits with the rounding FFmpeg's DXT decoder uses.
fn expand(value: u16, max: u32, round: u32) -> u8 {
    let tmp = u32::from(value) * 255 + round;
    ((tmp / (max + 1) + tmp) / (max + 1)) as u8
}

pub(crate) fn rgb565(color: u16) -> [u8; 3] {
    [
        expand(color >> 11, 31, 16),
        expand((color & 0x07E0) >> 5, 63, 32),
        expand(color & 0x001F, 31, 16),
    ]
}

/// The four colours of a block. Index 3 of the three-colour form is black and opaque (DXV's DXT1
/// has no transparency).
fn palette(color0: u16, color1: u16) -> [[u8; 4]; 4] {
    let (a, b) = (rgb565(color0), rgb565(color1));
    let mix = |f: fn(u16, u16) -> u16| {
        let c = |i: usize| f(u16::from(a[i]), u16::from(b[i])) as u8;
        [c(0), c(1), c(2), 255]
    };
    let from = |c: [u8; 3]| [c[0], c[1], c[2], 255];
    if color0 > color1 {
        [
            from(a),
            from(b),
            mix(|x, y| (2 * x + y) / 3),
            mix(|x, y| (2 * y + x) / 3),
        ]
    } else {
        [from(a), from(b), mix(|x, y| (x + y) / 2), [0, 0, 0, 255]]
    }
}

/// Decodes a BC1 texture to packed RGBA. `width` and `height` are multiples of 4; blocks missing
/// from a short `blocks` decode as zeros.
pub fn bc1_to_rgba(blocks: &[u8], width: u32, height: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0; w * h * 4];
    let across = w / 4;
    for (n, block) in blocks
        .as_chunks::<8>()
        .0
        .iter()
        .take(across * (h / 4))
        .enumerate()
    {
        let colors = palette(
            u16::from_le_bytes([block[0], block[1]]),
            u16::from_le_bytes([block[2], block[3]]),
        );
        let mut code = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
        let (bx, by) = (n % across * 4, n / across * 4);
        for y in 0..4 {
            for x in 0..4 {
                let at = ((by + y) * w + bx + x) * 4;
                out[at..at + 4].copy_from_slice(&colors[(code & 3) as usize]);
                code >>= 2;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_colour_block_should_interpolate_thirds() {
        // color0 = pure red (0xF800) > color1 = pure blue (0x001F).
        let mut block = vec![0x00, 0xF8, 0x1F, 0x00];
        // Row 0 picks indexes 0, 1, 2, 3; the rest index 0.
        block.extend_from_slice(&[0b11_10_01_00, 0, 0, 0]);
        let rgba = bc1_to_rgba(&block, 4, 4);
        assert_eq!(&rgba[0..4], [255, 0, 0, 255]);
        assert_eq!(&rgba[4..8], [0, 0, 255, 255]);
        // (2 * 255 + 0) / 3 = 170 and (2 * 0 + 255) / 3 = 85.
        assert_eq!(&rgba[8..12], [170, 0, 85, 255]);
        assert_eq!(&rgba[12..16], [85, 0, 170, 255]);
        assert_eq!(&rgba[16..20], [255, 0, 0, 255]);
    }

    #[test]
    fn three_colour_block_should_average_and_end_in_opaque_black() {
        // color0 = black <= color1 = white (0xFFFF).
        let mut block = vec![0x00, 0x00, 0xFF, 0xFF];
        block.extend_from_slice(&[0b11_10_01_00, 0, 0, 0]);
        let rgba = bc1_to_rgba(&block, 4, 4);
        assert_eq!(&rgba[0..4], [0, 0, 0, 255]);
        assert_eq!(&rgba[4..8], [255, 255, 255, 255]);
        assert_eq!(&rgba[8..12], [127, 127, 127, 255]);
        assert_eq!(&rgba[12..16], [0, 0, 0, 255]);
    }

    #[test]
    fn blocks_should_land_at_their_place() {
        let red = [0x00, 0xF8, 0x00, 0xF8, 0, 0, 0, 0];
        let blue = [0x1F, 0x00, 0x1F, 0x00, 0, 0, 0, 0];
        let blocks = [red, blue].concat();
        let rgba = bc1_to_rgba(&blocks, 8, 4);
        assert_eq!(&rgba[..4], [255, 0, 0, 255]);
        assert_eq!(&rgba[16..20], [0, 0, 255, 255]);
        assert_eq!(&rgba[(3 * 8 + 7) * 4..][..4], [0, 0, 255, 255]);
    }
}
