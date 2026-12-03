//! The automatic update: look for a newer version and install it.
//!
//! Which backend runs is decided once at startup from package identity: a process running from an
//! MSIX package (the Microsoft Store build) is updated only by the Store, every other install by
//! the Tauri updater reading `latest.json` from GitHub Releases. A packaged process never builds
//! the Tauri updater plugin. The window only shows what these commands answer. Xhape drives
//! timecode on stage, so an install is refused while the transport plays.

mod github;
mod store;

use serde::{Serialize, Serializer};
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

use crate::transport_commands::{SharedOutput, is_playing};
pub use github::GithubUpdater;
pub use store::StoreUpdater;

/// The event that carries the progress of an install, `0.0..=1.0`.
const PROGRESS_EVENT: &str = "update://progress";

/// Who updates this installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    /// The Tauri updater, from GitHub Releases.
    Github,
    /// The Microsoft Store.
    Store,
    /// Nothing: the installation cannot update itself.
    None,
}

/// A newer version, as the window shows it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    pub version: String,
    /// The Store flags it as mandatory. Xhape only says so, it never installs on its own.
    pub mandatory: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("stop the transport before installing an update")]
    Playing,
    #[error("check for updates first")]
    NothingPending,
    #[error("the update was canceled")]
    Canceled,
    #[error("this installation cannot update itself")]
    Unavailable,
    #[error("{0}")]
    Message(String),
}

impl From<tauri_plugin_updater::Error> for UpdateError {
    fn from(err: tauri_plugin_updater::Error) -> Self {
        Self::Message(err.to_string())
    }
}

impl From<xhape_store::StoreError> for UpdateError {
    fn from(err: xhape_store::StoreError) -> Self {
        match err {
            xhape_store::StoreError::Canceled => Self::Canceled,
            xhape_store::StoreError::Unsupported => Self::Unavailable,
            other => Self::Message(other.to_string()),
        }
    }
}

impl Serialize for UpdateError {
    /// The window translates the codes; any other error is shown as the backend worded it.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Playing => serializer.serialize_str("updatePlaying"),
            Self::NothingPending => serializer.serialize_str("updateNothingPending"),
            Self::Canceled => serializer.serialize_str("updateCanceled"),
            Self::Unavailable => serializer.serialize_str("updateUnavailable"),
            Self::Message(message) => serializer.serialize_str(message),
        }
    }
}

/// One way of updating the app.
pub(crate) trait UpdateSource {
    fn channel(&self) -> UpdateChannel;
    /// Looks for a newer version. `None` means the app is up to date.
    async fn check(&self, app: &AppHandle) -> Result<Option<Available>, UpdateError>;
    /// Installs what [`UpdateSource::check`] found and restarts the app. Reports its progress on
    /// [`PROGRESS_EVENT`].
    async fn install(&self, app: &AppHandle, window: &WebviewWindow) -> Result<(), UpdateError>;
}

/// The backend of this installation; managed as Tauri state.
#[allow(dead_code)] // `None` is for installs that cannot update; nothing builds it yet.
pub enum Updater {
    Github(Box<GithubUpdater>),
    Store(StoreUpdater),
    None,
}

impl Updater {
    /// The Store build is the one with package identity; every other install uses GitHub.
    pub fn detect() -> Self {
        Self::for_identity(xhape_store::has_package_identity())
    }

    fn for_identity(packaged: bool) -> Self {
        if packaged {
            Self::Store(StoreUpdater::default())
        } else {
            Self::Github(Box::default())
        }
    }

    pub fn channel(&self) -> UpdateChannel {
        match self {
            Self::Github(source) => source.channel(),
            Self::Store(source) => source.channel(),
            Self::None => UpdateChannel::None,
        }
    }

    async fn check(&self, app: &AppHandle) -> Result<Option<Available>, UpdateError> {
        match self {
            Self::Github(source) => source.check(app).await,
            Self::Store(source) => source.check(app).await,
            Self::None => Err(UpdateError::Unavailable),
        }
    }

    async fn install(&self, app: &AppHandle, window: &WebviewWindow) -> Result<(), UpdateError> {
        match self {
            Self::Github(source) => source.install(app, window).await,
            Self::Store(source) => source.install(app, window).await,
            Self::None => Err(UpdateError::Unavailable),
        }
    }
}

/// Tells the window how far the install is, `0.0..=1.0`.
fn report_progress(app: &AppHandle, fraction: f64) {
    let _ = app.emit(PROGRESS_EVENT, fraction.clamp(0.0, 1.0));
}

/// How this installation updates, for the window to word itself.
#[tauri::command]
pub fn update_channel(updater: State<'_, Updater>) -> UpdateChannel {
    updater.channel()
}

/// Looks for a version newer than the running app. `None` means the app is up to date.
#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    updater: State<'_, Updater>,
) -> Result<Option<Available>, UpdateError> {
    updater.check(&app).await
}

/// Downloads what [`update_check`] found, installs it and restarts the app.
#[tauri::command]
pub async fn update_install(
    app: AppHandle,
    window: WebviewWindow,
    updater: State<'_, Updater>,
    output: State<'_, SharedOutput>,
) -> Result<(), UpdateError> {
    if is_playing(&output) {
        return Err(UpdateError::Playing);
    }
    updater.install(&app, &window).await
}

/// Opens the Xhape page of the Microsoft Store app.
#[tauri::command]
pub fn update_open_store(app: AppHandle) -> Result<(), UpdateError> {
    let url = format!(
        "ms-windows-store://pdp/?productid={}",
        xhape_store::STORE_PRODUCT_ID
    );
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|err| UpdateError::Message(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_picks_the_channel() {
        assert_eq!(Updater::for_identity(true).channel(), UpdateChannel::Store);
        assert_eq!(
            Updater::for_identity(false).channel(),
            UpdateChannel::Github
        );
        assert_eq!(Updater::None.channel(), UpdateChannel::None);
    }

    #[test]
    fn errors_serialize_as_the_codes_the_window_knows() {
        let code = |err: UpdateError| serde_json::to_string(&err).unwrap();
        assert_eq!(code(UpdateError::Playing), "\"updatePlaying\"");
        assert_eq!(
            code(UpdateError::NothingPending),
            "\"updateNothingPending\""
        );
        assert_eq!(code(UpdateError::Canceled), "\"updateCanceled\"");
        assert_eq!(code(UpdateError::Unavailable), "\"updateUnavailable\"");
        assert_eq!(code(UpdateError::Message("boom".into())), "\"boom\"");
    }

    #[test]
    fn store_errors_map_to_codes() {
        use xhape_store::StoreError;

        assert!(matches!(
            UpdateError::from(StoreError::Canceled),
            UpdateError::Canceled
        ));
        assert!(matches!(
            UpdateError::from(StoreError::Unsupported),
            UpdateError::Unavailable
        ));
        assert!(matches!(
            UpdateError::from(StoreError::Failed("OtherError".into())),
            UpdateError::Message(_)
        ));
    }

    #[test]
    fn the_channel_and_the_update_use_the_wire_names() {
        assert_eq!(
            serde_json::to_string(&UpdateChannel::Github).unwrap(),
            "\"github\""
        );
        assert_eq!(
            serde_json::to_string(&UpdateChannel::None).unwrap(),
            "\"none\""
        );
        let available = Available {
            version: "1.2.3".into(),
            mandatory: true,
        };
        assert_eq!(
            serde_json::to_string(&available).unwrap(),
            r#"{"version":"1.2.3","mandatory":true}"#
        );
    }
}
