//! The direct DXV path against FFmpeg's own decoder, on a clip given by `XHAPE_DXV_CLIP`. Run with
//! `cargo test -p xhape-video --test dxv_reference -- --ignored`.

use xhape_video::{Decoding, VideoFile};

/// Frames to compare: a few spread over the clip, in an order that seeks back and forth.
fn picks(frames: u64) -> Vec<u64> {
    [0, 1, frames / 2, 2, 3, frames.saturating_sub(3), 10]
        .into_iter()
        .filter(|index| *index < frames)
        .collect()
}

#[test]
#[ignore = "needs a DXV DXT1 or DXT5 clip in XHAPE_DXV_CLIP"]
fn the_direct_path_should_match_ffmpeg_byte_for_byte() {
    let path = std::env::var("XHAPE_DXV_CLIP").expect("XHAPE_DXV_CLIP");
    let path = std::path::Path::new(&path);
    let mut reference = VideoFile::open(path).unwrap();
    let mut direct = VideoFile::open_accelerated(path).unwrap();
    assert!(
        matches!(direct.decoding(), Decoding::Texture("dxt1" | "dxt5")),
        "{:?}",
        direct.decoding()
    );
    eprintln!("{:?}", direct.decoding());
    let frames = direct.info().frames;
    for index in picks(frames).into_iter().chain(0..frames.min(200)) {
        let want = reference.frame(index).unwrap();
        let got = direct.frame(index).unwrap();
        assert!(got.rgba.is_empty() && got.texture.is_some());
        assert_eq!(got.rgba(), want.rgba, "frame {index}");
    }
}

#[test]
#[ignore = "needs a DXV DXT1 or DXT5 clip in XHAPE_DXV_CLIP"]
fn time_both_paths() {
    let path = std::env::var("XHAPE_DXV_CLIP").expect("XHAPE_DXV_CLIP");
    let path = std::path::Path::new(&path);
    for accelerated in [false, true] {
        let mut file = if accelerated {
            VideoFile::open_accelerated(path).unwrap()
        } else {
            VideoFile::open(path).unwrap()
        };
        let frames = file.info().frames;
        let start = std::time::Instant::now();
        for index in 0..frames {
            file.frame(index).unwrap();
        }
        let each = start.elapsed() / frames as u32;
        eprintln!("accelerated {accelerated}: {each:?} a frame over {frames}");
    }
}
