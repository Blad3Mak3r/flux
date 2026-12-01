use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use ffmpeg_next::codec::context::Context as CodecContext;
use ffmpeg_next::format::{Pixel, context::Input};
use ffmpeg_next::media::Type;
use ffmpeg_next::software::scaling::{Context as Scaler, Flags};
use std::cmp::Ordering;

use ffmpeg_next::ffi::AVHWDeviceType;
use ffmpeg_next::util::error::EAGAIN;
use ffmpeg_next::{Rational, codec, decoder, frame};
use thiserror::Error;

use crate::mapping::Rate;

/// FFmpeg's own time base, in which a whole-file seek is given.
const AV_TIME_BASE: i64 = 1_000_000;

/// A target this many frames ahead or less is reached by decoding on; further away, by a seek.
/// It is about the gap between keyframes of a typical MP4, where seeking would not save work.
const DECODE_AHEAD: u64 = 48;

/// GPU frames the decoder keeps beyond what it needs itself: the frame before the one asked for
/// and one decoded past it are held while a frame is chosen, and a fixed pool (D3D11VA) would
/// otherwise run out.
const EXTRA_HW_FRAMES: i32 = 4;

/// The GPU decoders tried on this system, best first.
#[cfg(target_os = "windows")]
const DEVICES: &[AVHWDeviceType] = &[
    AVHWDeviceType::AV_HWDEVICE_TYPE_D3D11VA,
    AVHWDeviceType::AV_HWDEVICE_TYPE_DXVA2,
];
#[cfg(target_os = "macos")]
const DEVICES: &[AVHWDeviceType] = &[AVHWDeviceType::AV_HWDEVICE_TYPE_VIDEOTOOLBOX];
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const DEVICES: &[AVHWDeviceType] = &[
    AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI,
    AVHWDeviceType::AV_HWDEVICE_TYPE_CUDA,
];

/// Where a file's frames are decoded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Decoding {
    /// On the CPU: the file was opened without acceleration, the codec has no GPU decoder here,
    /// or the GPU failed and decoding went on without it.
    #[default]
    Software,
    /// On the GPU, through FFmpeg's device of this name (`d3d11va`, `videotoolbox`, `vaapi`...).
    Hardware(&'static str),
    /// On the GPU as a texture: the file is compressed as the GPU's own block format (`dxt1` or `dxt5`),
    /// so the CPU only undoes the file's light compression and the blocks are uploaded as they are.
    Texture(&'static str),
}

#[derive(Debug, Error)]
pub enum VideoError {
    #[error("FFmpeg: {0}")]
    Ffmpeg(#[from] ffmpeg_next::Error),
    #[error("the file has no video stream")]
    NoVideo,
    #[error("the file has no sound")]
    NoSound,
    #[error("the video stream has no frame rate")]
    NoRate,
    #[error("the decoding thread could not start: {0}")]
    Thread(#[from] std::io::Error),
    #[error("the thumbnails could not be encoded: {0}")]
    Encode(String),
    #[error("the SVG could not be read: {0}")]
    Svg(String),
    #[error("this FFmpeg cannot write HAP")]
    NoHap,
    #[error("the conversion was cancelled")]
    Cancelled,
    #[error("a DXV packet is invalid: {0}")]
    Dxv(&'static str),
    #[error("frame {index} is past the end of the video ({frames} frames)")]
    PastEnd { index: u64, frames: u64 },
}

/// What a video file holds, read when it is opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub rate: Rate,
    /// Frames in the stream: the container's count, or its duration at `rate` when it has none.
    pub frames: u64,
    /// FFmpeg's short name of the codec, e.g. `h264`, `hevc`, `hap`, `prores`.
    pub codec: String,
    /// The codec's profile when it is worth telling (H.264: `Baseline`, `High`...).
    pub profile: Option<String>,
    pub has_audio: bool,
    /// The picture carries transparency: an alpha channel (ProRes 4444, HAP Alpha, PNG, QuickTime
    /// Animation) or a WebM alpha track.
    pub alpha: bool,
}

/// What a picture is when the GPU takes it as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    /// DXT1: opaque, 8 bytes a block.
    Bc1,
    /// DXT5: with alpha, 16 bytes a block.
    Bc3,
    /// NV12 or P010, opaque: the luma plane then the interleaved chroma plane, rows without
    /// padding (see [`xhape_core::yuv420_len`]), and how the GPU turns them into colour.
    Yuv(xhape_core::Yuv420),
}

impl Texture {
    /// Bytes of a texture of this kind, `width` and `height` being multiples of 4 for BC1 and BC3.
    pub(crate) fn len(self, width: u32, height: u32) -> usize {
        match self {
            Self::Bc1 => xhape_core::bc1_len(width, height),
            Self::Bc3 => xhape_core::bc3_len(width, height),
            Self::Yuv(format) => xhape_core::yuv420_len(width, height, format),
        }
    }
}

/// One decoded picture, packed RGBA (4 bytes a pixel, rows without padding), or a texture (BC1, BC3
/// or YUV: `texture`, with `rgba` empty). Read the pixels with [`Frame::rgba`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub index: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// The picture as blocks of the GPU's own format, for it to take as they are.
    pub texture: Option<(Texture, Arc<[u8]>)>,
    /// It has an alpha channel: where it is not opaque, what is below it shows.
    pub alpha: bool,
}

impl Frame {
    /// The pixels as packed RGBA, decoded on the CPU when the frame is a texture.
    pub fn rgba(&self) -> Cow<'_, [u8]> {
        match &self.texture {
            Some((Texture::Bc1, blocks)) => {
                Cow::Owned(xhape_core::bc1_to_rgba(blocks, self.width, self.height))
            }
            Some((Texture::Bc3, blocks)) => {
                Cow::Owned(xhape_core::bc3_to_rgba(blocks, self.width, self.height))
            }
            Some((Texture::Yuv(format), planes)) => Cow::Owned(xhape_core::yuv420_to_rgba(
                planes,
                self.width,
                self.height,
                *format,
            )),
            None => Cow::Borrowed(&self.rgba),
        }
    }
}

/// An open video file that hands out any of its frames by index, exactly: a frame far from the last
/// one decoded is reached by seeking to the keyframe before it and decoding up to it.
pub struct VideoFile {
    input: Input,
    stream: usize,
    decoder: decoder::Video,
    scaler: Option<Scaler>,
    /// The size frames are converted to; `None` keeps the video's own.
    output: Option<(u32, u32)>,
    time_base: Rational,
    start_pts: i64,
    info: VideoInfo,
    /// The last frame handed out, returned again when asked for twice.
    last: Option<Frame>,
    /// A frame decoded past the one asked for (a gap in the timestamps), kept for the next call.
    ahead: Option<(u64, frame::Video)>,
    /// Index of the last frame the decoder produced; `None` right after opening or seeking.
    decoded: Option<u64>,
    /// The frame the last seek aimed at.
    sought: Option<u64>,
    /// No packet has been read since the file was opened: it is still at its start.
    untouched: bool,
    eof: bool,
    decoding: Decoding,
    /// The decoder holds a GPU device, even when FFmpeg went on on the CPU without it.
    gpu: bool,
    /// DXV DXT1 or DXT5 read straight from the packets, as BC1 or BC3 blocks (see [`crate::dxv`]).
    direct: bool,
    /// Like `ahead`, for `direct`: the packet of a frame past the one asked for.
    ahead_packet: Option<(u64, Vec<u8>)>,
}

impl VideoFile {
    /// Opens the file to decode on the CPU, as probing and thumbnails do.
    pub fn open(path: &Path) -> Result<Self, VideoError> {
        Self::open_with(path, false)
    }

    /// Opens the file to decode on the GPU when this computer has a decoder for its codec, and on
    /// the CPU otherwise; a GPU that fails later hands over to the CPU on its own.
    pub fn open_accelerated(path: &Path) -> Result<Self, VideoError> {
        Self::open_with(path, true)
    }

    fn open_with(path: &Path, accelerate: bool) -> Result<Self, VideoError> {
        crate::init()?;
        let mut input = ffmpeg_next::format::input(path)?;
        let stream = input
            .streams()
            .best(Type::Video)
            .ok_or(VideoError::NoVideo)?;
        let index = stream.index();
        let time_base = stream.time_base();
        let rate = [stream.avg_frame_rate(), stream.rate()]
            .into_iter()
            .find(|r| r.numerator() > 0 && r.denominator() > 0)
            .ok_or(VideoError::NoRate)?;
        let rate = Rate::new(
            rate.numerator().unsigned_abs(),
            rate.denominator().unsigned_abs(),
        );
        let start_pts = Some(stream.start_time())
            .filter(|&t| t != ffmpeg_next::ffi::AV_NOPTS_VALUE)
            .unwrap_or(0);
        let frames = u64::try_from(stream.frames())
            .ok()
            .filter(|&n| n > 0)
            .or_else(|| {
                Some(ticks_to_index(stream.duration().max(0), time_base, rate)).filter(|&n| n > 0)
            })
            // Matroska and WebM keep no count or duration per stream: the container's duration.
            .unwrap_or_else(|| {
                let micros = ffmpeg_next::Rational::new(1, ffmpeg_next::ffi::AV_TIME_BASE);
                ticks_to_index(input.duration().max(0), micros, rate)
            })
            // A still image (PNG, JPEG...) has no length at all: it is one frame.
            .max(1);
        let parameters = stream.parameters();
        // FFmpeg's own VP8 and VP9 decoders leave a WebM alpha track out; libvpx's reads it.
        let alpha_decoder = (stream.metadata().get("alpha_mode") == Some("1"))
            .then(|| match parameters.id() {
                codec::Id::VP8 => ffmpeg_next::decoder::find_by_name("libvpx"),
                codec::Id::VP9 => ffmpeg_next::decoder::find_by_name("libvpx-vp9"),
                _ => None,
            })
            .flatten();
        let texture = if accelerate && parameters.id() == codec::Id::DXV {
            let (width, height) = parameters_size(&parameters);
            first_packet_texture(&mut input, index, start_pts, width, height)?
        } else {
            None
        };
        let direct = texture.is_some();
        let (decoder, decoding) = match alpha_decoder {
            Some(alpha) => (
                {
                    let mut context = CodecContext::from_parameters(parameters)?;
                    threaded(&mut context);
                    context.decoder().open_as(alpha)?.video()?
                },
                Decoding::Software,
            ),
            None => open_decoder(parameters, accelerate)?,
        };
        let codec = decoder.id().name().to_owned();
        let has_audio = input.streams().best(Type::Audio).is_some();
        let info = VideoInfo {
            width: decoder.width(),
            height: decoder.height(),
            rate,
            frames,
            codec,
            profile: match decoder.profile() {
                ffmpeg_next::codec::Profile::H264(profile) => Some(format!("{profile:?}")),
                _ => None,
            },
            has_audio,
            alpha: match texture {
                Some(texture) => texture == Texture::Bc3,
                None => alpha_decoder.is_some() || has_alpha(decoder.format()),
            },
        };
        Ok(Self {
            input,
            stream: index,
            decoder,
            scaler: None,
            output: None,
            time_base,
            start_pts,
            info,
            last: None,
            ahead: None,
            decoded: None,
            sought: None,
            // Looking at the first packet moved the file on.
            untouched: !direct,
            eof: false,
            decoding: match texture {
                Some(Texture::Bc1) => Decoding::Texture("dxt1"),
                // `texture_kind` only finds DXV, which is BC1 or BC3.
                Some(_) => Decoding::Texture("dxt5"),
                None => decoding,
            },
            gpu: !direct && decoding != Decoding::Software,
            direct,
            ahead_packet: None,
        })
    }

    /// Where the frames are decoded now.
    pub fn decoding(&self) -> Decoding {
        self.decoding
    }

    /// Goes on decoding on the CPU after the GPU failed: the next frame is found by a seek.
    fn fall_back_to_software(&mut self) -> Result<(), VideoError> {
        let parameters = self
            .input
            .stream(self.stream)
            .ok_or(VideoError::NoVideo)?
            .parameters();
        (self.decoder, self.decoding) = open_decoder(parameters, false)?;
        self.gpu = false;
        self.scaler = None;
        self.ahead = None;
        self.decoded = None;
        self.eof = false;
        Ok(())
    }

    /// Converts the frames to `width` x `height` from now on, e.g. for thumbnails.
    pub fn set_output_size(&mut self, width: u32, height: u32) {
        if self.direct {
            // Only the decoder converts sizes: go on with it, from a seek.
            self.direct = false;
            self.decoding = Decoding::Software;
            self.ahead_packet = None;
            self.decoded = None;
        }
        self.output = Some((width.max(1), height.max(1)));
    }

    pub fn info(&self) -> &VideoInfo {
        &self.info
    }

    /// The frame at `index`, counted from 0 at the video's own rate. When the stream skips that
    /// index (a gap in variable frame rate material), the frame before it is the one shown.
    pub fn frame(&mut self, index: u64) -> Result<Frame, VideoError> {
        if index >= self.info.frames {
            return Err(VideoError::PastEnd {
                index,
                frames: self.info.frames,
            });
        }
        if let Some(last) = &self.last {
            if last.index == index {
                return Ok(last.clone());
            }
            // A frame kept from a gap is on screen until the next one starts.
            if let Some(next) = self.ahead_index()
                && last.index < index
                && index < next
            {
                return Ok(Frame {
                    index,
                    ..last.clone()
                });
            }
        }
        let frame = match self.decode(index) {
            Err(VideoError::Ffmpeg(_)) if self.gpu => {
                self.fall_back_to_software()?;
                self.decode(index)?
            }
            decoded => decoded?,
        };
        self.last = Some(frame.clone());
        Ok(frame)
    }

    fn decode(&mut self, index: u64) -> Result<Frame, VideoError> {
        let on_course = self
            .decoded
            .is_some_and(|at| at < index && index - at <= DECODE_AHEAD);
        // A file just opened is at its first frame already. A still image (image2) must not be
        // sought there: the demuxer loses its only packet.
        let at_start = index == 0 && self.untouched;
        if !on_course && !at_start {
            self.seek(index)?;
        }
        if self.direct {
            return self.decode_direct(index);
        }
        let picture = self.decode_up_to(index)?;
        self.convert(index, &picture)
    }

    /// The index of the frame kept past the one asked for, if there is one.
    fn ahead_index(&self) -> Option<u64> {
        let packet = self.ahead_packet.as_ref().map(|(at, _)| *at);
        packet.or(self.ahead.as_ref().map(|(at, _)| *at))
    }

    /// [`Self::decode_up_to`] for `direct`: every packet is a whole frame, so the ones before
    /// `index` are not even unpacked.
    fn decode_direct(&mut self, index: u64) -> Result<Frame, VideoError> {
        let mut before = match self.ahead_packet.take() {
            Some((at, packet)) if at == index => return self.texture(index, &packet),
            Some((at, packet)) if at < index => Some(packet),
            Some(_) => {
                self.seek(index)?;
                None
            }
            None => None,
        };
        loop {
            let Some((at, packet)) = self.next_packet() else {
                let shown = before.ok_or(VideoError::PastEnd {
                    index,
                    frames: self.info.frames,
                })?;
                return self.texture(index, &shown);
            };
            self.decoded = Some(at);
            match at.cmp(&index) {
                Ordering::Less => before = Some(packet),
                Ordering::Equal => return self.texture(index, &packet),
                Ordering::Greater => match before {
                    Some(shown) => {
                        self.ahead_packet = Some((at, packet));
                        return self.texture(index, &shown);
                    }
                    // The container's keyframe index was off (see `reseek_before`).
                    None => {
                        let shown = self.sought.unwrap_or(index);
                        if shown == 0 {
                            return self.texture(index, &packet);
                        }
                        self.seek(shown.saturating_sub(DECODE_AHEAD))?;
                        return self.decode_direct(index);
                    }
                },
            }
        }
    }

    /// The next packet of the video stream with the index of its frame; `None` at the end.
    fn next_packet(&mut self) -> Option<(u64, Vec<u8>)> {
        self.untouched = false;
        let (start, time_base, rate) = (self.start_pts, self.time_base, self.info.rate);
        self.input.packets().find_map(|(stream, packet)| {
            let data = packet.data()?;
            let pts = packet.pts().or(packet.dts()).unwrap_or(start);
            (stream.index() == self.stream).then(|| {
                (
                    ticks_to_index((pts - start).max(0), time_base, rate),
                    data.to_vec(),
                )
            })
        })
    }

    /// The frame at `index` out of `packet`, as the blocks in it.
    fn texture(&self, index: u64, packet: &[u8]) -> Result<Frame, VideoError> {
        let (width, height) = (self.info.width, self.info.height);
        let (texture, blocks) = crate::dxv::blocks(packet, width, height)
            .unwrap_or(Err(VideoError::Dxv("the packet is not DXT1 or DXT5")))?;
        Ok(Frame {
            index,
            width,
            height,
            rgba: Vec::new(),
            texture: Some((texture, blocks.into())),
            alpha: texture == Texture::Bc3,
        })
    }

    fn seek(&mut self, index: u64) -> Result<(), VideoError> {
        // FFmpeg tries the GPU again after every seek: once it has refused the stream, it is let go.
        if self.gpu && self.decoding == Decoding::Software {
            self.fall_back_to_software()?;
        }
        let pts = self.start_pts + index_to_ticks(index, self.time_base, self.info.rate);
        let ts = rescale(pts, self.time_base, Rational::new(1, AV_TIME_BASE as i32));
        // The keyframe at or before `ts` (FFmpeg takes the end of the range as inclusive).
        self.input.seek(ts, ..ts)?;
        self.decoder.flush();
        self.ahead = None;
        self.ahead_packet = None;
        self.decoded = None;
        self.sought = Some(index);
        self.eof = false;
        Ok(())
    }

    /// Decodes until the frame at `index` or, if the stream has none there, the last one before it.
    fn decode_up_to(&mut self, index: u64) -> Result<frame::Video, VideoError> {
        let mut before = match self.ahead.take() {
            Some((at, picture)) if at == index => return Ok(picture),
            Some((at, picture)) if at < index => Some(picture),
            // Only a seek reaches an earlier frame.
            Some(_) => {
                self.seek(index)?;
                None
            }
            None => None,
        };
        loop {
            let mut picture = frame::Video::empty();
            match self.decoder.receive_frame(&mut picture) {
                Ok(()) => {
                    let at = self.index_of(&picture);
                    self.decoded = Some(at);
                    match at.cmp(&index) {
                        Ordering::Less => before = Some(picture),
                        Ordering::Equal => return Ok(picture),
                        Ordering::Greater => match before {
                            Some(shown) => {
                                self.ahead = Some((at, picture));
                                return Ok(shown);
                            }
                            None => return self.reseek_before(index, picture),
                        },
                    }
                }
                Err(ffmpeg_next::Error::Eof) => {
                    return before.ok_or(VideoError::PastEnd {
                        index,
                        frames: self.info.frames,
                    });
                }
                Err(ffmpeg_next::Error::Other { errno }) if errno == EAGAIN => self.feed()?,
                Err(err) => return Err(err.into()),
            }
        }
    }

    /// The first frame after a seek is already past `index`: the container's keyframe index was
    /// off. Seeking further back and decoding again finds the frame; when the seek was already at
    /// the start, the stream begins after `index` and its first frame is the one shown.
    fn reseek_before(
        &mut self,
        index: u64,
        first: frame::Video,
    ) -> Result<frame::Video, VideoError> {
        let shown = self.sought.unwrap_or(index);
        if shown == 0 {
            return Ok(first);
        }
        self.seek(shown.saturating_sub(DECODE_AHEAD))?;
        self.decode_up_to(index)
    }

    /// Sends the decoder the next packet of the video stream, or the end of the file.
    fn feed(&mut self) -> Result<(), VideoError> {
        if self.eof {
            return Err(ffmpeg_next::Error::Eof.into());
        }
        self.untouched = false;
        for (stream, packet) in self.input.packets() {
            if stream.index() == self.stream {
                self.decoder.send_packet(&packet)?;
                return Ok(());
            }
        }
        self.eof = true;
        self.decoder.send_eof()?;
        Ok(())
    }

    fn index_of(&self, picture: &frame::Video) -> u64 {
        let pts = picture
            .timestamp()
            .or(picture.pts())
            .unwrap_or(self.start_pts);
        ticks_to_index(
            (pts - self.start_pts).max(0),
            self.time_base,
            self.info.rate,
        )
    }

    fn convert(&mut self, index: u64, picture: &frame::Video) -> Result<Frame, VideoError> {
        // A frame on the GPU is copied into memory first, in the GPU's own layout (NV12, P010).
        let copied;
        // SAFETY: `picture` is a valid frame; its `hw_frames_ctx` is only read.
        let picture = if unsafe { (*picture.as_ptr()).hw_frames_ctx.is_null() } {
            // FFmpeg goes on on the CPU by itself when the GPU cannot take this stream.
            self.decoding = Decoding::Software;
            picture
        } else {
            let mut memory = frame::Video::empty();
            // SAFETY: both frames are valid; FFmpeg allocates `memory`'s buffers.
            let result = unsafe {
                ffmpeg_next::ffi::av_hwframe_transfer_data(memory.as_mut_ptr(), picture.as_ptr(), 0)
            };
            if result < 0 {
                return Err(ffmpeg_next::Error::from(result).into());
            }
            copied = memory;
            &copied
        };
        // A full-size picture the GPU can convert is kept as it is: no scaling and no RGBA copy.
        if self.output.is_none()
            && let Some(frame) = yuv_frame(index, picture)
        {
            return Ok(frame);
        }
        let (source_width, source_height) = (picture.width(), picture.height());
        let (width, height) = self.output.unwrap_or((source_width, source_height));
        let row = width as usize * 4;
        // Same-size RGBA through swscale costs several ms per 1080p frame, so skip it when it
        // would only copy. `rgb0` (what HAP gives) has junk in the 4th byte: opaque it.
        if (width, height) == (source_width, source_height)
            && matches!(picture.format(), Pixel::RGBA | Pixel::RGBZ)
        {
            let mut rgba = pack_rows(picture.data(0), picture.stride(0), row, height as usize);
            if picture.format() == Pixel::RGBZ {
                rgba.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
            }
            return Ok(Frame {
                texture: None,
                index,
                width,
                height,
                rgba,
                alpha: has_alpha(picture.format()),
            });
        }
        let scaler = match &mut self.scaler {
            Some(scaler)
                if scaler.input().width == source_width
                    && scaler.input().height == source_height
                    && scaler.input().format == picture.format()
                    && (scaler.output().width, scaler.output().height) == (width, height) =>
            {
                scaler
            }
            slot => slot.insert(Scaler::get(
                picture.format(),
                source_width,
                source_height,
                Pixel::RGBA,
                width,
                height,
                // Area averaging keeps small pictures from shimmering; same size is a copy.
                if self.output.is_some() {
                    Flags::AREA
                } else {
                    Flags::BILINEAR
                },
            )?),
        };
        let mut rgba = frame::Video::empty();
        scaler.run(picture, &mut rgba)?;
        let packed = pack_rows(rgba.data(0), rgba.stride(0), row, height as usize);
        Ok(Frame {
            texture: None,
            index,
            width,
            height,
            rgba: packed,
            alpha: has_alpha(picture.format()),
        })
    }
}

/// `picture` as a YUV texture when it is NV12 or P010 (8 or 10 bits, what a GPU decoder gives).
fn yuv_frame(index: u64, picture: &frame::Video) -> Option<Frame> {
    let wide = match picture.format() {
        Pixel::NV12 => false,
        Pixel::P010LE => true,
        _ => return None,
    };
    let (width, height) = (picture.width(), picture.height());
    let format = yuv_format(picture.color_space(), picture.color_range(), height, wide);
    let planes = pack_semi_planar(
        [picture.data(0), picture.data(1)],
        [picture.stride(0), picture.stride(1)],
        (width, height),
        wide,
    );
    Some(Frame {
        index,
        width,
        height,
        rgba: Vec::new(),
        texture: Some((Texture::Yuv(format), planes.into())),
        alpha: false,
    })
}

/// How to read a picture's colours: the matrix and range it says, and when it says nothing, BT.709
/// from 720 lines up (BT.601 below) and limited range.
fn yuv_format(
    space: ffmpeg_next::color::Space,
    range: ffmpeg_next::color::Range,
    height: u32,
    wide: bool,
) -> xhape_core::Yuv420 {
    use ffmpeg_next::color::{Range, Space};
    use xhape_core::{YuvMatrix, YuvRange};
    let matrix = match space {
        Space::BT709 => YuvMatrix::Bt709,
        Space::BT470BG | Space::SMPTE170M => YuvMatrix::Bt601,
        Space::BT2020NCL | Space::BT2020CL => YuvMatrix::Bt2020,
        _ if height >= 720 => YuvMatrix::Bt709,
        _ => YuvMatrix::Bt601,
    };
    xhape_core::Yuv420 {
        wide,
        matrix,
        range: if range == Range::JPEG {
            YuvRange::Full
        } else {
            YuvRange::Limited
        },
    }
}

/// The luma plane then the chroma plane of a `width` x `height` picture, each row without the
/// padding of its stride; `wide` samples are two bytes.
fn pack_semi_planar(
    planes: [&[u8]; 2],
    strides: [usize; 2],
    (width, height): (u32, u32),
    wide: bool,
) -> Vec<u8> {
    let sample = if wide { 2 } else { 1 };
    let (cw, ch) = xhape_core::chroma_size(width, height);
    let mut packed = pack_rows(
        planes[0],
        strides[0],
        width as usize * sample,
        height as usize,
    );
    packed.extend(pack_rows(
        planes[1],
        strides[1],
        cw as usize * 2 * sample,
        ch as usize,
    ));
    packed
}

fn parameters_size(parameters: &codec::Parameters) -> (u32, u32) {
    // SAFETY: the parameters are valid; `width` and `height` are plain fields.
    let raw = unsafe { &*parameters.as_ptr() };
    (raw.width.unsigned_abs(), raw.height.unsigned_abs())
}

/// The kind of texture of the stream's first packet when it is DXV that [`crate::dxv`] reads. The
/// file is put back at its start after.
fn first_packet_texture(
    input: &mut Input,
    stream: usize,
    start_pts: i64,
    width: u32,
    height: u32,
) -> Result<Option<Texture>, VideoError> {
    let found = input
        .packets()
        .find(|(s, _)| s.index() == stream)
        .and_then(|(_, packet)| {
            crate::dxv::blocks(packet.data()?, width, height)?
                .ok()
                .map(|(texture, _)| texture)
        });
    if found.is_some() {
        let ts = rescale(
            start_pts,
            input.stream(stream).ok_or(VideoError::NoVideo)?.time_base(),
            Rational::new(1, AV_TIME_BASE as i32),
        );
        input.seek(ts, ..ts)?;
    }
    Ok(found)
}

/// Whether pictures in `format` carry an alpha channel.
fn has_alpha(format: Pixel) -> bool {
    // SAFETY: the descriptors are static; an unknown format has none.
    let descriptor = unsafe { ffmpeg_next::ffi::av_pix_fmt_desc_get(format.into()).as_ref() };
    descriptor.is_some_and(|d| d.flags & ffmpeg_next::ffi::AV_PIX_FMT_FLAG_ALPHA as u64 != 0)
}

/// Lets FFmpeg pick the decoder's thread count. The default is one thread, which leaves software
/// decoding (DXV and HAP slices, H.264 frames, ProRes, PNG, libvpx) on a single core.
fn threaded(context: &mut CodecContext) {
    // SAFETY: the context is not open yet; `thread_count` is a plain field read when it opens.
    unsafe { (*context.as_mut_ptr()).thread_count = 0 };
}

/// Packs `height` rows of `row` bytes out of a plane with `stride` bytes per line.
fn pack_rows(data: &[u8], stride: usize, row: usize, height: usize) -> Vec<u8> {
    let mut packed = Vec::with_capacity(row * height);
    for y in 0..height {
        packed.extend_from_slice(&data[y * stride..y * stride + row]);
    }
    packed
}

/// A decoder for a stream of `parameters`, on the GPU when `accelerate` and this computer has a
/// GPU decoder for its codec, and on the CPU otherwise.
fn open_decoder(
    parameters: codec::Parameters,
    accelerate: bool,
) -> Result<(decoder::Video, Decoding), VideoError> {
    let mut context = CodecContext::from_parameters(parameters.clone())?;
    threaded(&mut context);
    let device = accelerate.then(|| gpu_device(context.id())).flatten();
    let Some((device, name)) = device else {
        return Ok((context.decoder().video()?, Decoding::Software));
    };
    let h264 = context.id() == codec::Id::H264;
    // SAFETY: the context is not open yet; it takes over the device reference and frees it.
    unsafe {
        let raw = context.as_mut_ptr();
        (*raw).hw_device_ctx = device;
        (*raw).extra_hw_frames = EXTRA_HW_FRAMES;
        if h264 {
            // Phone videos are tagged Baseline (not Constrained Baseline) without using FMO or
            // ASO, so GPUs decode them; FFmpeg's hwaccels refuse the profile unless told not to
            // and the file would silently fall back to the CPU.
            (*raw).hwaccel_flags |= ffmpeg_next::ffi::AV_HWACCEL_FLAG_ALLOW_PROFILE_MISMATCH;
        }
    }
    match context.decoder().video() {
        Ok(decoder) => Ok((decoder, Decoding::Hardware(name))),
        Err(_) => open_decoder(parameters, false),
    }
}

/// A GPU device that the decoder of `codec` can decode on, with its name: the first of
/// [`DEVICES`] that the decoder supports and that opens on this computer.
fn gpu_device(codec: codec::Id) -> Option<(*mut ffmpeg_next::ffi::AVBufferRef, &'static str)> {
    let decoder = ffmpeg_next::decoder::find(codec)?;
    let method = ffmpeg_next::ffi::AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32;
    DEVICES.iter().find_map(|&kind| {
        // SAFETY: the configurations are static and read until the first null one.
        let supported = (0..).map_while(|i| unsafe {
            ffmpeg_next::ffi::avcodec_get_hw_config(decoder.as_ptr(), i).as_ref()
        });
        if !supported
            .into_iter()
            .any(|config| config.device_type == kind && config.methods & method != 0)
        {
            return None;
        }
        let mut device = std::ptr::null_mut();
        // SAFETY: on success `device` is a new reference that the caller owns.
        let opened = unsafe {
            ffmpeg_next::ffi::av_hwdevice_ctx_create(
                &mut device,
                kind,
                std::ptr::null(),
                std::ptr::null_mut(),
                0,
            )
        };
        if opened < 0 || device.is_null() {
            return None;
        }
        // SAFETY: FFmpeg's names of device types are static strings.
        let name =
            unsafe { std::ffi::CStr::from_ptr(ffmpeg_next::ffi::av_hwdevice_get_type_name(kind)) };
        Some((device, name.to_str().unwrap_or("gpu")))
    })
}

/// `value` in time base `from`, in time base `to`, rounded to the nearest.
fn rescale(value: i64, from: Rational, to: Rational) -> i64 {
    let num = i128::from(value) * i128::from(from.numerator()) * i128::from(to.denominator());
    let den = i128::from(from.denominator()) * i128::from(to.numerator());
    i64::try_from((num + den / 2).div_euclid(den)).unwrap_or(i64::MAX)
}

/// The timestamp, in the stream's time base, at which frame `index` starts.
fn index_to_ticks(index: u64, time_base: Rational, rate: Rate) -> i64 {
    let num = i128::from(index) * i128::from(rate.den) * i128::from(time_base.denominator());
    let den = i128::from(rate.num) * i128::from(time_base.numerator());
    i64::try_from(num / den).unwrap_or(i64::MAX)
}

/// The frame a timestamp (from the stream's start) falls in, rounded to the nearest so a time base
/// that cannot hold the frame duration exactly (1/90000 at 29.97) still lands on the right frame.
fn ticks_to_index(ticks: i64, time_base: Rational, rate: Rate) -> u64 {
    let num = i128::from(ticks) * i128::from(time_base.numerator()) * i128::from(rate.num);
    let den = i128::from(time_base.denominator()) * i128::from(rate.den);
    u64::try_from((num + den / 2) / den).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semi_planar_packing_should_drop_the_padding_and_round_chroma_up() {
        // 3 x 3: luma rows of 3 in a stride of 4, then 2 chroma rows of 2 pairs in a stride of 6.
        let luma = [1, 2, 3, 9, 4, 5, 6, 9, 7, 8, 9, 9];
        let chroma = [10, 11, 12, 13, 9, 9, 14, 15, 16, 17, 9, 9];
        let packed = pack_semi_planar([&luma, &chroma], [4, 6], (3, 3), false);
        assert_eq!(
            packed,
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]
        );
        assert_eq!(
            packed.len(),
            xhape_core::yuv420_len(
                3,
                3,
                xhape_core::Yuv420 {
                    wide: false,
                    matrix: xhape_core::YuvMatrix::Bt709,
                    range: xhape_core::YuvRange::Limited
                }
            )
        );
        // 16-bit samples: every width is doubled.
        let luma = [1u8, 0, 2, 0, 9, 9, 3, 0, 4, 0, 9, 9];
        let chroma = [5u8, 0, 6, 0, 9, 9];
        let packed = pack_semi_planar([&luma, &chroma], [6, 6], (2, 2), true);
        assert_eq!(packed, [1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0]);
    }

    #[test]
    fn the_matrix_and_range_should_follow_the_stream_or_its_height() {
        use ffmpeg_next::color::{Range, Space};
        use xhape_core::{YuvMatrix, YuvRange};
        let pick = |space, range, height| {
            let format = yuv_format(space, range, height, false);
            (format.matrix, format.range)
        };
        assert_eq!(
            pick(Space::BT709, Range::MPEG, 480),
            (YuvMatrix::Bt709, YuvRange::Limited)
        );
        assert_eq!(
            pick(Space::SMPTE170M, Range::JPEG, 1080),
            (YuvMatrix::Bt601, YuvRange::Full)
        );
        assert_eq!(pick(Space::BT470BG, Range::MPEG, 1080).0, YuvMatrix::Bt601);
        assert_eq!(
            pick(Space::BT2020NCL, Range::Unspecified, 2160),
            (YuvMatrix::Bt2020, YuvRange::Limited)
        );
        assert_eq!(
            pick(Space::Unspecified, Range::Unspecified, 720).0,
            YuvMatrix::Bt709
        );
        assert_eq!(
            pick(Space::Unspecified, Range::Unspecified, 576).0,
            YuvMatrix::Bt601
        );
    }

    /// The path a GPU decoder's NV12 frame takes: kept as planes, and read back as the right colour.
    #[test]
    fn an_nv12_picture_should_become_a_yuv_frame() {
        let (width, height) = (5, 3);
        let mut picture = frame::Video::new(Pixel::NV12, width, height);
        picture.set_color_space(ffmpeg_next::color::Space::BT709);
        picture.set_color_range(ffmpeg_next::color::Range::MPEG);
        let (stride0, stride1) = (picture.stride(0), picture.stride(1));
        picture.data_mut(0).fill(235);
        picture.data_mut(1).fill(128);
        // The last luma sample of the first row is black.
        picture.data_mut(0)[4] = 16;
        assert!(stride0 >= 5 && stride1 >= 6);
        let frame = yuv_frame(7, &picture).expect("NV12 is a YUV picture");
        let Some((Texture::Yuv(format), planes)) = &frame.texture else {
            panic!("the frame is a YUV texture");
        };
        assert!(!format.wide && frame.rgba.is_empty() && !frame.alpha);
        assert_eq!(planes.len(), 15 + 12);
        let rgba = frame.rgba();
        assert_eq!(&rgba[..4], [255, 255, 255, 255]);
        assert_eq!(&rgba[16..20], [0, 0, 0, 255]);
        let rgb = frame::Video::new(Pixel::RGBA, 2, 2);
        assert!(yuv_frame(0, &rgb).is_none());
    }

    /// Timing of the two ways a 4K NV12 frame reaches the GPU: `cargo test --release -- --ignored
    /// --nocapture nv12_costs`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn nv12_costs() {
        use std::time::Instant;
        let mut picture = frame::Video::new(Pixel::NV12, 3840, 2160);
        picture.data_mut(0).fill(100);
        picture.data_mut(1).fill(120);
        let mut scaler = Scaler::get(
            Pixel::NV12,
            3840,
            2160,
            Pixel::RGBA,
            3840,
            2160,
            Flags::BILINEAR,
        )
        .unwrap();
        let runs = 20;
        let start = Instant::now();
        for _ in 0..runs {
            let mut rgba = frame::Video::empty();
            scaler.run(&picture, &mut rgba).unwrap();
            std::hint::black_box(pack_rows(rgba.data(0), rgba.stride(0), 3840 * 4, 2160));
        }
        println!("swscale + pack RGBA: {:?} a frame", start.elapsed() / runs);
        let start = Instant::now();
        for _ in 0..runs {
            std::hint::black_box(yuv_frame(0, &picture));
        }
        println!("pack NV12: {:?} a frame", start.elapsed() / runs);
    }

    #[test]
    fn pack_rows_should_drop_the_stride_padding() {
        let data = [1, 2, 3, 9, 9, 4, 5, 6, 9, 9];
        assert_eq!(pack_rows(&data, 5, 3, 2), [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn timestamps_and_indexes_should_round_trip_at_common_time_bases() {
        let cases = [
            (Rational::new(1, 25), Rate::new(25, 1)),
            (Rational::new(1, 12_800), Rate::new(25, 1)),
            (Rational::new(1, 30_000), Rate::new(30_000, 1_001)),
            (Rational::new(1, 90_000), Rate::new(30_000, 1_001)),
            (Rational::new(1, 24_000), Rate::new(24_000, 1_001)),
        ];
        for (time_base, rate) in cases {
            for index in [0, 1, 2, 29, 1_000, 107_892] {
                let ticks = index_to_ticks(index, time_base, rate);
                assert_eq!(
                    ticks_to_index(ticks, time_base, rate),
                    index,
                    "{time_base} {index}"
                );
            }
        }
    }

    #[test]
    fn rescale_should_round_to_the_nearest() {
        assert_eq!(
            rescale(1_001, Rational::new(1, 30_000), Rational::new(1, 1_000_000)),
            33_367
        );
        assert_eq!(
            rescale(1, Rational::new(1, 25), Rational::new(1, 1_000_000)),
            40_000
        );
    }
}
