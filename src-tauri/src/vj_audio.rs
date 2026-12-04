//! The sound of the VJ grid: what plays on it, as voices for the running output to mix (see
//! [`xhape_engine::grid_audio`]). It is rebuilt from the grid and the project whenever either
//! changes, and handed to the output without waiting for it.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager, State};

use crate::commands::SharedSession;
use crate::media_progress::Stage;
use crate::transport_commands::SharedOutput;
use crate::video_commands::{probed, read_probe, video_cache, video_file};
use crate::vj_commands::SharedGrid;
use crate::vj_stream::{self, Found};
use xhape_engine::grid_audio::{GridMix, GridVoice, Ramp};
use xhape_project::VideoAsset;
use xhape_project::playhead::{Playhead, Tick};
use xhape_project::vj::Vj;
use xhape_project::vj_modulation::Clock;

use crate::modulation::SharedModulation;

/// The videos whose sound is being prepared now.
static LOADING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Held while a video's sound is prepared, so only one is at a time.
static DECODING: Mutex<()> = Mutex::new(());

/// Rebuilds the grid's sound and gives it to the running output, if there is one. Never waits for
/// a video: one not decoded yet is decoded on a thread of its own, which calls this again.
pub fn refresh(app: &AppHandle) {
    let output = app.state::<SharedOutput>();
    if output
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_none()
    {
        return;
    }
    let session = app.state::<SharedSession>();
    let mix = build(app, &session, &app.state::<SharedGrid>());
    if let Some(running) = output
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
    {
        running.set_grid_audio(mix);
    }
}

fn build(app: &AppHandle, session: &SharedSession, grid: &SharedGrid) -> GridMix {
    // A video that left the project takes its streamed sound with it.
    vj_stream::retain(|id| {
        let asset = session
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .video_copy(id)?;
        // A linked video may have been relinked; an embedded one stays where it was copied.
        Some(asset.link.map(|link| PathBuf::from(link.path)))
    });
    let vj = session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .grid_shared();
    // The grid as it sounds now: a layer's volume or master may be modulated.
    let bpm = session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .tempo_bpm();
    let mut grid = grid.lock().unwrap_or_else(PoisonError::into_inner);
    let mut mix = GridMix {
        origin: grid.origin(),
        voices: Vec::new(),
    };
    let Some(vj) = vj else {
        return mix;
    };
    let tick = grid.tick(&vj, bpm);
    let now = tick.time;
    let clock = Clock {
        seconds: now.as_secs_f64(),
        beats: tick.beats,
    };
    let modulation = Arc::clone(&app.state::<SharedModulation>());
    let stored = vj;
    let vj = modulation.apply(&stored, clock);
    for (layer_id, launched) in grid.play.playing() {
        let Some(layer) = vj.layers.iter().find(|l| &l.id == layer_id) else {
            continue;
        };
        let gain = grid.play.sound_level(&vj, layer);
        let fade = launched.fading(now);
        let ramp = |rising, level| {
            fade.map(|fade| Ramp {
                since: fade.since,
                done: fade.done,
                over: fade.over,
                rising,
                level,
            })
        };
        let leaving = fade.and_then(|fade| fade.from.as_ref());
        let entering = launched
            .clip
            .as_deref()
            .zip(launched.head.as_ref())
            .map(|(clip, head)| (clip, launched.at, head, true, 1.0));
        let leaving =
            leaving.map(|left| (left.clip.as_str(), left.at, &left.head, false, left.level));
        for (clip, at, head, rising, level) in entering.into_iter().chain(leaving) {
            let moving = Moving { head, tick, bpm };
            if let Some(voice) =
                voice(app, session, &vj, clip, moving, gain).map(|voice| GridVoice {
                    key: key(layer_id, clip, at),
                    ramp: ramp(rising, level),
                    ..voice
                })
            {
                mix.voices.push(voice);
            }
        }
    }
    mix
}

/// What tells a clip launched on a layer apart from another, whatever its level.
fn key(layer: &str, clip: &str, at: Duration) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (layer, clip, at.as_nanos()).hash(&mut hasher);
    hasher.finish()
}

/// Where a clip is on the grid's clock, and the tempo, which a voice follows.
#[derive(Clone, Copy)]
struct Moving<'a> {
    head: &'a Playhead,
    tick: Tick,
    bpm: f64,
}

/// The sound of `clip`; `None` for a clip without sound, or until its video is opened and the
/// start and end of its sound are read.
fn voice(
    app: &AppHandle,
    session: &SharedSession,
    vj: &Vj,
    clip: &str,
    moving: Moving<'_>,
    gain: f32,
) -> Option<GridVoice> {
    let (_, clip) = vj.find_clip(clip)?;
    if clip.generator.is_some() {
        return None;
    }
    let asset = session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .video_copy(&clip.asset)?;
    let Some(probe) = probed(&asset.id) else {
        prepare(app, session, &asset);
        return None;
    };
    if probe.still || probe.rate_num == 0 {
        return None;
    }
    let audio = match vj_stream::get(&asset.id) {
        Found::Sound(sound) => sound,
        Found::Silent => return None,
        Found::Unknown => {
            prepare(app, session, &asset);
            return None;
        }
    };
    let length = probe.frames as f64 * f64::from(probe.rate_den) / f64::from(probe.rate_num);
    Some(GridVoice {
        key: 0,
        audio: audio.into(),
        course: moving.head.course(moving.tick, length, moving.bpm),
        length: Duration::from_secs_f64(length),
        gain,
        ramp: None,
        watch: 0,
    })
}

/// Opens a video's sound on a thread of its own, once, and then refreshes.
fn prepare(app: &AppHandle, session: &SharedSession, asset: &VideoAsset) {
    let (app, session, asset) = (app.clone(), Arc::clone(session), asset.clone());
    std::thread::spawn(move || prepare_now(&app, &session, &asset));
}

/// Opens a video's sound for streaming (see [`vj_stream`]) and reads the parts of it that are always
/// kept, waiting for its turn, unless that is being done already, and then refreshes. A still image
/// has no sound, and a video without sound is remembered as such.
fn prepare_now(app: &AppHandle, session: &SharedSession, asset: &VideoAsset) {
    let first = LOADING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_default()
        .insert(asset.id.clone());
    if !first {
        return;
    }
    let ready = {
        // One at a time, so a project full of clips does not start dozens at once.
        let _turn = DECODING.lock().unwrap_or_else(PoisonError::into_inner);
        match read_probe(session, asset) {
            None => {
                log::warn!("could not read video {} for its sound", asset.name);
                false
            }
            Some(probe) if probe.still => false,
            Some(_) if !matches!(vj_stream::get(&asset.id), Found::Unknown) => false,
            Some(_) => {
                let _stage = Stage::start(app, &asset.id, "sound");
                let opened = video_file(session, asset)
                    .map_err(|err| err.to_string())
                    .and_then(|path| {
                        vj_stream::prepare(&asset.id, &path).map_err(|err| err.to_string())
                    });
                match opened {
                    Ok(()) => true,
                    Err(err) => {
                        log::warn!("could not read the sound of video {}: {err}", asset.name);
                        false
                    }
                }
            }
        }
    };
    // A failure is tried again the next time a clip of the video plays.
    if let Some(set) = LOADING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
    {
        set.remove(&asset.id);
    }
    if ready {
        refresh(app);
    }
}

/// Opens the sound of a video when it is added to the grid and reads its start and end, so its
/// clips play with it the first time they launch. Never fails: a video that cannot be read is reported by its probe.
#[tauri::command]
pub async fn vj_prepare_sound(
    app: AppHandle,
    session: State<'_, SharedSession>,
    asset: VideoAsset,
) -> Result<(), ()> {
    if video_cache(&app).is_err() {
        return Ok(());
    }
    let session = Arc::clone(&session);
    if let Err(err) =
        tauri::async_runtime::spawn_blocking(move || prepare_now(&app, &session, &asset)).await
    {
        log::warn!("the sound of a video could not be prepared: {err}");
    }
    Ok(())
}
