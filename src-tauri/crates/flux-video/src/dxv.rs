//! Resolume DXV, the common variants: DXT1 ("Normal Quality") and DXT5 ("High Quality"). A DXV
//! packet is a DXT1 (BC1) or DXT5 (BC3) texture under a light compression (LZF or an opcode scheme,
//! or none). Undoing only that compression leaves the blocks the GPU takes as they are, an eighth
//! (BC1) or a quarter (BC3) of the size of RGBA and with no colour conversion on the CPU. The format
//! follows FFmpeg's `dxv` decoder (libavcodec 6.1); YCG6, YG10 and sizes that are not multiples of 4
//! are left to it (see [`blocks`]).

use crate::decode::VideoError;

/// The tags of the new header, a FourCC read as a little endian number.
const TAG_DXT1: u32 = u32::from_be_bytes(*b"DXT1");
const TAG_DXT5: u32 = u32::from_be_bytes(*b"DXT5");
const TAG_OTHERS: [u32; 2] = [u32::from_be_bytes(*b"YCG6"), u32::from_be_bytes(*b"YG10")];

/// The block format a packet holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    /// DXT1: opaque, 8 bytes a block.
    Bc1,
    /// DXT5: with alpha, 16 bytes a block.
    Bc3,
}

impl Texture {
    /// Bytes of a texture of this kind, `width` and `height` being multiples of 4.
    fn len(self, width: u32, height: u32) -> usize {
        match self {
            Self::Bc1 => flux_core::bc1_len(width, height),
            Self::Bc3 => flux_core::bc3_len(width, height),
        }
    }
}

fn invalid(what: &'static str) -> VideoError {
    VideoError::Dxv(what)
}

/// A cursor over the packet that reports a short packet instead of reading zeros.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn left(&self) -> usize {
        self.0.len()
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], VideoError> {
        let (head, tail) = self
            .0
            .split_at_checked(n)
            .ok_or_else(|| invalid("the packet is cut short"))?;
        self.0 = tail;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, VideoError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, VideoError> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().unwrap_or([0; 2]),
        ))
    }

    fn u32(&mut self) -> Result<u32, VideoError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().unwrap_or([0; 4]),
        ))
    }
}

/// The blocks of a DXV packet of a `width` x `height` video, row by row of blocks, and their kind.
///
/// `None` when the packet is not for this path: not DXT1 or DXT5 (YCG6, YG10, an old header of
/// another kind) or a size that is not a multiple of 4. Those go through FFmpeg.
pub fn blocks(
    packet: &[u8],
    width: u32,
    height: u32,
) -> Option<Result<(Texture, Vec<u8>), VideoError>> {
    if width == 0 || height == 0 || !width.is_multiple_of(4) || !height.is_multiple_of(4) {
        return None;
    }
    let mut reader = Reader(packet);
    let tag = reader.u32().ok()?;
    if TAG_OTHERS.contains(&tag) {
        return None;
    }
    let new = matches!(tag, TAG_DXT1 | TAG_DXT5);
    let kind = (tag >> 24) as u8;
    let texture = match tag {
        TAG_DXT1 => Texture::Bc1,
        TAG_DXT5 => Texture::Bc3,
        // The old header has no more than a size (24 bits) and a type (8 bits).
        _ if kind & 0x40 != 0 => Texture::Bc3,
        _ if kind & 0x20 != 0 || (kind & 0x0F).wrapping_sub(1) == 1 => Texture::Bc1,
        _ => return None,
    };
    let tex_size = texture.len(width, height);
    let data = if new {
        new_header(reader, texture, tex_size)
    } else {
        old_header(reader, tag & 0x00FF_FFFF, kind & 0x80 != 0, tex_size)
    };
    Some(data.map(|data| (texture, data)))
}

fn new_header(
    mut reader: Reader,
    texture: Texture,
    tex_size: usize,
) -> Result<Vec<u8>, VideoError> {
    reader.take(1)?; // version major
    reader.take(1)?; // version minor
    let raw = reader.u8()? != 0;
    reader.take(1)?; // unknown
    let size = reader.u32()? as usize;
    if size != reader.left() {
        return Err(invalid("the size in the header is not the packet's"));
    }
    if raw {
        copy_raw(reader, tex_size)
    } else if texture == Texture::Bc1 {
        opcodes(reader, tex_size)
    } else {
        opcodes5(reader, tex_size)
    }
}

fn old_header(
    reader: Reader,
    size: u32,
    raw: bool,
    tex_size: usize,
) -> Result<Vec<u8>, VideoError> {
    if size as usize != reader.left() {
        return Err(invalid("the size in the header is not the packet's"));
    }
    if raw {
        copy_raw(reader, tex_size)
    } else {
        lzf(reader.0, tex_size)
    }
}

fn copy_raw(reader: Reader, tex_size: usize) -> Result<Vec<u8>, VideoError> {
    reader
        .0
        .get(..tex_size)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| invalid("the texture is cut short"))
}

/// LZF: a byte under 32 starts a run of that many plus one literal bytes; any other is a copy of
/// `2 + (byte >> 5)` bytes (9 plus one more byte when that is 7 + 2) from `1 + ((byte & 31) << 8) +
/// next byte` bytes back. The result is cut or zero padded to `tex_size`.
fn lzf(input: &[u8], tex_size: usize) -> Result<Vec<u8>, VideoError> {
    let mut reader = Reader(input);
    let mut out = Vec::with_capacity(tex_size);
    // FFmpeg stops with two bytes left, which no instruction fits in.
    while reader.left() > 2 {
        let control = usize::from(reader.u8()?);
        if control < 32 {
            out.extend_from_slice(reader.take(control + 1)?);
        } else {
            let mut length = 2 + (control >> 5);
            if length == 7 + 2 {
                length += usize::from(reader.u8()?);
            }
            let back = ((control & 0x1F) << 8) + 1 + usize::from(reader.u8()?);
            if back > out.len() {
                return Err(invalid("a copy reaches before the start"));
            }
            if back >= length {
                let from = out.len() - back;
                out.extend_from_within(from..from + length);
            } else {
                // The source overlaps what is written: byte by byte.
                for _ in 0..length {
                    out.push(out[out.len() - back]);
                }
            }
        }
    }
    out.resize(tex_size, 0);
    Ok(out)
}

/// The opcode scheme of the new header. The texture is read as 32-bit words and the stream, after
/// the first words, is a series of 2-bit operations, 16 to a little endian word: 0 takes a new
/// word from the stream, 1 copies the word `unit` back, 2 the word `(byte + 2) * unit` back and 3
/// the word `(u16 + 0x102) * unit` back. In DXT1 (`unit` 2) each operation covers two words: one
/// operation for both copies, or one for each word. DXT5 (`unit` 4) is [`opcodes5`].
/// Where the operation word is up to, and how far the last copy reaches back, in words.
#[derive(Default)]
struct Operations {
    state: u32,
    value: u32,
    back: usize,
}

impl Operations {
    /// Reads the next 2-bit operation.
    fn op(&mut self, reader: &mut Reader) -> Result<u32, VideoError> {
        if self.state == 0 {
            self.value = reader.u32()?;
            self.state = 16;
        }
        let op = self.value & 3;
        self.value >>= 2;
        self.state -= 1;
        Ok(op)
    }

    /// Reads the next operation; a copy sets `back`, `unit` words per step.
    fn next(&mut self, reader: &mut Reader, pos: usize, unit: usize) -> Result<u32, VideoError> {
        let op = self.op(reader)?;
        self.back = match op {
            1 => unit,
            2 => (usize::from(reader.u8()?) + 2) * unit,
            3 => (usize::from(reader.u16()?) + 0x102) * unit,
            _ => self.back,
        };
        if self.back > pos {
            return Err(invalid("a copy reaches before the start"));
        }
        Ok(op)
    }
}

fn word(tex: &[u8], at: usize) -> [u8; 4] {
    tex[at * 4..at * 4 + 4].try_into().unwrap_or([0; 4])
}

fn opcodes(mut reader: Reader, tex_size: usize) -> Result<Vec<u8>, VideoError> {
    let words = tex_size / 4;
    let mut tex = vec![0u8; tex_size];
    tex[..8].copy_from_slice(reader.take(8)?);
    let (mut pos, mut ops) = (2usize, Operations::default());
    while pos + 2 <= words {
        if ops.next(&mut reader, pos, 2)? != 0 {
            for _ in 0..2 {
                let copied = word(&tex, pos - ops.back);
                tex[pos * 4..pos * 4 + 4].copy_from_slice(&copied);
                pos += 1;
            }
        } else {
            for _ in 0..2 {
                let copied = if ops.next(&mut reader, pos, 2)? != 0 {
                    word(&tex, pos - ops.back)
                } else {
                    reader.take(4)?.try_into().unwrap_or([0; 4])
                };
                tex[pos * 4..pos * 4 + 4].copy_from_slice(&copied);
                pos += 1;
            }
        }
    }
    Ok(tex)
}

/// The DXT5 opcode scheme (FFmpeg's `dxv_decompress_dxt5`, "DXTR5"). After the first four words,
/// each round is a first step on two words and then, as in DXT1 with `unit` 4, a second one.
/// The first step is a run of copies from 4 words back when one is going on, or an operation:
/// 0 a long copy of `(byte + 1)` groups of four words from 4 back (a byte of 255 adds 16-bit
/// counts for as long as they are 0xFFFF), 1 a run (a byte, extended the same way) of further
/// rounds that copy from 4 back, 2 two words from `8 + u16` back, 3 two new words.
fn opcodes5(mut reader: Reader, tex_size: usize) -> Result<Vec<u8>, VideoError> {
    let words = tex_size / 4;
    let mut tex = vec![0u8; tex_size];
    tex[..16].copy_from_slice(reader.take(16)?);
    let (mut pos, mut ops, mut run) = (4usize, Operations::default(), 0u64);
    // Copies `n` words from `back` words before `pos`, one at a time (the source may overlap).
    let copy = |tex: &mut [u8], pos: &mut usize, back: usize, n: usize| {
        for _ in 0..n {
            let copied = word(tex, *pos - back);
            tex[*pos * 4..*pos * 4 + 4].copy_from_slice(&copied);
            *pos += 1;
        }
    };
    // A count of a byte that, at 255, goes on with 16-bit parts for as long as they are 0xFFFF.
    let count = |reader: &mut Reader| -> Result<u64, VideoError> {
        let first = reader.u8()?;
        let mut total = u64::from(first);
        if first == 255 {
            loop {
                let part = reader.u16()?;
                total += u64::from(part);
                if part != 0xFFFF {
                    break;
                }
            }
        }
        Ok(total)
    };
    while pos + 2 <= words {
        if run > 0 {
            run -= 1;
            copy(&mut tex, &mut pos, 4, 2);
        } else {
            if reader.left() < 1 {
                return Err(invalid("the packet is cut short"));
            }
            match ops.op(&mut reader)? {
                0 => {
                    // One more than the count.
                    let mut groups = count(&mut reader)? + 1;
                    while groups > 0 && pos + 4 <= words {
                        copy(&mut tex, &mut pos, 4, 4);
                        groups -= 1;
                    }
                    continue;
                }
                1 => {
                    run = count(&mut reader)?;
                    copy(&mut tex, &mut pos, 4, 2);
                }
                2 => {
                    let back = 8 + usize::from(reader.u16()?);
                    if back > pos {
                        return Err(invalid("a copy reaches before the start"));
                    }
                    copy(&mut tex, &mut pos, back, 2);
                }
                _ => {
                    for _ in 0..2 {
                        let new = reader.take(4)?.try_into().unwrap_or([0; 4]);
                        tex[pos * 4..pos * 4 + 4].copy_from_slice(&new);
                        pos += 1;
                    }
                }
            }
        }
        let op = ops.next(&mut reader, pos, 4)?;
        if pos + 2 > words {
            return Err(invalid("the texture is cut short"));
        }
        if op != 0 {
            copy(&mut tex, &mut pos, ops.back, 2);
        } else {
            for _ in 0..2 {
                if ops.next(&mut reader, pos, 4)? != 0 {
                    copy(&mut tex, &mut pos, ops.back, 1);
                } else {
                    let new = reader.take(4)?.try_into().unwrap_or([0; 4]);
                    tex[pos * 4..pos * 4 + 4].copy_from_slice(&new);
                    pos += 1;
                }
            }
        }
    }
    Ok(tex)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The packet's blocks, which must be BC1.
    fn dxt1_blocks(packet: &[u8], width: u32, height: u32) -> Option<Result<Vec<u8>, VideoError>> {
        blocks(packet, width, height).map(|got| {
            got.map(|(texture, data)| {
                assert_eq!(texture, Texture::Bc1);
                data
            })
        })
    }

    /// A 8x4 texture: two blocks.
    fn texture() -> Vec<u8> {
        (1..=16).collect()
    }

    fn new_packet(tag: &[u8; 4], raw: bool, body: &[u8]) -> Vec<u8> {
        let mut packet = tag.to_vec();
        packet.extend_from_slice(&[3, 0, u8::from(raw), 0]);
        packet.extend_from_slice(&(body.len() as u32).to_le_bytes());
        packet.extend_from_slice(body);
        packet
    }

    fn old_packet(kind: u8, body: &[u8]) -> Vec<u8> {
        let tag = u32::from(kind) << 24 | body.len() as u32;
        [&tag.to_le_bytes()[..], body].concat()
    }

    #[test]
    fn a_raw_new_header_should_give_the_texture() {
        let packet = new_packet(b"1TXD", true, &texture());
        let got = dxt1_blocks(&packet, 8, 4).unwrap().unwrap();
        assert_eq!(got, texture());
    }

    #[test]
    fn a_raw_old_header_should_give_the_texture() {
        // Version 2 (low nibble 3), RAW (0x80), DXT1 (0x20).
        let packet = old_packet(0x80 | 0x20 | 3, &texture());
        assert_eq!(dxt1_blocks(&packet, 8, 4).unwrap().unwrap(), texture());
        // Version 2 with neither flag is DXT1 too.
        let packet = old_packet(0x80 | 2, &texture());
        assert_eq!(dxt1_blocks(&packet, 8, 4).unwrap().unwrap(), texture());
    }

    #[test]
    fn other_formats_and_sizes_should_be_left_to_ffmpeg() {
        assert!(dxt1_blocks(&new_packet(b"6GCY", false, &[]), 8, 4).is_none());
        assert!(dxt1_blocks(&new_packet(b"01GY", false, &[]), 8, 4).is_none());
        // Version 1 of the old header with neither flag.
        assert!(dxt1_blocks(&old_packet(1, &texture()), 8, 4).is_none());
        let packet = new_packet(b"1TXD", true, &texture());
        assert!(dxt1_blocks(&packet, 7, 4).is_none());
    }

    #[test]
    fn a_wrong_size_should_be_an_error() {
        let mut packet = new_packet(b"1TXD", true, &texture());
        packet.pop();
        assert!(dxt1_blocks(&packet, 8, 4).unwrap().is_err());
        let packet = new_packet(b"1TXD", true, &texture()[..8]);
        assert!(dxt1_blocks(&packet, 8, 4).unwrap().is_err());
    }

    /// A 8x4 BC3 texture: two blocks.
    fn texture5() -> Vec<u8> {
        (1..=32).collect()
    }

    #[test]
    fn a_dxt5_packet_should_give_bc3_blocks() {
        let packet = new_packet(b"5TXD", true, &texture5());
        let (kind, data) = blocks(&packet, 8, 4).unwrap().unwrap();
        assert_eq!((kind, data), (Texture::Bc3, texture5()));
        // The old header: DXT5 (0x40), RAW (0x80), version 2.
        let packet = old_packet(0x80 | 0x40 | 3, &texture5());
        let (kind, data) = blocks(&packet, 8, 4).unwrap().unwrap();
        assert_eq!((kind, data), (Texture::Bc3, texture5()));
        // Not a BC3 texture's size.
        let packet = new_packet(b"5TXD", true, &texture());
        assert!(blocks(&packet, 8, 4).unwrap().is_err());
    }

    #[test]
    fn the_dxt5_opcode_scheme_should_copy_runs_and_read_words() {
        let word = |n: u32| n.to_le_bytes().to_vec();
        let ops = [
            (3, [word(0xA), word(0xB)].concat()), // pos 4: two new words
            (1, vec![]),                          // then two from 4 back
            (2, vec![0, 0]),                      // pos 8: two from 8 back
            (0, vec![]),                          // then a word each
            (0, word(0xC)),
            (1, vec![]),  // from 4 back
            (1, vec![1]), // pos 12: two from 4 back, and a run of 1
            (1, vec![]),  // then two from 4 back
            (1, vec![]),  // pos 16: the run, then two from 4 back
            (0, vec![0]), // pos 20: a long copy of one group of 4
        ];
        let first: Vec<u8> = (1..=4).flat_map(|n| word(n * 0x11)).collect();
        let body = stream16(&first, &ops);
        let packet = new_packet(b"5TXD", false, &body);
        let (kind, got) = blocks(&packet, 24, 4).unwrap().unwrap();
        assert_eq!(kind, Texture::Bc3);
        let mut w: Vec<u32> = (1..=4).map(|n| n * 0x11).collect();
        w.extend([0xA, 0xB]);
        let from = |w: &mut Vec<u32>, back: usize, n: usize| {
            for _ in 0..n {
                w.push(w[w.len() - back]);
            }
        };
        from(&mut w, 4, 2); // 6, 7
        from(&mut w, 8, 2); // 8, 9
        w.push(0xC);
        from(&mut w, 4, 1); // 11
        from(&mut w, 4, 2); // 12, 13
        from(&mut w, 4, 2); // 14, 15
        from(&mut w, 4, 2); // 16, 17 (the run)
        from(&mut w, 4, 2); // 18, 19
        from(&mut w, 4, 4); // 20..24
        assert_eq!(
            got,
            w.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>()
        );
    }

    /// Like [`stream`], with a first part of any length.
    fn stream16(first: &[u8], ops: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut body = stream([0; 8], ops);
        body.splice(..8, first.iter().copied());
        body
    }

    #[test]
    fn lzf_should_expand_literals_and_back_references() {
        // Literals 1..=4, then a copy of 4 bytes from 4 back, then a copy of 8 from 1 back
        // (overlapping: it repeats the last byte), then a long copy: 9 + 1 = 10 bytes from 4 back.
        let stream = [
            3,
            1,
            2,
            3,
            4, // literals
            2 << 5,
            3, // length 4, back 4
            6 << 5,
            0, // length 8, back 1
            7 << 5,
            1,
            3, // length 9 + 1, back 4
            99,
            99, // trailing bytes (the last two are never an instruction)
        ];
        let got = lzf(&stream, 40).unwrap();
        let mut want = vec![1, 2, 3, 4, 1, 2, 3, 4];
        want.extend([4; 8]);
        for _ in 0..10 {
            want.push(want[want.len() - 4]);
        }
        want.resize(40, 0);
        assert_eq!(got, want);
        // The old header carries it.
        let packet = old_packet(3, &stream);
        assert!(
            dxt1_blocks(&packet, 4, 4).is_none(),
            "version 2 without a DXT1 flag"
        );
        let packet = old_packet(0x20 | 3, &stream);
        let blocks = dxt1_blocks(&packet, 8, 4).unwrap().unwrap();
        assert_eq!(blocks, &want[..16]);
    }

    #[test]
    fn lzf_should_refuse_a_copy_before_the_start() {
        assert!(lzf(&[0, 7, 1 << 5, 5, 0, 0], 16).is_err());
    }

    /// The stream of `ops` (an operation and the bytes it reads), 16 operations to a word that
    /// comes just before the first of them.
    fn stream(first: [u8; 8], ops: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut body = first.to_vec();
        let mut at = 0;
        for (i, (op, payload)) in ops.iter().enumerate() {
            if i % 16 == 0 {
                at = body.len();
                body.extend_from_slice(&[0; 4]);
            }
            let word = u32::from_le_bytes(body[at..at + 4].try_into().unwrap());
            body[at..at + 4].copy_from_slice(&(word | op << (2 * (i % 16))).to_le_bytes());
            body.extend_from_slice(payload);
        }
        body
    }

    #[test]
    fn the_opcode_scheme_should_copy_and_read_words() {
        let word = |n: u8| vec![n; 4];
        let ops = [
            (1, vec![]), // pos 2: words 2 and 3 are 0 and 1
            (0, vec![]), // pos 4: a word each
            (0, word(0xA)),
            (0, word(0xB)),
            (0, vec![]), // pos 6: a new word, then one from 2 back
            (0, word(0xC)),
            (1, vec![]),
            (2, vec![0]), // pos 8: two from (0 + 2) * 2 = 4 back
            (1, vec![]),  // pos 10
            (0, vec![]),  // pos 12
            (0, word(0xD)),
            (0, word(0xE)),
            (0, vec![]), // pos 14
            (0, word(0xF)),
            (1, vec![]),
        ];
        let body = stream([0x11, 0x11, 0x11, 0x11, 0x22, 0x22, 0x22, 0x22], &ops);
        let packet = new_packet(b"1TXD", false, &body);
        let got = dxt1_blocks(&packet, 16, 8).unwrap().unwrap();
        let mut w = vec![word(0x11), word(0x22)];
        w.extend([w[0].clone(), w[1].clone(), word(0xA), word(0xB), word(0xC)]);
        w.push(w[5].clone());
        w.extend([w[4].clone(), w[5].clone()]);
        w.extend([w[8].clone(), w[9].clone()]);
        w.extend([word(0xD), word(0xE), word(0xF)]);
        w.push(w[13].clone());
        assert_eq!(got, w.concat());
    }

    #[test]
    fn the_opcode_scheme_should_copy_from_far_back() {
        // 260 blocks in a row: 520 words. 257 pairs of new words, then operation 3 with 0 copies
        // the pair 0x102 * 2 = 516 words back, and operation 1 repeats it.
        let mut ops = Vec::new();
        let mut words: Vec<u8> = vec![7; 4];
        words.extend([8; 4]);
        for pair in 0..257u32 {
            ops.push((0, vec![]));
            for k in 0..2 {
                let new = (pair * 2 + k) as u8 ^ 0x55;
                ops.push((0, vec![new; 4]));
                words.extend([new; 4]);
            }
        }
        ops.push((3, vec![0, 0]));
        words.extend_from_within(..8);
        ops.push((1, vec![]));
        words.extend_from_within(516 * 4..518 * 4);
        let body = stream([7, 7, 7, 7, 8, 8, 8, 8], &ops);
        let packet = new_packet(b"1TXD", false, &body);
        assert_eq!(dxt1_blocks(&packet, 1040, 4).unwrap().unwrap(), words);
        // The same copy in a texture that is too short to reach back is an error.
        let packet = new_packet(b"1TXD", false, &stream([0; 8], &[(3, vec![0, 0])]));
        assert!(dxt1_blocks(&packet, 16, 8).unwrap().is_err());
    }
}
