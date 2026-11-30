//! The real-time side of Xhape: transport, signal encoders (LTC, MTC), the mixer, the cues of the
//! Live view and the output that opens the audio and MIDI devices. No Tauri in here, so it is
//! testable without a window.

pub mod analysis;
pub mod artnet;
pub mod chase;
pub mod control;
pub mod control_in;
pub mod control_light;
pub mod cue_routes;
pub mod cue_search;
pub mod cue_sheet;
pub mod cues;
pub mod devices;
pub mod dmx;
pub mod fire;
pub mod grid_audio;
pub mod ltc;
pub mod ltc_wav;
pub mod metronome;
pub mod midi_clock;
pub mod midi_cue;
pub mod midi_panic;
pub mod mixer;
pub mod mtc;
pub mod osc;
pub mod output;
pub mod transport;

pub mod preflight;

pub mod audio_routing;

pub mod recording;

pub mod show;
pub mod streamed;

mod show_events;
