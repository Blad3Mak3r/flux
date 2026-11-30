//! The types every other crate counts with: frame rates, timecode and the sample clock. No I/O,
//! no devices, no project format, so anything can depend on it.

mod bc1;
mod bc3;
mod clock;
mod timecode;
mod yuv;

pub use bc1::{bc1_len, bc1_to_rgba};
pub use bc3::{bc3_len, bc3_to_rgba};
pub use clock::Clock;
pub use timecode::{FrameRate, Timecode, TimecodeError};
pub use yuv::{Yuv420, YuvMatrix, YuvRange, chroma_size, yuv420_len, yuv420_to_rgba};

/// The sample rate the output stream runs at, and so the rate everything is decoded to.
pub const ENGINE_RATE: u32 = 48_000;
