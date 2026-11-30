//! The direct DXV path against FFmpeg's own decoder, on a clip given by `FLUX_DXV_CLIP`. Run with
//! `cargo test -p flux-video --test dxv_reference -- --ignored`.

use flux_video::{Decoding, VideoFile};

#[test]
#[ignore = "needs a DXV DXT1 clip in FLUX_DXV_CLIP"]
fn the_direct_path_should_match_ffmpeg_byte_for_byte() {
    let path = std::env::var("FLUX_DXV_CLIP").expect("FLUX_DXV_CLIP");
    let path = std::path::Path::new(&path);
    let mut reference = VideoFile::open(path).unwrap();
    let mut direct = VideoFile::open_accelerated(path).unwrap();
    assert_eq!(direct.decoding(), Decoding::Texture("dxt1"));
    for index in [0, 1, 50, 2, 3, 97, 10] {
        let want = reference.frame(index).unwrap();
        let got = direct.frame(index).unwrap();
        assert!(got.rgba.is_empty() && got.bc1.is_some());
        assert_eq!(got.rgba(), want.rgba, "frame {index}");
    }
}

#[test]
#[ignore = "needs a DXV DXT1 clip in FLUX_DXV_CLIP"]
fn time_both_paths() {
    let path = std::env::var("FLUX_DXV_CLIP").expect("FLUX_DXV_CLIP");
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
