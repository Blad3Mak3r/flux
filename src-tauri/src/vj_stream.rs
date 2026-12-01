//! The sound of the VJ grid's videos, read from their files while it plays instead of decoded whole
//! into memory (see [`xhape_engine::streamed`]). Each video with sound has one [`StreamedSound`]; its
//! first two seconds and its last one are read when the video is prepared, so a clip starts at once
//! forward or in reverse, and a thread of its own, `xhape-sound`, keeps the blocks around every
//! playing voice loaded and drops the ones behind within a budget of memory.
//!
//! Nothing here runs in the audio callback, which only reads blocks that are in place and says
//! where each voice is; this thread is the only one that frees them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::{Duration, Instant};

use xhape_engine::streamed::{BLOCK_FRAMES, Reading, StreamedSound};
use xhape_video::{AudioReader, VideoError};

/// How much memory the blocks that are not kept for good may take, all sounds together.
const BUDGET: usize = 64 << 20;

/// How often the streaming thread looks at where the voices are.
const TICK: Duration = Duration::from_millis(15);

/// A voice that has not been heard from for this long is taken to have stopped: its blocks are no
/// longer wanted.
const ACTIVE_FOR: Duration = Duration::from_millis(500);

/// A file is closed when its sound has not played for this long.
const OPEN_FOR: Duration = Duration::from_secs(10);

/// How long a file that could not be read is left alone.
const RETRY_AFTER: Duration = Duration::from_secs(3);

/// How long the thread loads before it looks at the voices again.
const SLICE: Duration = Duration::from_millis(60);

struct Entry {
    path: PathBuf,
    /// `None` for a video without sound, which is remembered so it is read once.
    sound: Option<Arc<StreamedSound>>,
}

static SOUNDS: Mutex<Option<HashMap<String, Entry>>> = Mutex::new(None);
static STARTED: Once = Once::new();
/// The misses of sounds that have left, so the total never goes down.
static GONE_MISSES: AtomicU64 = AtomicU64::new(0);

/// What is known of the sound of a video.
pub enum Found {
    Sound(Arc<StreamedSound>),
    /// The video has no sound.
    Silent,
    /// It has not been prepared.
    Unknown,
}

fn with<R>(f: impl FnOnce(&mut HashMap<String, Entry>) -> R) -> R {
    f(SOUNDS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_default())
}

pub fn get(id: &str) -> Found {
    with(|sounds| match sounds.get(id) {
        Some(Entry {
            sound: Some(sound), ..
        }) => Found::Sound(Arc::clone(sound)),
        Some(_) => Found::Silent,
        None => Found::Unknown,
    })
}

/// Opens the file at `path` and reads the parts of its sound that are always kept; registers the
/// sound under the video `id`, or that it has none. Call it off the UI thread.
pub fn prepare(id: &str, path: &Path) -> Result<(), VideoError> {
    let sound = open(path)?;
    with(|sounds| {
        sounds.insert(
            id.to_owned(),
            Entry {
                path: path.to_owned(),
                sound,
            },
        );
    });
    STARTED.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("xhape-sound".into())
            .spawn(run);
        if let Err(err) = spawned {
            log::error!("could not start the sound streaming thread: {err}");
        }
    });
    Ok(())
}

fn open(path: &Path) -> Result<Option<Arc<StreamedSound>>, VideoError> {
    let Some(mut reader) = AudioReader::open(path)? else {
        return Ok(None);
    };
    let frames = reader.frames() as usize;
    if frames == 0 {
        return Ok(None);
    }
    let sound = Arc::new(StreamedSound::new(frames));
    for index in (0..sound.block_count()).filter(|index| sound.is_pinned(*index)) {
        let len = sound.block_len(index);
        sound.insert(index, reader.read((index * BLOCK_FRAMES) as u64, len)?);
    }
    Ok(Some(sound))
}

/// Forgets the videos `keep` does not know, and tells it where the others are now (a video may have
/// been relinked); a sound of a video that left goes with its blocks.
pub fn retain(mut keep: impl FnMut(&str) -> Option<Option<PathBuf>>) {
    with(|sounds| {
        sounds.retain(|id, entry| match keep(id) {
            Some(path) => {
                if let Some(path) = path {
                    entry.path = path;
                }
                true
            }
            None => {
                if let Some(sound) = &entry.sound {
                    GONE_MISSES.fetch_add(sound.misses(), Ordering::Relaxed);
                }
                false
            }
        });
    });
}

/// What the streaming has come to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Reads that found their block missing and played silence, ever.
    pub misses: u64,
    /// Bytes of blocks in memory.
    pub bytes: usize,
}

pub fn stats() -> Stats {
    with(|sounds| {
        let mut stats = Stats {
            misses: GONE_MISSES.load(Ordering::Relaxed),
            bytes: 0,
        };
        for sound in sounds.values().filter_map(|entry| entry.sound.as_ref()) {
            stats.misses += sound.misses();
            stats.bytes += sound.bytes();
        }
        stats
    })
}

/// What the thread knows of a sound.
struct Track {
    sound: Arc<StreamedSound>,
    path: PathBuf,
    readings: Vec<Reading>,
    heard: Instant,
    reader: Option<AudioReader>,
    /// Not tried again before.
    retry: Option<Instant>,
}

fn run() {
    let mut tracks: HashMap<String, Track> = HashMap::new();
    loop {
        std::thread::sleep(TICK);
        let now = Instant::now();
        refresh(&mut tracks, now);
        let started = Instant::now();
        while started.elapsed() < SLICE && load_next(&mut tracks, Instant::now(), BUDGET) {}
    }
}

/// Brings the tracks in line with the registry and with what the callback says.
fn refresh(tracks: &mut HashMap<String, Track>, now: Instant) {
    let known: Vec<(String, Arc<StreamedSound>, PathBuf)> = with(|sounds| {
        sounds
            .iter()
            .filter_map(|(id, e)| Some((id.clone(), Arc::clone(e.sound.as_ref()?), e.path.clone())))
            .collect()
    });
    tracks.retain(|id, track| {
        known
            .iter()
            .any(|(known, sound, _)| known == id && Arc::ptr_eq(sound, &track.sound))
    });
    for (id, sound, path) in known {
        let track = tracks.entry(id).or_insert_with(|| Track {
            sound: Arc::clone(&sound),
            path: path.clone(),
            readings: Vec::new(),
            heard: now,
            reader: None,
            retry: None,
        });
        track.path = path;
        track.sound.reap();
        let wanted = track.sound.take_wanted();
        if !wanted.is_empty() {
            track.readings = wanted;
            track.heard = now;
        } else if now.duration_since(track.heard) > ACTIVE_FOR {
            track.readings.clear();
        }
        if now.duration_since(track.heard) > OPEN_FOR {
            track.reader = None;
        }
    }
}

/// Loads the block a voice needs soonest, making room for it if it must; `false` when there is
/// nothing to do.
fn load_next(tracks: &mut HashMap<String, Track>, now: Instant, budget: usize) -> bool {
    let mut best: Option<(usize, String, usize)> = None;
    for (id, track) in tracks.iter() {
        if track.retry.is_some_and(|at| at > now) {
            continue;
        }
        let last = track.sound.block_count().saturating_sub(1);
        for reading in &track.readings {
            let needs = reading.needs();
            for block in *needs.start()..=(*needs.end()).min(last) {
                let Some(distance) = distance(track, block) else {
                    continue;
                };
                if !track.sound.is_loaded(block)
                    && best.as_ref().is_none_or(|(d, ..)| distance < *d)
                {
                    best = Some((distance, id.clone(), block));
                }
            }
        }
    }
    let Some((distance, id, block)) = best else {
        return false;
    };
    let Some(track) = tracks.get(&id) else {
        return false;
    };
    let bytes = track.sound.block_len(block) * 4;
    if !track.sound.is_pinned(block) && loose(tracks) + bytes > budget {
        // Make room with the block that is wanted least, if it is wanted less than this one.
        let Some((_, victim_id, victim)) = victim(tracks, distance) else {
            return false;
        };
        if let Some(victim_track) = tracks.get(&victim_id) {
            victim_track.sound.evict(victim);
        }
    }
    let Some(track) = tracks.get_mut(&id) else {
        return false;
    };
    if let Err(err) = read_block(track, block) {
        if track.retry.is_none() {
            log::warn!(
                "could not read the sound of {}: {err}",
                track.path.display()
            );
        }
        track.reader = None;
        track.retry = Some(now + RETRY_AFTER);
    } else {
        track.retry = None;
    }
    true
}

/// How soon a voice of `track` wants `block`: `None` when none does.
fn distance(track: &Track, block: usize) -> Option<usize> {
    track
        .readings
        .iter()
        .filter(|reading| reading.needs().contains(&block))
        .map(|reading| reading.distance_to(block))
        .min()
}

/// Bytes of the blocks that are not kept for good, over all sounds.
fn loose(tracks: &HashMap<String, Track>) -> usize {
    tracks.values().map(|t| t.sound.loose_bytes()).sum()
}

/// The loaded block that is wanted least and further than `than`, which is the one to give up.
fn victim(tracks: &HashMap<String, Track>, than: usize) -> Option<(usize, String, usize)> {
    let mut worst: Option<(usize, String, usize)> = None;
    for (id, track) in tracks {
        for block in 0..track.sound.block_count() {
            if track.sound.is_pinned(block) || !track.sound.is_loaded(block) {
                continue;
            }
            // A block no voice needs is further than any that one does.
            let far = distance(track, block).unwrap_or(usize::MAX);
            if far > than && worst.as_ref().is_none_or(|(d, ..)| far > *d) {
                worst = Some((far, id.clone(), block));
            }
        }
    }
    worst
}

fn read_block(track: &mut Track, block: usize) -> Result<(), VideoError> {
    if track.reader.is_none() {
        track.reader = AudioReader::open(&track.path)?;
    }
    let Some(reader) = track.reader.as_mut() else {
        return Err(VideoError::NoSound);
    };
    let samples = reader.read((block * BLOCK_FRAMES) as u64, track.sound.block_len(block))?;
    track.sound.insert(block, samples);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use xhape_engine::streamed::Heading;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/xhape-video/tests/fixtures/tone.mp4")
    }

    #[test]
    fn open_should_read_the_start_and_end_of_a_short_sound_and_nothing_for_a_silent_video() {
        let sound = open(&fixture()).unwrap().unwrap();
        assert!(sound.frames() > 40_000);
        assert!((0..sound.block_count()).all(|i| sound.is_loaded(i)));
        let silent = fixture().with_file_name("gray25.mp4");
        assert!(open(&silent).unwrap().is_none());
    }

    #[test]
    fn the_streamer_should_load_what_a_voice_needs_first_and_stay_within_its_budget() {
        // Twenty seconds long on paper; the blocks past the file read as silence, which is enough
        // to follow what is loaded and what is given up.
        let sound = Arc::new(StreamedSound::new(BLOCK_FRAMES * 20));
        for block in 3..=5 {
            sound.insert(block, vec![0; BLOCK_FRAMES * 2]);
        }
        let mut tracks = HashMap::from([(
            "a".to_owned(),
            Track {
                sound: Arc::clone(&sound),
                path: fixture(),
                readings: vec![Reading {
                    block: 10,
                    heading: Heading::Forward,
                }],
                heard: Instant::now(),
                reader: None,
                retry: None,
            },
        )]);
        let budget = BLOCK_FRAMES * 4 * 3;
        let now = Instant::now();
        while load_next(&mut tracks, now, budget) {}
        // Three blocks fit: the one it is in and the two after it, in place of the idle ones.
        for block in 10..=12 {
            assert!(sound.is_loaded(block), "block {block}");
        }
        for block in 3..=5 {
            assert!(!sound.is_loaded(block), "block {block} should have gone");
        }
        assert_eq!(sound.loose_bytes(), budget);
    }
}
