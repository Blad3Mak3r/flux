//! Video files as the engine shows them. FFmpeg demuxes and decodes them (see
//! `docs/video.md`); which frame a clip shows at a point of the timeline is a pure function of the
//! timeline position ([`source_frame`]), so the picture follows the engine clock and never a timer
//! of its own.

mod audio;
mod deck;
mod decode;
mod dxv;
mod generate;
mod grid;
mod hap;
mod layers;
mod mapping;
mod player;
mod record;
mod still;
mod thumbs;

pub use audio::{AudioReader, audio_wav};
pub use deck::{
    PRELOAD_FRAMES, PlayerDecoding, PlayerTiming, Shown, ShownMedia, StillWanted, Stills,
    VideoDeck, decode_still,
};
pub use decode::{Decoding, Frame, Texture, VideoError, VideoFile, VideoInfo};
pub use grid::{Fade, GridPlay, Launched, Leaving, frame_at, video_seconds};
pub use hap::{convert_to_hap, hap_available};
pub use layers::{Cue, GroupLook, Layer, Probe, TransitionMix, layers, upcoming};
pub use mapping::{Rate, source_frame, timeline_frames};
pub use player::{DecodeTiming, PlayerState, PlayerStats, VideoPlayer};
pub use record::{Config as RecordConfig, Counters as RecordCounters, Recorder, encoded_size};
pub use still::{first_frame, info};
pub use thumbs::{
    POSTER_HEIGHT, THUMB_HEIGHT, Thumbs, hover_preview, jpeg, poster, thumbnails, thumbnails_with,
};

/// Starts FFmpeg's global state. Safe to call more than once; [`VideoFile::open`] calls it.
pub fn init() -> Result<(), VideoError> {
    ffmpeg_next::init().map_err(VideoError::from)
}
