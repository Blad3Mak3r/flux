//! First run after the rename from FLUX: copies the settings kept under the old application
//! identifier into the new app data folder.
//!
//! It runs first thing in `run`, before the graphics preferences are read and before Tauri exists,
//! so it computes the folders the way Tauri does (the system's data folder plus the identifier).
//! Nothing is moved or deleted, and a file that already exists in the new folder is never touched.
//! What is left behind on purpose: `recovery` (transient autosaves), `generated-voice` (audio the
//! projects can regenerate), `Snapshots`/`Recordings` (large user media) and the cache folders.
//! A failure is reported, never raised: the app must start whatever happens here.

use std::fs;
use std::io;
use std::path::Path;

use crate::graphics::IDENTIFIER;

const OLD_IDENTIFIER: &str = "com.fluxtimecode.app";
/// Written in the new folder once the copy is done, so it happens once.
const MARKER: &str = "migrated-from-flux";
/// The settings files of the app data folder.
const FILES: &[&str] = &[
    "recent.json",
    "preferences.json",
    "vj-presets.json",
    "vj-layout.json",
    "graphics.json",
    "control.json",
];
/// The small folders of the app data folder.
const FOLDERS: &[&str] = &["vj-templates"];

/// The value of the environment variable `name`, or else of its old FLUX name `old`.
pub fn env(name: &str, old: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).or_else(|| std::env::var_os(old))
}

/// What a migration did, for the log (which does not exist yet when it runs).
#[derive(Debug, Default)]
pub struct Outcome {
    pub copied: Vec<String>,
    pub warnings: Vec<String>,
}

impl Outcome {
    pub fn log(&self) {
        if !self.copied.is_empty() {
            log::info!("migrated settings from FLUX: {}", self.copied.join(", "));
        }
        for warning in &self.warnings {
            log::warn!("{warning}");
        }
    }
}

/// Migrates the settings of the old identifier, if there are any and it was not done yet.
pub fn run() -> Outcome {
    match dirs::data_dir() {
        Some(base) => migrate(&base.join(OLD_IDENTIFIER), &base.join(IDENTIFIER)),
        None => Outcome::default(),
    }
}

fn migrate(old: &Path, new: &Path) -> Outcome {
    let mut outcome = Outcome::default();
    if !old.is_dir() || new.join(MARKER).exists() {
        return outcome;
    }
    if let Err(err) = fs::create_dir_all(new) {
        outcome
            .warnings
            .push(format!("cannot create {}: {err}", new.display()));
        return outcome;
    }
    for name in FILES.iter().chain(FOLDERS) {
        match copy_missing(&old.join(name), &new.join(name)) {
            Ok(true) => outcome.copied.push((*name).to_owned()),
            Ok(false) => {}
            Err(err) => outcome
                .warnings
                .push(format!("cannot migrate {name} from FLUX: {err}")),
        }
    }
    // Without the marker a failed copy is tried again next time, which is safe: nothing is overwritten.
    if outcome.warnings.is_empty()
        && let Err(err) = fs::write(new.join(MARKER), "")
    {
        outcome
            .warnings
            .push(format!("cannot write the migration marker: {err}"));
    }
    outcome
}

/// Copies `from` (a file or a folder) to `to`, skipping what `to` already has. Whether anything was
/// copied.
fn copy_missing(from: &Path, to: &Path) -> io::Result<bool> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        let mut any = false;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            any |= copy_missing(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(any)
    } else if from.is_file() && !to.exists() {
        fs::copy(from, to)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn migrate_should_copy_missing_files_without_overwriting_and_run_once() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = (root.path().join("old"), root.path().join("new"));
        write(&old.join("recent.json"), "old recents");
        write(&old.join("preferences.json"), "old prefs");
        write(&old.join("vj-templates/a/t.json"), "template");
        write(&old.join("recovery/x.json"), "autosave");
        write(&new.join("preferences.json"), "new prefs");

        let first = migrate(&old, &new);
        assert!(first.warnings.is_empty());
        assert_eq!(
            fs::read_to_string(new.join("recent.json")).unwrap(),
            "old recents"
        );
        assert_eq!(
            fs::read_to_string(new.join("preferences.json")).unwrap(),
            "new prefs"
        );
        assert_eq!(
            fs::read_to_string(new.join("vj-templates/a/t.json")).unwrap(),
            "template"
        );
        assert!(!new.join("recovery").exists());
        assert!(new.join(MARKER).exists());
        assert!(old.join("recent.json").exists());

        write(&old.join("control.json"), "late");
        let second = migrate(&old, &new);
        assert!(second.copied.is_empty());
        assert!(!new.join("control.json").exists());
    }

    #[test]
    fn migrate_should_do_nothing_without_an_old_folder() {
        let root = tempfile::tempdir().unwrap();
        let new = root.path().join("new");
        let outcome = migrate(&root.path().join("old"), &new);
        assert!(outcome.copied.is_empty() && outcome.warnings.is_empty());
        assert!(!new.exists());
    }
}
