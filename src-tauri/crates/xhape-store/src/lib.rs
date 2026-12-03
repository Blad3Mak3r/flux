//! The Microsoft Store side of Xhape: whether this process runs from an MSIX package, the Store's
//! updates and where a packaged app's data folder really is.
//!
//! Everything compiles on every platform. Outside Windows no process has package identity and the
//! Store calls answer [`StoreError::Unsupported`], so callers need no `cfg`. The calls are blocking:
//! run them on a worker thread.

use std::path::{Path, PathBuf};

/// The product id of Xhape in Partner Center, for `ms-windows-store://pdp/?productid=`.
pub const STORE_PRODUCT_ID: &str = "9NLR6P4MWB2S";

#[cfg(windows)]
mod windows_impl;
#[cfg(windows)]
use windows_impl as sys;

#[cfg(not(windows))]
mod sys {
    use super::{Found, StoreError};

    pub fn has_package_identity() -> bool {
        false
    }

    pub fn package_family_name() -> Option<String> {
        None
    }

    pub fn check() -> Result<Option<Found>, StoreError> {
        Err(StoreError::Unsupported)
    }

    pub fn install(
        _hwnd: isize,
        _progress: impl Fn(f64) + Send + 'static,
    ) -> Result<(), StoreError> {
        Err(StoreError::Unsupported)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the Microsoft Store is not available here")]
    Unsupported,
    /// The user dismissed the Store's own confirmation.
    #[error("the update was canceled")]
    Canceled,
    /// The Store finished in a state that is not success; carries the state's name.
    #[error("the Microsoft Store could not install the update ({0})")]
    Failed(String),
    /// A call into Windows failed.
    #[error("{0}")]
    Api(String),
}

/// An update the Store offers.
#[derive(Clone)]
pub struct Found {
    /// The newest package version offered, as `Major.Minor.Build`.
    pub version: String,
    /// The Store flags the update as mandatory. Windows does not enforce it.
    pub mandatory: bool,
}

/// Whether this process runs from an installed MSIX package.
pub fn has_package_identity() -> bool {
    sys::has_package_identity()
}

/// The family name of the running package, `None` when the process has no package identity.
pub fn package_family_name() -> Option<String> {
    sys::package_family_name()
}

/// Asks the Store for updates of this app. `None` means there is none.
pub fn check() -> Result<Option<Found>, StoreError> {
    sys::check()
}

/// Downloads and installs what the Store offers now (what [`check`] found, unless a newer one came
/// out since). The Store shows its own confirmation, owned by
/// the window `hwnd`. Windows closes the app to replace the package and relaunches it afterwards.
/// `progress` receives `0.0..=1.0`.
pub fn install(hwnd: isize, progress: impl Fn(f64) + Send + 'static) -> Result<(), StoreError> {
    sys::install(hwnd, progress)
}

/// Package versions are `Major.Minor.Build.Revision` and the Store requires the revision to be 0,
/// so it is not shown.
fn format_version([major, minor, build, _]: [u16; 4]) -> String {
    format!("{major}.{minor}.{build}")
}

/// The highest of `versions`, formatted for display.
#[cfg_attr(not(windows), allow(dead_code))]
fn highest_version(versions: impl IntoIterator<Item = [u16; 4]>) -> Option<String> {
    versions.into_iter().max().map(format_version)
}

/// Mirror of `StorePackageUpdateState`, so its mapping can be tested without Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum UpdateState {
    Pending,
    Downloading,
    Deploying,
    Completed,
    Canceled,
    OtherError,
    ErrorLowBattery,
    ErrorWiFiRecommended,
    ErrorWiFiRequired,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl UpdateState {
    /// The state for the raw value of the Windows enum; an unknown value counts as an error.
    fn from_raw(raw: i32) -> Self {
        match raw {
            0 => Self::Pending,
            1 => Self::Downloading,
            2 => Self::Deploying,
            3 => Self::Completed,
            4 => Self::Canceled,
            6 => Self::ErrorLowBattery,
            7 => Self::ErrorWiFiRecommended,
            8 => Self::ErrorWiFiRequired,
            _ => Self::OtherError,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Downloading => "Downloading",
            Self::Deploying => "Deploying",
            Self::Completed => "Completed",
            Self::Canceled => "Canceled",
            Self::OtherError => "OtherError",
            Self::ErrorLowBattery => "ErrorLowBattery",
            Self::ErrorWiFiRecommended => "ErrorWiFiRecommended",
            Self::ErrorWiFiRequired => "ErrorWiFiRequired",
        }
    }

    /// What the end state of an install means: only `Completed` is success.
    fn outcome(self) -> Result<(), StoreError> {
        match self {
            Self::Completed => Ok(()),
            Self::Canceled => Err(StoreError::Canceled),
            other => Err(StoreError::Failed(other.name().to_string())),
        }
    }
}

/// Where `path` really is on disk for a packaged app. Windows shows the app `%APPDATA%\x` and
/// `%LOCALAPPDATA%\x`, but writes them under the package's `LocalCache`, which Explorer, outside
/// the package, does not see. `package_root` is `%LOCALAPPDATA%\Packages\<family name>`. `None`
/// when `path` is in neither folder.
fn redirected(path: &Path, roaming: &Path, local: &Path, package_root: &Path) -> Option<PathBuf> {
    let cache = package_root.join("LocalCache");
    if let Ok(rest) = path.strip_prefix(roaming) {
        Some(cache.join("Roaming").join(rest))
    } else {
        let rest = path.strip_prefix(local).ok()?;
        Some(cache.join("Local").join(rest))
    }
}

/// The path to show the user for `path`: the real one inside the package's folder when the app is
/// packaged and the redirected file or folder exists, `path` itself otherwise.
pub fn real_path(path: &Path) -> PathBuf {
    let (Some(family), Some(roaming), Some(local)) = (
        package_family_name(),
        std::env::var_os("APPDATA"),
        std::env::var_os("LOCALAPPDATA"),
    ) else {
        return path.to_path_buf();
    };
    let root = Path::new(&local).join("Packages").join(family);
    redirected(path, Path::new(&roaming), Path::new(&local), &root)
        .filter(|real| real.exists())
        .unwrap_or_else(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_drops_the_revision() {
        assert_eq!(format_version([1, 2, 3, 0]), "1.2.3");
        assert_eq!(format_version([0, 10, 0, 7]), "0.10.0");
    }

    #[test]
    fn highest_version_compares_numerically() {
        let versions = [[0, 9, 0, 0], [0, 10, 0, 0], [0, 2, 5, 0]];
        assert_eq!(highest_version(versions).as_deref(), Some("0.10.0"));
        assert_eq!(highest_version([]), None);
    }

    #[test]
    fn only_completed_is_success() {
        assert!(UpdateState::Completed.outcome().is_ok());
        assert!(matches!(
            UpdateState::Canceled.outcome(),
            Err(StoreError::Canceled)
        ));
        assert!(matches!(
            UpdateState::ErrorLowBattery.outcome(),
            Err(StoreError::Failed(name)) if name == "ErrorLowBattery"
        ));
        assert!(matches!(
            UpdateState::Downloading.outcome(),
            Err(StoreError::Failed(name)) if name == "Downloading"
        ));
    }

    #[test]
    fn raw_states_map_and_unknown_is_an_error() {
        assert_eq!(UpdateState::from_raw(3), UpdateState::Completed);
        assert_eq!(UpdateState::from_raw(4), UpdateState::Canceled);
        assert_eq!(UpdateState::from_raw(8), UpdateState::ErrorWiFiRequired);
        assert_eq!(UpdateState::from_raw(5), UpdateState::OtherError);
        assert_eq!(UpdateState::from_raw(99), UpdateState::OtherError);
    }

    #[test]
    fn roaming_and_local_move_into_the_package_cache() {
        let roaming = Path::new("/u/AppData/Roaming");
        let local = Path::new("/u/AppData/Local");
        let root = Path::new("/u/AppData/Local/Packages/BladeMaker.Xhape_abc");
        assert_eq!(
            redirected(
                &roaming.join("app.xhape.desktop/logs"),
                roaming,
                local,
                root
            ),
            Some(root.join("LocalCache/Roaming/app.xhape.desktop/logs"))
        );
        assert_eq!(
            redirected(&local.join("app.xhape.desktop"), roaming, local, root),
            Some(root.join("LocalCache/Local/app.xhape.desktop"))
        );
    }

    #[test]
    fn other_folders_are_not_redirected() {
        let roaming = Path::new("/u/AppData/Roaming");
        let local = Path::new("/u/AppData/Local");
        let root = Path::new("/u/AppData/Local/Packages/X");
        assert_eq!(
            redirected(Path::new("/u/Videos"), roaming, local, root),
            None
        );
    }

    #[test]
    fn outside_a_package_the_path_is_unchanged() {
        let path = Path::new("/some/folder");
        assert_eq!(real_path(path), path);
    }
}
