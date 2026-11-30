//! BC3 (DXT5) textures: 4x4 pixel blocks of 16 bytes, an alpha block of 8 and a colour block of 8.
//! Decoded here, on the CPU, for the consumers that need RGBA and for GPUs without BC textures,
//! as FFmpeg's `dxt5_block` does (straight alpha, and the colour block always in its four-colour
//! form).

use crate::bc1::rgb565;

/// Bytes of a BC3 texture of `width` x `height` pixels, both multiples of 4.
pub fn bc3_len(width: u32, height: u32) -> usize {
    (width / 4) as usize * (height / 4) as usize * 16
}

/// The 16 alpha values of a block, row by row: two end points and 3-bit indexes into them.
fn alphas(block: &[u8]) -> [u8; 16] {
    let (a0, a1) = (u32::from(block[0]), u32::from(block[1]));
    let mut out = [0; 16];
    for (half, bits) in block[2..8].as_chunks::<3>().0.iter().enumerate() {
        let packed = u32::from_le_bytes([bits[0], bits[1], bits[2], 0]);
        for i in 0..8 {
            let code = (packed >> (i * 3)) & 7;
            out[half * 8 + i as usize] = match code {
                0 => a0,
                1 => a1,
                _ if a0 > a1 => ((8 - code) * a0 + (code - 1) * a1) / 7,
                6 => 0,
                7 => 255,
                _ => ((6 - code) * a0 + (code - 1) * a1) / 5,
            } as u8;
        }
    }
    out
}

/// Decodes a BC3 texture to packed RGBA. `width` and `height` are multiples of 4; blocks missing
/// from a short `blocks` decode as zeros.
pub fn bc3_to_rgba(blocks: &[u8], width: u32, height: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0; w * h * 4];
    let across = w / 4;
    for (n, block) in blocks
        .as_chunks::<16>()
        .0
        .iter()
        .take(across * (h / 4))
        .enumerate()
    {
        let alpha = alphas(block);
        let a = rgb565(u16::from_le_bytes([block[8], block[9]]));
        let b = rgb565(u16::from_le_bytes([block[10], block[11]]));
        let mix = |x: u8, y: u8| ((2 * u16::from(x) + u16::from(y)) / 3) as u8;
        let colors = [
            a,
            b,
            [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])],
            [mix(b[0], a[0]), mix(b[1], a[1]), mix(b[2], a[2])],
        ];
        let mut code = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
        let (bx, by) = (n % across * 4, n / across * 4);
        for y in 0..4 {
            for x in 0..4 {
                let at = ((by + y) * w + bx + x) * 4;
                let [r, g, bl] = colors[(code & 3) as usize];
                out[at..at + 4].copy_from_slice(&[r, g, bl, alpha[y * 4 + x]]);
                code >>= 2;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block of pure red (0xF800) and blue (0x001F), the colour indexes 0, 1, 2, 3, 0... and
    /// the alpha block given.
    fn block(alpha: [u8; 8]) -> Vec<u8> {
        let mut block = alpha.to_vec();
        block.extend_from_slice(&[0x00, 0xF8, 0x1F, 0x00, 0b11_10_01_00, 0, 0, 0]);
        block
    }

    /// 3-bit alpha codes 0..=7, then 0..=7 again, packed as the format does.
    fn codes() -> [u8; 6] {
        let packed: u32 = (0..8).map(|i| i << (i * 3)).sum();
        let b = packed.to_le_bytes();
        [b[0], b[1], b[2], b[0], b[1], b[2]]
    }

    #[test]
    fn eight_alphas_should_interpolate_sevenths() {
        let mut alpha = [210, 7, 0, 0, 0, 0, 0, 0];
        alpha[2..].copy_from_slice(&codes());
        let rgba = bc3_to_rgba(&block(alpha), 4, 4);
        let got: Vec<u8> = (0..8).map(|i| rgba[i * 4 + 3]).collect();
        // (8 - c) * 210 + (c - 1) * 7, over 7.
        assert_eq!(got, [210, 7, 181, 152, 123, 94, 65, 36]);
        assert_eq!(&rgba[0..3], [255, 0, 0]);
        assert_eq!(&rgba[8..11], [170, 0, 85]);
    }

    #[test]
    fn six_alphas_should_interpolate_fifths_then_clear_and_opaque() {
        let mut alpha = [10, 200, 0, 0, 0, 0, 0, 0];
        alpha[2..].copy_from_slice(&codes());
        let rgba = bc3_to_rgba(&block(alpha), 4, 4);
        let got: Vec<u8> = (0..8).map(|i| rgba[i * 4 + 3]).collect();
        // (6 - c) * 10 + (c - 1) * 200, over 5; then 0 and 255.
        assert_eq!(got, [10, 200, 48, 86, 124, 162, 0, 255]);
    }

    #[test]
    fn blocks_should_land_at_their_place() {
        let mut first = block([255, 255, 0, 0, 0, 0, 0, 0]);
        first[8..].fill(0);
        let mut second = block([0, 0, 0, 0, 0, 0, 0, 0]);
        second[8..12].copy_from_slice(&[0x1F, 0x00, 0x1F, 0x00]);
        second[12..].fill(0);
        let rgba = bc3_to_rgba(&[first, second].concat(), 8, 4);
        assert_eq!(&rgba[..4], [0, 0, 0, 255]);
        assert_eq!(&rgba[16..20], [0, 0, 255, 0]);
    }
}
