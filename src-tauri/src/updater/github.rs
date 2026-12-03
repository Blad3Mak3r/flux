//! The Tauri updater: the release is read from the `latest.json` the release workflow uploads to
//! GitHub Releases (the endpoint and the signing key are in `tauri.conf.json`). An install
//! downloads it, verifies its signature and restarts the app.

use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_updater::{Update, UpdaterExt};

use super::{Available, UpdateChannel, UpdateError, UpdateSource, report_progress};

/// Holds the release found by `check`, waiting for `install`.
#[derive(Default)]
pub struct GithubUpdater(Mutex<Option<Update>>);

impl UpdateSource for GithubUpdater {
    fn channel(&self) -> UpdateChannel {
        UpdateChannel::Github
    }

    async fn check(&self, app: &AppHandle) -> Result<Option<Available>, UpdateError> {
        let found = match app.updater()?.check().await {
            Ok(found) => found,
            Err(err) => {
                log::warn!("update check failed: {err}");
                return Err(err.into());
            }
        };
        let version = found.as_ref().map(|update| update.version.clone());
        match &version {
            Some(version) => log::info!("update {version} is available"),
            None => log::info!("the app is up to date"),
        }
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = found;
        Ok(version.map(|version| Available {
            version,
            mandatory: false,
        }))
    }

    async fn install(&self, app: &AppHandle, _window: &WebviewWindow) -> Result<(), UpdateError> {
        // Taken out so the lock is not held while downloading.
        let update = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .ok_or(UpdateError::NothingPending)?;
        log::info!("installing update {}", update.version);
        let mut downloaded = 0u64;
        let progress = |chunk: usize, total: Option<u64>| {
            downloaded += chunk as u64;
            if let Some(total) = total.filter(|total| *total > 0) {
                report_progress(app, downloaded as f64 / total as f64);
            }
        };
        if let Err(err) = update.download_and_install(progress, || {}).await {
            log::warn!("update could not be installed: {err}");
            return Err(err.into());
        }
        log::info!("update installed, restarting");
        app.restart()
    }
}
