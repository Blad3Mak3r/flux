//! The original tempos of linked VJ media, shared between projects on this computer.
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};
use tauri::{AppHandle, Manager};
use xhape_project::{Project, ProjectError, ProjectState, Result, Session, VideoAsset};

static LIBRARY: Mutex<()> = Mutex::new(());
pub(crate) type Tempos = BTreeMap<String, f64>;

fn file(app: &AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| ProjectError::Invalid(format!("there is no app data folder: {e}")))?
        .join("vj-media-tempos.json"))
}

fn key(path: &str) -> Option<String> {
    let canonical = fs::canonicalize(path).ok()?;
    let name = canonical.to_string_lossy().into_owned();
    #[cfg(windows)]
    let name = name.to_lowercase();
    Some(name)
}

fn read(path: &Path) -> Result<Tempos> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Tempos::new()),
        Err(err) => Err(err.into()),
    }
}

fn save(path: &Path, tempos: &Tempos) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    let tmp = PathBuf::from(name);
    fs::write(&tmp, serde_json::to_vec_pretty(tempos)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}

fn asset_key(asset: &VideoAsset) -> Option<String> {
    asset.link.as_ref().and_then(|link| key(&link.path))
}

/// Save the explicit preparation before applying the project edit.
pub(crate) fn remember(app: &AppHandle, asset: &VideoAsset) -> Result<()> {
    let Some(key) = asset_key(asset) else {
        return Ok(());
    };
    let path = file(app)?;
    let _guard = LIBRARY.lock().unwrap_or_else(PoisonError::into_inner);
    let mut tempos = read(&path)?;
    if let Some(bpm) = asset.bpm {
        tempos.insert(key, bpm);
    } else {
        tempos.remove(&key);
    }
    save(&path, &tempos)
}

/// Read before an import changes the project, so an unreadable library cannot leave a partial edit.
pub(crate) fn load(app: &AppHandle) -> Result<Tempos> {
    let path = file(app)?;
    let _guard = LIBRARY.lock().unwrap_or_else(PoisonError::into_inner);
    let tempos = read(&path)?;
    if tempos.values().any(|bpm| !(20.0..=400.0).contains(bpm)) {
        return Err(ProjectError::Invalid("invalid video tempo library".into()));
    }
    Ok(tempos)
}

/// Fill only newly imported assets, keeping project edits and undo independent of the library.
pub(crate) fn restore(
    tempos: &Tempos,
    before: &Project,
    session: &mut Session,
    mut state: ProjectState,
) -> Result<ProjectState> {
    let previous: HashSet<&str> = before
        .videos
        .iter()
        .map(|video| video.id.as_str())
        .collect();
    for asset in &mut state.project.videos {
        if !previous.contains(asset.id.as_str()) {
            asset.bpm = asset_key(asset).and_then(|key| tempos.get(&key).copied());
        }
    }
    session.update(state.project.clone())?;
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_round_trips_and_reuses_canonical_file_path() {
        let dir = std::env::temp_dir().join(format!("xhape-tempo-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let video = dir.join("clip.mov");
        fs::write(&video, []).unwrap();
        let path = dir.join("tempos.json");
        let mut tempos = Tempos::new();
        tempos.insert(key(video.to_str().unwrap()).unwrap(), 127.5);
        save(&path, &tempos).unwrap();
        assert_eq!(
            read(&path)
                .unwrap()
                .get(&key(video.to_str().unwrap()).unwrap()),
            Some(&127.5)
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
