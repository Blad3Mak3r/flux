//! Test helpers shared by the tests of the media modules.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::*;
use crate::test_util::write_file;
use crate::{FrameRate, Session};

/// A saved show in `dir/show/show.xhape` with a linked song and a linked video in `dir/media`.
pub fn linked_show(dir: &TempDir) -> (Session, Project, PathBuf) {
    let song = write_file(&dir.path().join("media"), "song.wav", b"song");
    let clip = write_file(&dir.path().join("media"), "Clip.mp4", b"clip");
    let mut session = Session::default();
    let mut project = session.new_project("Show", FrameRate::Fps25);
    project.assets.push(session.import_audio(&song).unwrap());
    session.update(project.clone()).unwrap();
    let state = session.import_video(&clip, 0).unwrap();
    let xhape_file = dir.path().join("show").join("show.xhape");
    fs::create_dir_all(xhape_file.parent().unwrap()).unwrap();
    let saved = session.save(&state.project, &xhape_file).unwrap();
    (session, saved, xhape_file)
}

pub fn entries_of(xhape_file: &Path) -> Vec<String> {
    let zip = zip::ZipArchive::new(fs::File::open(xhape_file).unwrap()).unwrap();
    zip.file_names().flatten().map(|n| n.into_owned()).collect()
}
