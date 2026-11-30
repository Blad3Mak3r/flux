//! The `.xhape` project file (legacy `.flx` and `.fxtc`): a zip with `project.json` and the project's audio files.

mod archive;
mod bulk_ops;
mod clips;
mod cue_ops;
mod dmx;
mod dropped;
mod error;
mod events;
pub mod generator;
pub mod graph;
mod item_ops;
pub mod keymap;
mod marks;
pub mod media;
pub(crate) mod meta;
mod migrate;
mod model;
pub mod operator;
pub use operator::{Alignment, GeneratedVoice, OperatorOp, VoiceOrder, VoiceStatus, VoiceView};
pub mod mapping;
mod outputs;
mod preview;
pub mod recovery;
pub mod routing;
pub use outputs::{ClickSettings, LtcSignal, MtcSignal, ShowOutputs, SignalOp, UNASSIGNED_DEVICE};
pub mod playhead;
mod serde_util;
mod session;
pub mod show;
pub mod tempo_map;
#[cfg(test)]
mod test_util;
mod track_ops;
mod video_clips;
pub mod vj;
pub mod vj_dashboard;
pub mod vj_effects;
pub mod vj_feedback;
mod vj_file;
pub mod vj_groups;
pub mod vj_layout;
pub mod vj_mapfile;
pub mod vj_mapping;
pub mod vj_modulation;
pub mod vj_osc_feedback;
pub mod vj_presets;
pub use show::{ControlKind, Setlist, SetlistEntry, ShowEdit, TimelineControl, Transition};

pub use archive::{AssetSource, ProjectArchive, ProjectMeta, open, read_meta, save};
pub use bulk_ops::{Extent, ItemsOp, Lengths, Ripple};
pub use clips::{ClipOp, apply as apply_clip_op};
pub use cue_ops::{CueEdited, CueOp, CueTrackKind};
pub use dmx::{
    DmxChannel, DmxDestination, DmxOp, DmxProtocol, DmxScene, MAX_SCENE_CHANNELS, MAX_UNIVERSE,
    UNIVERSE_SIZE,
};
pub use dropped::{Dropped, MediaKind, Staged, media_kind};
pub use error::{ProjectError, Result};
pub use events::{
    MidiEvent, MidiMessage, MidiPortRef, MscCommand, OscArg, OscDestination, OscEvent,
};
pub use item_ops::{Fade, ItemOp, MAX_TRACK_NAME};
pub use marks::{MarksOp, marker_step};
pub use model::{
    AUDIO_DIR, AudioAsset, AudioClip, AudioOutput, Autosave, DEFAULT_LTC_LEVEL, ENVELOPE_MAX_DB,
    ENVELOPE_MIN_DB, ENVELOPE_TICKS_PER_FRAME, EnvCurve, EnvPoint, FORMAT_VERSION, FadeCurve,
    LtcOutput, MAX_BEATS_PER_BAR, MAX_BPM, MAX_CLIP_NAME, MAX_ENVELOPE_POINTS, MAX_OFFSET_MS,
    MIN_BPM, Marker, MediaLink, Meta, MetronomeOutput, MidiClockOutput, MtcOutput, Note,
    OutputConfig, Project, Region, Tempo, TempoChange, TimecodeSettings, Timeline, Track,
    TrackKind, VIDEO_DIR, VideoAsset, VideoClip, VideoFit,
};
pub use preview::{AudioStamp, Preview};
pub use session::{Document, ProjectState, SaveSnapshot, Session};
pub use tempo_map::{BarBeat, BeatSegment, TempoMap};
pub use video_clips::VideoClipOp;
pub use vj::{DropAt, DropSource, ProjectMode, VjOp};
pub use xhape_core::FrameRate;

/// The extension new projects are saved with.
pub const PROJECT_EXTENSION: &str = "xhape";
/// The extensions of projects that still open: the legacy `flx` and `fxtc` besides the current one.
const LEGACY_EXTENSIONS: [&str; 2] = ["flx", "fxtc"];

/// Whether a path has a supported project extension, including legacy projects.
pub fn is_project_path(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|ext| {
        ext.eq_ignore_ascii_case(PROJECT_EXTENSION)
            || LEGACY_EXTENSIONS
                .iter()
                .any(|old| ext.eq_ignore_ascii_case(old))
    })
}

#[cfg(test)]
mod tests {
    use super::is_project_path;
    use std::path::Path;

    #[test]
    fn project_path_should_accept_both_extensions_case_insensitively() {
        for name in [
            "show.xhape",
            "show.XHAPE",
            "show.flx",
            "show.FLX",
            "show.fxtc",
            "show.FXTC",
        ] {
            assert!(is_project_path(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn project_path_should_reject_other_extensions_and_missing_extensions() {
        for name in [
            "show",
            "show.zip",
            "show.flx.tmp",
            "show.xhape.bak",
            "show.fxtc.bak",
            "flx",
            "xhape",
        ] {
            assert!(!is_project_path(Path::new(name)), "{name}");
        }
    }
}
