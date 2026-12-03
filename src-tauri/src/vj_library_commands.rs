use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Manager};
use xhape_project::vj_library::{LibraryKind, LibraryOp, LibraryView, VjLibrary};
use xhape_project::{ProjectError, Result, VideoAsset};

use crate::video_commands::{VideoThumbs, hover_thumbs};

static STORE: Mutex<()> = Mutex::new(());
static EDITING: Mutex<()> = Mutex::new(());

fn file(app: &AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|err| ProjectError::Io(io::Error::other(err)))?
        .join("vj-media-library.json"))
}

fn read(path: &Path) -> Result<VjLibrary> {
    let bytes = {
        let _guard = STORE.lock().unwrap_or_else(PoisonError::into_inner);
        fs::read(path)
    };
    match bytes {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(VjLibrary::default()),
        Err(err) => Err(err.into()),
    }
}

fn save(path: &Path, library: &VjLibrary) -> Result<()> {
    let bytes = serde_json::to_vec(library)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("tmp");
    fs::write(&temp, bytes)?;
    let _guard = STORE.lock().unwrap_or_else(PoisonError::into_inner);
    fs::rename(temp, path)?;
    Ok(())
}

#[tauri::command]
pub async fn vj_media_library(
    app: AppHandle,
    op: LibraryOp,
    query: String,
    kind: LibraryKind,
    favorites: bool,
    scope: Option<PathBuf>,
    legacy: Option<Vec<VideoAsset>>,
) -> Result<LibraryView> {
    let path = file(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let library = if matches!(op, LibraryOp::List) && legacy.is_none() {
            read(&path)?
        } else {
            // Serialize changes to avoid lost updates, while reads can serve the previous scan.
            let _editing = EDITING.lock().unwrap_or_else(PoisonError::into_inner);
            let mut library = read(&path)?;
            let migrated = legacy.is_some_and(|videos| library.migrate(&videos));
            if library.change(op)? || migrated {
                save(&path, &library)?;
            }
            library
        };
        Ok(library.view(&query, kind, favorites, scope.as_deref()))
    })
    .await
    .map_err(|err| ProjectError::Io(io::Error::other(err)))?
}

#[tauri::command]
pub async fn vj_library_hover(app: AppHandle, path: PathBuf, moving: bool) -> Result<VideoThumbs> {
    let store = file(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        if !read(&store)?.contains(&path) {
            return Err(ProjectError::Invalid("media is not in the library".into()));
        }
        hover_thumbs(&path, moving)
    })
    .await
    .map_err(|err| ProjectError::Io(io::Error::other(err)))?
}
