//! The Microsoft Store: the Store finds, downloads and installs the update (it shows its own
//! confirmation) and Windows relaunches Xhape afterwards. Every call into Windows is in
//! `xhape-store`; this only runs it off the async runtime's threads and reports.

use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, WebviewWindow};
use xhape_store::Found;

use super::{Available, UpdateChannel, UpdateError, UpdateSource, report_progress};

/// Holds the update the Store offered, waiting for `install`.
#[derive(Default)]
pub struct StoreUpdater(Mutex<Option<Found>>);

/// The handle of the window that owns the Store's dialog.
#[cfg(windows)]
fn owner_handle(window: &WebviewWindow) -> Result<isize, UpdateError> {
    window
        .hwnd()
        .map(|hwnd| hwnd.0 as isize)
        .map_err(|err| UpdateError::Message(err.to_string()))
}

/// The Store channel exists only on Windows.
#[cfg(not(windows))]
fn owner_handle(_window: &WebviewWindow) -> Result<isize, UpdateError> {
    Err(UpdateError::Unavailable)
}

fn worker_failed(err: tauri::Error) -> UpdateError {
    UpdateError::Message(err.to_string())
}

impl UpdateSource for StoreUpdater {
    fn channel(&self) -> UpdateChannel {
        UpdateChannel::Store
    }

    async fn check(&self, _app: &AppHandle) -> Result<Option<Available>, UpdateError> {
        let found = tauri::async_runtime::spawn_blocking(xhape_store::check)
            .await
            .map_err(worker_failed)?;
        let found = match found {
            Ok(found) => found,
            Err(err) => {
                log::warn!("store update check failed: {err}");
                return Err(err.into());
            }
        };
        let available = found.as_ref().map(|found| Available {
            version: found.version.clone(),
            mandatory: found.mandatory,
        });
        match &available {
            Some(available) => log::info!(
                "store update {} is available (mandatory: {})",
                available.version,
                available.mandatory
            ),
            None => log::info!("the app is up to date"),
        }
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = found;
        Ok(available)
    }

    async fn install(&self, app: &AppHandle, window: &WebviewWindow) -> Result<(), UpdateError> {
        // Only looked at, not taken: a dismissed Store dialog leaves the update there to try again.
        let found = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or(UpdateError::NothingPending)?;
        let hwnd = owner_handle(window)?;
        log::info!("installing store update {}", found.version);
        let events = app.clone();
        let installed = tauri::async_runtime::spawn_blocking(move || {
            xhape_store::install(hwnd, move |fraction| {
                report_progress(&events, fraction);
            })
        })
        .await
        .map_err(worker_failed)?;
        if let Err(err) = installed {
            log::warn!("store update was not installed: {err}");
            return Err(err.into());
        }
        // Windows normally closes the app itself before replacing the package.
        log::info!("store update installed, restarting");
        app.restart()
    }
}
