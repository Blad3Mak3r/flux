//! Reads the sound of the `tone` fixtures: one second of a 440 Hz sine, AAC at 44.1 kHz in MP4
//! and Opus at 48 kHz in WebM, beside a grey picture.

use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn audio_wav_should_give_the_sound_the_mixer_can_play() {
    for name in ["tone.mp4", "tone.webm"] {
        let wav = xhape_video::audio_wav(&fixture(name)).unwrap().unwrap();
        let decoded = xhape_audio::decode(wav, Some("wav")).unwrap();
        let seconds = decoded.duration_seconds();
        assert!((0.95..1.1).contains(&seconds), "{name}: {seconds} s");
        let loudest = decoded
            .samples
            .iter()
            .map(|s| s.unsigned_abs())
            .max()
            .unwrap();
        assert!(loudest > 1000, "{name}: peak {loudest}");
    }
}

#[test]
fn audio_wav_should_say_when_a_video_has_no_sound() {
    assert!(
        xhape_video::audio_wav(&fixture("gray25.mp4"))
            .unwrap()
            .is_none()
    );
}

/// Reads `count` frames of `name` from `from` with the reader, in one go.
fn read(name: &str, from: u64, count: usize) -> Vec<i16> {
    let mut reader = xhape_video::AudioReader::open(&fixture(name))
        .unwrap()
        .unwrap();
    reader.read(from, count).unwrap()
}

#[test]
fn audio_reader_should_give_the_sound_audio_wav_gives_after_a_seek() {
    // `audio_wav` keeps a codec's priming (AAC) and resamples with another filter, and WebM stamps
    // its audio in milliseconds: the reader follows the file's own timestamps, so the two sit a
    // little apart. The same tone, within a filter's error, at the best offset found is the test.
    for name in ["tone.webm", "tone.mp4"] {
        let wav = xhape_video::audio_wav(&fixture(name)).unwrap().unwrap();
        let whole = xhape_audio::decode(wav, Some("wav")).unwrap();
        let (from, count) = (20_000usize, 1_000usize);
        let got = read(name, from as u64, count);
        assert_eq!(got.len(), count * 2);
        let loudest = got.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(loudest > 1000, "{name}: peak {loudest}");
        let error = |shift: i64| {
            (0..count)
                .map(|i| {
                    let at = (from as i64 + i as i64 + shift) as usize * 2;
                    (i32::from(got[i * 2]) - i32::from(whole.samples[at])).abs()
                })
                .max()
                .unwrap()
        };
        let (shift, best) = (-1_200..=1_200)
            .map(|shift| (shift, error(shift)))
            .min_by_key(|(_, error)| *error)
            .unwrap();
        assert!(best <= 600, "{name}: off by {best} at {shift}");
    }
}

#[test]
fn audio_reader_should_give_the_same_frames_after_a_seek_as_reading_through() {
    let mut through = xhape_video::AudioReader::open(&fixture("tone.mp4"))
        .unwrap()
        .unwrap();
    let all = through.read(0, 30_000).unwrap();
    let seek = read("tone.mp4", 20_000, 1_000);
    assert_eq!(&all[40_000..42_000], &seek[..]);
}

#[test]
fn audio_reader_should_join_consecutive_reads_without_a_gap() {
    for name in ["tone.webm", "tone.mp4"] {
        let mut reader = xhape_video::AudioReader::open(&fixture(name))
            .unwrap()
            .unwrap();
        let whole = reader.read(0, 30_000).unwrap();
        let mut reader = xhape_video::AudioReader::open(&fixture(name))
            .unwrap()
            .unwrap();
        let mut parts = reader.read(0, 10_000).unwrap();
        parts.extend(reader.read(10_000, 10_000).unwrap());
        parts.extend(reader.read(20_000, 10_000).unwrap());
        assert_eq!(whole, parts, "{name}");
    }
}

#[test]
fn audio_reader_should_know_its_length_and_be_silent_past_the_end() {
    for name in ["tone.webm", "tone.mp4"] {
        let mut reader = xhape_video::AudioReader::open(&fixture(name))
            .unwrap()
            .unwrap();
        let frames = reader.frames();
        assert!((46_000..52_000).contains(&frames), "{name}: {frames}");
        let tail = reader.read(frames + 10_000, 500).unwrap();
        assert!(tail.iter().all(|s| *s == 0), "{name}");
    }
}

#[test]
fn audio_reader_should_say_when_a_video_has_no_sound() {
    assert!(
        xhape_video::AudioReader::open(&fixture("gray25.mp4"))
            .unwrap()
            .is_none()
    );
}
