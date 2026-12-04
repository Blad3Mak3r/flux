//! Sound read from its file while it plays, for the VJ grid: a clip's sound is not decoded into
//! memory whole but kept as fixed blocks of one second that a streaming thread fills ahead of the
//! voices and drops behind them, so memory stays bounded however many clips have sound.
//!
//! The audio callback only ever reads: a block is a slot that is either there or not, read without a
//! lock; a block that is not there plays silence and is counted as a miss. It also says, in
//! [`StreamedSound::wanted`], which block each voice is reading (one slot per voice, which
//! `GridAudio::set` assigns), which is how the streaming thread knows where to read ahead. Blocks that leave are not freed where they are taken from the slot but
//! parked in `retired` until the callback has let go of them, so the callback never frees memory.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use arc_swap::ArcSwapOption;

/// Frames in a block: one second at the engine's rate.
pub const BLOCK_FRAMES: usize = 48_000;

/// How many blocks at the start of a sound are always kept, so a clip starts at once.
const HEAD_BLOCKS: usize = 2;

/// How many voices of one sound the streamer can follow at a time; past it, slots are shared.
const WATCHED: usize = 32;

/// The slot of a voice that is not reading.
const NONE: u64 = u64::MAX;

/// A second of stereo sound, interleaved; the last block of a sound may be shorter.
#[derive(Debug)]
pub struct Block {
    samples: Box<[i16]>,
}

/// Which way a voice reads through its sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    Forward,
    Backward,
    /// Not known: a loop wrapping, a ping-pong, a still or a jump.
    Unknown,
}

/// A block a voice is reading and the way it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub block: usize,
    pub heading: Heading,
}

impl Reading {
    fn pack(self) -> u64 {
        let heading = match self.heading {
            Heading::Forward => 0,
            Heading::Backward => 1,
            Heading::Unknown => 2,
        };
        (self.block as u64) << 2 | heading
    }

    fn unpack(packed: u64) -> Option<Self> {
        (packed != NONE).then_some(Self {
            block: (packed >> 2) as usize,
            heading: match packed & 3 {
                0 => Heading::Forward,
                1 => Heading::Backward,
                _ => Heading::Unknown,
            },
        })
    }

    /// The blocks a voice reading here needs loaded: the one it is in and what it is about to
    /// reach, one behind it for a little back and forth.
    pub fn needs(self) -> std::ops::RangeInclusive<usize> {
        let (before, after) = match self.heading {
            Heading::Forward => (1, 3),
            Heading::Backward => (3, 1),
            Heading::Unknown => (2, 2),
        };
        self.block.saturating_sub(before)..=self.block + after
    }

    /// How soon a voice reading here wants `block`: 0 is the block it is in.
    pub fn distance_to(self, block: usize) -> usize {
        let ahead = match self.heading {
            Heading::Forward => block >= self.block,
            Heading::Backward => block <= self.block,
            Heading::Unknown => true,
        };
        block.abs_diff(self.block) + if ahead { 0 } else { 2 }
    }
}

/// One sound read from its file, as blocks.
#[derive(Debug)]
pub struct StreamedSound {
    frames: usize,
    blocks: Box<[ArcSwapOption<Block>]>,
    /// What each voice is reading, `NONE` when it is not; the callback writes, the streamer takes.
    wanted: [AtomicU64; WATCHED],
    misses: AtomicU64,
    bytes: AtomicUsize,
    /// Blocks taken out of `blocks` that the callback may still hold: freed by the streamer only.
    retired: Mutex<Vec<Arc<Block>>>,
}

impl StreamedSound {
    /// A sound of `frames` frames with no block loaded.
    pub fn new(frames: usize) -> Self {
        Self {
            frames,
            blocks: (0..frames.div_ceil(BLOCK_FRAMES))
                .map(|_| ArcSwapOption::empty())
                .collect(),
            wanted: std::array::from_fn(|_| AtomicU64::new(NONE)),
            misses: AtomicU64::new(0),
            bytes: AtomicUsize::new(0),
            retired: Mutex::default(),
        }
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// How many frames block `index` holds.
    pub fn block_len(&self, index: usize) -> usize {
        self.frames
            .saturating_sub(index * BLOCK_FRAMES)
            .min(BLOCK_FRAMES)
    }

    /// Whether `index` is kept for as long as the sound is on the grid: the first seconds and the
    /// last one, so a clip launched forward or in reverse starts at once.
    pub fn is_pinned(&self, index: usize) -> bool {
        let last_second = self.frames.saturating_sub(BLOCK_FRAMES) / BLOCK_FRAMES;
        index < HEAD_BLOCKS || index >= last_second
    }

    pub fn is_loaded(&self, index: usize) -> bool {
        self.blocks
            .get(index)
            .is_some_and(|slot| slot.load().is_some())
    }

    /// Puts block `index` in place. `samples` is stereo and interleaved, and lasts as long as the
    /// block does.
    pub fn insert(&self, index: usize, samples: Vec<i16>) {
        let Some(slot) = self.blocks.get(index) else {
            return;
        };
        let bytes = samples.len() * 2;
        let old = slot.swap(Some(Arc::new(Block {
            samples: samples.into_boxed_slice(),
        })));
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
        if let Some(old) = old {
            self.forget(old);
        }
    }

    /// Takes block `index` out; its memory goes when the callback has let go of it.
    pub fn evict(&self, index: usize) {
        if let Some(old) = self.blocks.get(index).and_then(|slot| slot.swap(None)) {
            self.forget(old);
        }
    }

    fn forget(&self, old: Arc<Block>) {
        self.bytes
            .fetch_sub(old.samples.len() * 2, Ordering::Relaxed);
        self.retired
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(old);
    }

    /// Frees the evicted blocks the callback has let go of. Call it from the streaming thread.
    pub fn reap(&self) {
        self.retired
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|block| Arc::strong_count(block) > 1);
    }

    /// Bytes of the blocks in place.
    pub fn bytes(&self) -> usize {
        self.bytes.load(Ordering::Relaxed)
    }

    /// Bytes of the blocks in place that are not pinned.
    pub fn loose_bytes(&self) -> usize {
        (0..self.blocks.len())
            .filter(|index| !self.is_pinned(*index) && self.is_loaded(*index))
            .map(|index| self.block_len(index) * 4)
            .sum()
    }

    /// How many reads found their block missing and played silence.
    pub fn misses(&self) -> u64 {
        self.misses.load(Ordering::Relaxed)
    }

    /// What the voices of this sound are reading now, taking it: a voice that is not playing is not
    /// in it.
    pub fn take_wanted(&self) -> Vec<Reading> {
        self.wanted
            .iter()
            .filter_map(|slot| Reading::unpack(slot.swap(NONE, Ordering::Relaxed)))
            .collect()
    }

    /// For the callback: says that the voice in reading `slot` is reading `frame` going `heading`.
    pub(crate) fn want(&self, slot: usize, frame: usize, heading: Heading) {
        let reading = Reading {
            block: frame / BLOCK_FRAMES,
            heading,
        };
        self.wanted[slot % WATCHED].store(reading.pack(), Ordering::Relaxed);
    }

    /// For the callback: a cursor that reads this sound's frames.
    pub(crate) fn cursor(&self) -> Cursor<'_> {
        Cursor {
            sound: self,
            held: [None, None],
            turn: 0,
        }
    }
}

/// Reads frames of a [`StreamedSound`] one after the other: it keeps hold of the last two blocks it
/// touched, so a run of frames takes one look at each block.
pub(crate) struct Cursor<'a> {
    sound: &'a StreamedSound,
    held: [Option<(usize, Option<Arc<Block>>)>; 2],
    turn: usize,
}

impl Cursor<'_> {
    /// The sample at `frame` of `side` (0 left, 1 right); `None` when its block is not loaded, which
    /// counts as a miss.
    pub(crate) fn sample(&mut self, frame: usize, side: usize) -> Option<i16> {
        let index = frame / BLOCK_FRAMES;
        let at = self.held.iter().position(|held| {
            held.as_ref()
                .is_some_and(|(held_index, _)| *held_index == index)
        });
        let at = at.unwrap_or_else(|| {
            let slot = self.turn;
            self.turn = 1 - self.turn;
            let block = self.sound.blocks.get(index).and_then(|s| s.load_full());
            if block.is_none() {
                self.sound.misses.fetch_add(1, Ordering::Relaxed);
            }
            self.held[slot] = Some((index, block));
            slot
        });
        let block = self.held[at].as_ref()?.1.as_ref()?;
        block
            .samples
            .get((frame % BLOCK_FRAMES) * 2 + side)
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(len: usize, value: i16) -> Vec<i16> {
        (0..len)
            .flat_map(|i| [value.wrapping_add(i as i16), 5])
            .collect()
    }

    #[test]
    fn a_block_in_place_reads_its_samples() {
        let sound = StreamedSound::new(BLOCK_FRAMES + 10);
        sound.insert(1, block(10, 100));
        let mut cursor = sound.cursor();
        assert_eq!(cursor.sample(BLOCK_FRAMES + 3, 0), Some(103));
        assert_eq!(cursor.sample(BLOCK_FRAMES + 3, 1), Some(5));
        assert_eq!(sound.misses(), 0);
    }

    #[test]
    fn a_missing_block_is_silence_and_one_miss_per_look() {
        let sound = StreamedSound::new(BLOCK_FRAMES * 2);
        let mut cursor = sound.cursor();
        assert_eq!(cursor.sample(5, 0), None);
        assert_eq!(cursor.sample(6, 1), None);
        // Held: the same block is looked at once.
        assert_eq!(sound.misses(), 1);
        assert_eq!(cursor.sample(BLOCK_FRAMES + 1, 0), None);
        assert_eq!(sound.misses(), 2);
    }

    #[test]
    fn an_evicted_block_is_freed_only_when_reaped_and_let_go() {
        let sound = StreamedSound::new(BLOCK_FRAMES);
        sound.insert(0, block(BLOCK_FRAMES, 1));
        assert_eq!(sound.bytes(), BLOCK_FRAMES * 4);
        let mut cursor = sound.cursor();
        assert!(cursor.sample(0, 0).is_some());
        sound.evict(0);
        assert_eq!(sound.bytes(), 0);
        sound.reap();
        // The cursor still holds it.
        assert_eq!(sound.retired.lock().unwrap().len(), 1);
        assert_eq!(cursor.sample(1, 0), Some(2));
        drop(cursor);
        sound.reap();
        assert!(sound.retired.lock().unwrap().is_empty());
    }

    #[test]
    fn the_first_seconds_and_the_last_are_pinned() {
        let sound = StreamedSound::new(BLOCK_FRAMES * 10 + 100);
        let pinned: Vec<usize> = (0..sound.block_count())
            .filter(|i| sound.is_pinned(*i))
            .collect();
        assert_eq!(pinned, vec![0, 1, 9, 10]);
        let short = StreamedSound::new(BLOCK_FRAMES * 2);
        assert!((0..2).all(|i| short.is_pinned(i)));
        assert_eq!(sound.block_len(10), 100);
    }

    #[test]
    fn what_a_voice_reads_is_taken_once() {
        let sound = StreamedSound::new(BLOCK_FRAMES * 4);
        sound.want(3, BLOCK_FRAMES * 2 + 5, Heading::Forward);
        assert_eq!(
            sound.take_wanted(),
            vec![Reading {
                block: 2,
                heading: Heading::Forward
            }]
        );
        assert!(sound.take_wanted().is_empty());
    }

    #[test]
    fn voices_in_different_slots_are_both_taken() {
        let sound = StreamedSound::new(BLOCK_FRAMES * 4);
        sound.want(0, 5, Heading::Forward);
        sound.want(1, BLOCK_FRAMES * 3, Heading::Backward);
        assert_eq!(sound.take_wanted().len(), 2);
    }

    #[test]
    fn a_reading_needs_the_blocks_ahead_of_it() {
        let forward = Reading {
            block: 5,
            heading: Heading::Forward,
        };
        assert_eq!(forward.needs(), 4..=8);
        let back = Reading {
            block: 1,
            heading: Heading::Backward,
        };
        assert_eq!(back.needs(), 0..=2);
        assert!(forward.distance_to(6) < forward.distance_to(4));
    }
}
