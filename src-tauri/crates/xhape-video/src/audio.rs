//! The sound of a video, for the mixer to play like an audio clip: FFmpeg decodes the file's main
//! audio stream, which is handed over as a 16-bit WAV at the stream's own rate. The audio crate
//! converts it to the engine's rate, as it does any other file.

use std::path::Path;

use ffmpeg_next::codec::context::Context as CodecContext;
use ffmpeg_next::format::sample::{Sample, Type as Layout};
use ffmpeg_next::media::Type;
use ffmpeg_next::util::error::EAGAIN;
use ffmpeg_next::{decoder, frame};

use crate::decode::VideoError;

/// Decodes the main audio stream of the video at `path` into a WAV of one or two channels (a
/// third channel and beyond is left out). `None` when the video has no sound. It reads the whole
/// file, so call it off the UI thread.
pub fn audio_wav(path: &Path) -> Result<Option<Vec<u8>>, VideoError> {
    crate::init()?;
    let mut input = ffmpeg_next::format::input(path)?;
    let Some(stream) = input.streams().best(Type::Audio) else {
        return Ok(None);
    };
    let index = stream.index();
    let mut decoder = CodecContext::from_parameters(stream.parameters())?
        .decoder()
        .audio()?;
    let mut pcm = Pcm::default();
    for (stream, packet) in input.packets() {
        if stream.index() == index {
            decoder.send_packet(&packet)?;
            pcm.drain(&mut decoder)?;
        }
    }
    decoder.send_eof()?;
    pcm.drain(&mut decoder)?;
    Ok((pcm.rate > 0).then(|| pcm.wav()))
}

/// Decoded sound as interleaved 16-bit samples of one or two channels.
#[derive(Default)]
pub(crate) struct Pcm {
    pub(crate) rate: u32,
    pub(crate) channels: u16,
    pub(crate) samples: Vec<i16>,
}

impl Pcm {
    /// Sound known to be at `rate` with `channels` (1 or 2) before its first frame.
    pub(crate) fn new(rate: u32, channels: u16) -> Self {
        Self {
            rate,
            channels,
            samples: Vec::new(),
        }
    }

    pub(crate) fn drain(&mut self, decoder: &mut decoder::Audio) -> Result<(), VideoError> {
        let mut decoded = frame::Audio::empty();
        loop {
            match decoder.receive_frame(&mut decoded) {
                Ok(()) => self.push(&decoded),
                Err(ffmpeg_next::Error::Other { errno }) if errno == EAGAIN => return Ok(()),
                Err(ffmpeg_next::Error::Eof) => return Ok(()),
                Err(err) => return Err(err.into()),
            }
        }
    }

    fn push(&mut self, decoded: &frame::Audio) {
        let channels = usize::from(decoded.channels().max(1));
        if self.rate == 0 {
            self.rate = decoded.rate();
            self.channels = decoded.channels().clamp(1, 2);
        }
        let kept = usize::from(self.channels);
        let format = decoded.format();
        for i in 0..decoded.samples() {
            for ch in 0..kept.min(channels) {
                let sample = match format {
                    Sample::U8(layout) => {
                        let byte = read::<1>(decoded, layout, channels, ch, i)[0];
                        (i16::from(byte) - 128) << 8
                    }
                    Sample::I16(layout) => {
                        i16::from_ne_bytes(read::<2>(decoded, layout, channels, ch, i))
                    }
                    Sample::I32(layout) => {
                        (i32::from_ne_bytes(read::<4>(decoded, layout, channels, ch, i)) >> 16)
                            as i16
                    }
                    Sample::F32(layout) => to_i16(f64::from(f32::from_ne_bytes(read::<4>(
                        decoded, layout, channels, ch, i,
                    )))),
                    Sample::F64(layout) => to_i16(f64::from_ne_bytes(read::<8>(
                        decoded, layout, channels, ch, i,
                    ))),
                    // Formats no video codec gives: silence rather than noise.
                    _ => 0,
                };
                self.samples.push(sample);
            }
        }
    }

    fn wav(&self) -> Vec<u8> {
        let data = (self.samples.len() * 2) as u32;
        let align = self.channels * 2;
        let mut wav = Vec::with_capacity(44 + data as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&self.channels.to_le_bytes());
        wav.extend_from_slice(&self.rate.to_le_bytes());
        wav.extend_from_slice(&(self.rate * u32::from(align)).to_le_bytes());
        wav.extend_from_slice(&align.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data.to_le_bytes());
        for sample in &self.samples {
            wav.extend_from_slice(&sample.to_le_bytes());
        }
        wav
    }
}

/// The `N` bytes of sample `i` of channel `ch`, wherever the layout keeps them.
fn read<const N: usize>(
    decoded: &frame::Audio,
    layout: Layout,
    channels: usize,
    ch: usize,
    i: usize,
) -> [u8; N] {
    let (plane, at) = match layout {
        Layout::Packed => (0, (i * channels + ch) * N),
        Layout::Planar => (ch, i * N),
    };
    decoded.data(plane)[at..at + N].try_into().unwrap_or([0; N])
}

fn to_i16(x: f64) -> i16 {
    (x.clamp(-1.0, 1.0) * 32_767.0) as i16
}

/// How far before a seek's target the reader starts decoding, in engine frames, so the codec's
/// state is settled (AAC overlaps blocks, Opus asks for 80 ms) by the time the target is reached.
const PREROLL: i64 = 4_800;

/// A reader that is asked for something further than this past what it holds seeks instead of
/// decoding through the gap, in engine frames.
const NEAR: i64 = 48_000;

/// The rate the reader gives its sound at: the engine's.
const OUT_RATE: u32 = 48_000;

/// A media file's main audio stream read where the caller asks, as stereo 16-bit frames at the
/// engine's rate (mono is duplicated, more than two channels are mixed down by FFmpeg), without
/// decoding the whole file: it seeks and decodes only what is asked for. It is meant for a thread
/// that may wait, and reading blocks one after the other costs no seek.
pub struct AudioReader {
    input: ffmpeg_next::format::context::Input,
    index: usize,
    decoder: decoder::Audio,
    resampler: Option<ffmpeg_next::software::resampling::Context>,
    /// Engine frames per tick of the stream's time base.
    per_tick: f64,
    /// Where the stream's first tick is, in ticks.
    origin: i64,
    /// Engine frames (stereo, interleaved) decoded and not given yet, from `start` on; `start` is
    /// negative when the stream begins before its zero.
    pending: Vec<i16>,
    start: i64,
    /// The next decoded frame says where `start` is.
    unplaced: bool,
    /// The decoder has nothing more to give until the next seek.
    ended: bool,
    frames: u64,
}

impl AudioReader {
    /// Opens the main audio stream of the file at `path`; `None` when it has no sound.
    pub fn open(path: &Path) -> Result<Option<Self>, VideoError> {
        crate::init()?;
        let input = ffmpeg_next::format::input(path)?;
        let Some(stream) = input.streams().best(Type::Audio) else {
            return Ok(None);
        };
        let index = stream.index();
        let base = stream.time_base();
        let seconds_per_tick = f64::from(base.numerator()) / f64::from(base.denominator().max(1));
        let origin = match stream.start_time() {
            ffmpeg_next::ffi::AV_NOPTS_VALUE => 0,
            start => start,
        };
        let seconds = match stream.duration() {
            ffmpeg_next::ffi::AV_NOPTS_VALUE => {
                input.duration().max(0) as f64 / f64::from(ffmpeg_next::ffi::AV_TIME_BASE)
            }
            duration => duration as f64 * seconds_per_tick,
        };
        let decoder = CodecContext::from_parameters(stream.parameters())?
            .decoder()
            .audio()?;
        Ok(Some(Self {
            input,
            index,
            decoder,
            resampler: None,
            per_tick: seconds_per_tick * f64::from(OUT_RATE),
            origin,
            pending: Vec::new(),
            start: 0,
            unplaced: true,
            ended: false,
            frames: (seconds * f64::from(OUT_RATE)).round().max(0.0) as u64,
        }))
    }

    /// How long the sound lasts, in engine frames, as the stream says.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// `count` frames of stereo sound from engine frame `from` on, interleaved; frames past the end
    /// of the file are silence.
    pub fn read(&mut self, from: u64, count: usize) -> Result<Vec<i16>, VideoError> {
        let from = from as i64;
        let end = from + count as i64;
        let held_end = self.start + (self.pending.len() / 2) as i64;
        if from < self.start || from > held_end + NEAR || (self.unplaced && from > 0) {
            self.seek(from)?;
        }
        while !self.ended && self.start + (self.pending.len() / 2) as i64 <= end {
            self.step()?;
        }
        // Drop what lies before `from`, then take `count` frames; the rest stays for the next call.
        let skip = (((from - self.start).max(0) as usize) * 2).min(self.pending.len());
        self.pending.drain(..skip);
        self.start += (skip / 2) as i64;
        let mut out = vec![0i16; count * 2];
        // The file may begin after `from`, or end before the block does: those frames stay silent.
        let gap = ((self.start - from).max(0) as usize).min(count);
        let take = (count - gap).min(self.pending.len() / 2);
        out[gap * 2..(gap + take) * 2].copy_from_slice(&self.pending[..take * 2]);
        self.pending.drain(..take * 2);
        self.start += take as i64;
        Ok(out)
    }

    /// Restarts decoding a little before engine frame `target`.
    fn seek(&mut self, target: i64) -> Result<(), VideoError> {
        let before = (target - PREROLL).max(0);
        let tick_seconds = self.per_tick / f64::from(OUT_RATE);
        let seconds = before as f64 / f64::from(OUT_RATE) + self.origin as f64 * tick_seconds;
        let ts = (seconds * f64::from(ffmpeg_next::ffi::AV_TIME_BASE)) as i64;
        self.input.seek(ts, ..ts)?;
        self.decoder.flush();
        self.resampler = None;
        self.pending.clear();
        self.ended = false;
        // Until a decoded frame says where it is, the sound is taken to start at the seek.
        self.start = before;
        self.unplaced = true;
        Ok(())
    }

    /// Decodes until at least one more frame is pending, or the file ends.
    fn step(&mut self) -> Result<(), VideoError> {
        let before = self.pending.len();
        loop {
            self.take()?;
            if self.pending.len() > before {
                return Ok(());
            }
            let mut next = None;
            for (stream, packet) in self.input.packets() {
                if stream.index() == self.index {
                    next = Some(packet);
                    break;
                }
            }
            match next {
                Some(packet) => self.decoder.send_packet(&packet)?,
                None => {
                    self.decoder.send_eof()?;
                    self.take()?;
                    self.flush()?;
                    self.ended = true;
                    return Ok(());
                }
            }
        }
    }

    /// Takes every frame the decoder has ready.
    fn take(&mut self) -> Result<(), VideoError> {
        let mut decoded = frame::Audio::empty();
        loop {
            match self.decoder.receive_frame(&mut decoded) {
                Ok(()) => self.convert(&mut decoded)?,
                Err(ffmpeg_next::Error::Other { errno }) if errno == EAGAIN => return Ok(()),
                Err(ffmpeg_next::Error::Eof) => return Ok(()),
                Err(err) => return Err(err.into()),
            }
        }
    }

    fn convert(&mut self, decoded: &mut frame::Audio) -> Result<(), VideoError> {
        use ffmpeg_next::ChannelLayout;
        use ffmpeg_next::software::resampling::Context;
        let channels = decoded.channels().max(1);
        if decoded.channel_layout().is_empty() {
            decoded.set_channel_layout(ChannelLayout::default(i32::from(channels)));
        }
        if self.unplaced {
            self.unplaced = false;
            if let Some(pts) = decoded.pts() {
                self.start = ((pts - self.origin) as f64 * self.per_tick).round() as i64;
            }
        }
        if self.resampler.is_none() {
            let out = if channels == 1 {
                ChannelLayout::MONO
            } else {
                ChannelLayout::STEREO
            };
            self.resampler = Some(Context::get(
                decoded.format(),
                decoded.channel_layout(),
                decoded.rate(),
                Sample::I16(Layout::Packed),
                out,
                OUT_RATE,
            )?);
        }
        let Some(resampler) = self.resampler.as_mut() else {
            return Ok(());
        };
        let mono = resampler.output().channel_layout == ChannelLayout::MONO;
        let room = decoded.samples() * OUT_RATE as usize / decoded.rate().max(1) as usize + 4096;
        let mut out = frame::Audio::new(
            Sample::I16(Layout::Packed),
            room,
            resampler.output().channel_layout,
        );
        resampler.run(decoded, &mut out)?;
        push_converted(&mut self.pending, &out, mono);
        Ok(())
    }

    /// Takes what the resampler still holds at the end of the file.
    fn flush(&mut self) -> Result<(), VideoError> {
        let Some(resampler) = self.resampler.as_mut() else {
            return Ok(());
        };
        let mono = resampler.output().channel_layout == ffmpeg_next::ChannelLayout::MONO;
        let mut out = frame::Audio::new(
            Sample::I16(Layout::Packed),
            4096,
            resampler.output().channel_layout,
        );
        resampler.flush(&mut out)?;
        push_converted(&mut self.pending, &out, mono);
        Ok(())
    }
}

/// Appends the frames of `out` (packed 16-bit, mono or stereo) to `pending` as stereo.
fn push_converted(pending: &mut Vec<i16>, out: &frame::Audio, mono: bool) {
    let width = if mono { 1 } else { 2 };
    let bytes = &out.data(0)[..(out.samples() * width * 2).min(out.data(0).len())];
    for pair in bytes.chunks_exact(2 * width) {
        let left = i16::from_ne_bytes([pair[0], pair[1]]);
        let right = if mono {
            left
        } else {
            i16::from_ne_bytes([pair[2], pair[3]])
        };
        pending.push(left);
        pending.push(right);
    }
}
