//! The Windows calls: package identity, the Store's update list and its install.

use std::ffi::c_void;

use windows::Services::Store::{StoreContext, StorePackageUpdate, StorePackageUpdateStatus};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HWND};
use windows::Win32::Storage::Packaging::Appx::{
    GetCurrentPackageFamilyName, GetCurrentPackageFullName,
};
use windows::Win32::System::Recovery::{
    REGISTER_APPLICATION_RESTART_FLAGS, RegisterApplicationRestart,
};
use windows::Win32::UI::Shell::IInitializeWithWindow;
use windows::core::{Interface, PCWSTR, PWSTR};
use windows_collections::IVectorView;
use windows_future::AsyncOperationProgressHandler;

use super::{Found, StoreError, UpdateState, highest_version};

fn api(err: windows::core::Error) -> StoreError {
    StoreError::Api(err.message())
}

/// With no buffer, the call answers "insufficient buffer" inside a package and "no package"
/// outside one.
pub fn has_package_identity() -> bool {
    let mut length = 0u32;
    // SAFETY: `length` is a valid out-pointer and no buffer is passed.
    let status = unsafe { GetCurrentPackageFullName(&mut length, None) };
    status == ERROR_INSUFFICIENT_BUFFER || status == ERROR_SUCCESS
}

pub fn package_family_name() -> Option<String> {
    let mut length = 0u32;
    // SAFETY: as above, to learn the length.
    let status = unsafe { GetCurrentPackageFamilyName(&mut length, None) };
    if status != ERROR_INSUFFICIENT_BUFFER {
        return None;
    }
    let mut buffer = vec![0u16; length as usize];
    // SAFETY: `buffer` holds `length` UTF-16 units, as the first call asked for.
    let status =
        unsafe { GetCurrentPackageFamilyName(&mut length, Some(PWSTR(buffer.as_mut_ptr()))) };
    if status != ERROR_SUCCESS {
        return None;
    }
    // `length` counts the terminating NUL.
    let text = buffer.get(..(length as usize).saturating_sub(1))?;
    Some(String::from_utf16_lossy(text))
}

/// What the Store offers this app now.
fn updates(context: &StoreContext) -> Result<IVectorView<StorePackageUpdate>, StoreError> {
    context
        .GetAppAndOptionalStorePackageUpdatesAsync()
        .and_then(|operation| operation.join())
        .map_err(api)
}

pub fn check() -> Result<Option<Found>, StoreError> {
    let context = StoreContext::GetDefault().map_err(api)?;
    let list = updates(&context)?;
    let mut versions = Vec::new();
    let mut mandatory = false;
    for update in &list {
        let version = update
            .Package()
            .and_then(|package| package.Id())
            .and_then(|id| id.Version())
            .map_err(api)?;
        versions.push([
            version.Major,
            version.Minor,
            version.Build,
            version.Revision,
        ]);
        mandatory |= update.Mandatory().map_err(api)?;
    }
    Ok(highest_version(versions).map(|version| Found { version, mandatory }))
}

pub fn install(hwnd: isize, progress: impl Fn(f64) + Send + 'static) -> Result<(), StoreError> {
    let context = StoreContext::GetDefault().map_err(api)?;
    // A Win32 process has no CoreWindow: without an owner window the Store's dialog fails.
    let owner: IInitializeWithWindow = context.cast().map_err(api)?;
    // SAFETY: `hwnd` is the handle of a live window of this process.
    unsafe { owner.Initialize(HWND(hwnd as *mut c_void)) }.map_err(api)?;
    // Asked again, not kept from `check`: the Store's objects stay on the thread that got them.
    let list = updates(&context)?;
    if list.Size().map_err(api)? == 0 {
        return Err(StoreError::Failed("NoUpdate".to_string()));
    }
    // So that Windows starts Xhape again after it closes it to replace the package.
    // SAFETY: a null command line and no flags are valid.
    unsafe { RegisterApplicationRestart(PCWSTR::null(), REGISTER_APPLICATION_RESTART_FLAGS(0)) }
        .map_err(api)?;
    let operation = context
        .RequestDownloadAndInstallStorePackageUpdatesAsync(&list)
        .map_err(api)?;
    operation
        .SetProgress(&AsyncOperationProgressHandler::new(
            move |_, status: windows::core::Ref<StorePackageUpdateStatus>| {
                if let Some(status) = status.as_ref() {
                    progress(status.TotalDownloadProgress.clamp(0.0, 1.0));
                }
                Ok(())
            },
        ))
        .map_err(api)?;
    let result = operation.join().map_err(api)?;
    UpdateState::from_raw(result.OverallState().map_err(api)?.0).outcome()
}
