//! The paths and last scan of the media library shared by VJ projects on this computer.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{MediaKind, ProjectError, Result, VideoAsset, media_kind};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct VjLibrary {
    folders: BTreeMap<PathBuf, FolderScan>,
    favorites: BTreeMap<PathBuf, bool>,
    migrated: BTreeSet<PathBuf>,
    #[serde(default)]
    migrated_online: BTreeSet<PathBuf>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FolderScan {
    items: BTreeSet<PathBuf>,
    subfolders: BTreeSet<PathBuf>,
    #[serde(default)]
    offline_items: BTreeSet<PathBuf>,
    #[serde(default)]
    offline: bool,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum LibraryOp {
    List,
    Refresh,
    Link { paths: Vec<PathBuf> },
    Unlink { path: PathBuf },
    Favorite { path: PathBuf },
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LibraryKind {
    All,
    Video,
    Image,
}

#[derive(Serialize)]
pub struct LibraryFolder {
    path: PathBuf,
    offline: bool,
}

#[derive(Serialize)]
pub struct LibraryScope {
    path: PathBuf,
    name: String,
}

#[derive(Serialize)]
pub struct LibraryItem {
    path: PathBuf,
    name: String,
    still: bool,
    favorite: bool,
    offline: bool,
}

#[derive(Serialize)]
pub struct LibraryView {
    folders: Vec<LibraryFolder>,
    scopes: Vec<LibraryScope>,
    items: Vec<LibraryItem>,
}

fn scan(path: &Path) -> std::io::Result<FolderScan> {
    let mut found = FolderScan::default();
    let mut pending = vec![path.to_owned()];
    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if dir == path => return Err(error),
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_symlink() || path.to_str().is_none() {
                continue;
            }
            if kind.is_dir() {
                found.subfolders.insert(path.clone());
                pending.push(path);
            } else if kind.is_file() && library_kind(&path).is_some() {
                found.items.insert(path);
            }
        }
    }
    Ok(found)
}

fn library_kind(path: &Path) -> Option<MediaKind> {
    media_kind(path).filter(|kind| *kind != MediaKind::Audio)
}

impl VjLibrary {
    /// Old project files contribute known linked favorites once per path. An explicit unstar wins.
    pub fn migrate(&mut self, videos: &[VideoAsset]) -> bool {
        let mut changed = false;
        for path in videos
            .iter()
            .filter(|video| video.favorite)
            .filter_map(|video| video.link.as_ref())
            .filter_map(|link| Path::new(&link.path).canonicalize().ok())
            .filter(|path| path.is_file() && library_kind(path).is_some())
        {
            if self.migrated.insert(path.clone()) {
                self.migrated_online.insert(path.clone());
                self.favorites.entry(path).or_insert(true);
                changed = true;
            }
        }
        changed
    }

    pub fn change(&mut self, op: LibraryOp) -> Result<bool> {
        match op {
            LibraryOp::List => return Ok(false),
            LibraryOp::Refresh => {
                for (path, entries) in &mut self.folders {
                    if let Ok(found) = scan(path) {
                        entries.offline_items =
                            entries.items.difference(&found.items).cloned().collect();
                        entries.items.extend(found.items);
                        entries.subfolders = found.subfolders;
                        entries.offline = false;
                    } else {
                        entries.offline = true;
                    }
                }
                self.migrated_online = self
                    .migrated
                    .iter()
                    .filter(|path| path.is_file())
                    .cloned()
                    .collect();
            }
            LibraryOp::Link { paths } => {
                if paths.is_empty() {
                    return Ok(false);
                }
                let mut folders = BTreeMap::new();
                for path in paths {
                    let path = path.canonicalize()?;
                    if !path.is_dir() || path.to_str().is_none() {
                        return Err(ProjectError::Invalid(format!(
                            "not a supported library folder: {}",
                            path.display()
                        )));
                    }
                    let entries = scan(&path)?;
                    folders.insert(path, entries);
                }
                self.folders.extend(folders);
            }
            LibraryOp::Unlink { path } => {
                self.folders.remove(&path);
            }
            LibraryOp::Favorite { path } => {
                if !self.contains(&path) {
                    return Err(ProjectError::Invalid("media is not in the library".into()));
                }
                let favorite = self.favorites.entry(path).or_default();
                *favorite = !*favorite;
            }
        }
        Ok(true)
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.migrated.contains(path) || self.folders.values().any(|scan| scan.items.contains(path))
    }

    pub fn view(
        &self,
        query: &str,
        kind: LibraryKind,
        favorites: bool,
        scope: Option<&Path>,
    ) -> LibraryView {
        let query = query.trim().to_lowercase();
        let paths = self
            .folders
            .values()
            .flat_map(|scan| &scan.items)
            .chain(&self.migrated)
            .filter(|path| scope.is_none_or(|scope| path.starts_with(scope)))
            .collect::<BTreeSet<_>>();
        let mut items: Vec<_> = paths
            .into_iter()
            .filter_map(|path| {
                let still = library_kind(path)? == MediaKind::Image;
                let favorite = self.favorites.get(path).copied().unwrap_or_default();
                let name = path.file_name()?.to_str()?.to_owned();
                ((!favorites || favorite)
                    && (query.is_empty() || name.to_lowercase().contains(&query))
                    && match kind {
                        LibraryKind::All => true,
                        LibraryKind::Video => !still,
                        LibraryKind::Image => still,
                    })
                .then(|| LibraryItem {
                    path: path.clone(),
                    name,
                    still,
                    favorite,
                    offline: !(self.migrated_online.contains(path)
                        || self.folders.values().any(|scan| {
                            !scan.offline
                                && scan.items.contains(path)
                                && !scan.offline_items.contains(path)
                        })),
                })
            })
            .collect();
        items.sort_by_cached_key(|item| item.name.to_lowercase());
        let mut seen_scopes = BTreeSet::new();
        LibraryView {
            scopes: self
                .folders
                .iter()
                .flat_map(|(root, scan)| {
                    let root_name = root
                        .file_name()
                        .unwrap_or(root.as_os_str())
                        .to_string_lossy();
                    std::iter::once(LibraryScope {
                        path: root.clone(),
                        name: root_name.to_string(),
                    })
                    .chain(scan.subfolders.iter().filter_map(move |path| {
                        let relative = path.strip_prefix(root).ok()?;
                        Some(LibraryScope {
                            path: path.clone(),
                            name: format!("{root_name} / {}", relative.display()),
                        })
                    }))
                })
                .filter(|scope| seen_scopes.insert(scope.path.clone()))
                .collect(),
            folders: self
                .folders
                .iter()
                .map(|(path, scan)| LibraryFolder {
                    path: path.clone(),
                    offline: scan.offline,
                })
                .collect(),
            items,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn a_failed_folder_drop_keeps_the_library_unchanged() {
        let temp = TempDir::new().unwrap();
        let file = temp.path().join("clip.mp4");
        fs::write(&file, []).unwrap();
        let mut library = VjLibrary::default();
        assert!(
            library
                .change(LibraryOp::Link {
                    paths: vec![temp.path().to_owned(), file],
                })
                .is_err()
        );
        assert!(
            library
                .view("", LibraryKind::All, false, None)
                .folders
                .is_empty()
        );
    }

    #[test]
    fn library_tracks_subfolders_favorites_and_offline_files() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let subfolder = root.join("set");
        fs::create_dir(&subfolder).unwrap();
        let clip = subfolder.join("Sky.MP4");
        let still = root.join("Sky.png");
        fs::write(&clip, []).unwrap();
        fs::write(&still, []).unwrap();
        fs::write(root.join("notes.txt"), []).unwrap();

        let mut library = VjLibrary::default();
        library
            .change(LibraryOp::Link {
                paths: vec![root.clone()],
            })
            .unwrap();
        assert_eq!(
            library
                .view(" SKy ", LibraryKind::All, false, None)
                .items
                .len(),
            2
        );
        let scoped = library.view("sky", LibraryKind::All, false, Some(&subfolder));
        assert_eq!(scoped.items.len(), 1);
        assert_eq!(scoped.items[0].path, clip);
        assert!(scoped.scopes.iter().any(|scope| scope.path == subfolder));
        library
            .change(LibraryOp::Favorite { path: clip.clone() })
            .unwrap();
        assert!(
            library
                .view("sky", LibraryKind::Image, true, None)
                .items
                .is_empty()
        );
        fs::remove_file(&clip).unwrap();
        fs::remove_dir(&subfolder).unwrap();
        library.change(LibraryOp::Refresh).unwrap();
        let stored = serde_json::to_vec(&library).unwrap();
        let mut library: VjLibrary = serde_json::from_slice(&stored).unwrap();
        let view = library.view("sky", LibraryKind::Video, true, None);
        assert_eq!(view.items.len(), 1);
        assert_eq!(view.items[0].path, clip);
        assert!(view.items[0].offline);
        assert!(!view.scopes.iter().any(|scope| scope.path == subfolder));

        library.change(LibraryOp::Unlink { path: root }).unwrap();
        assert!(
            library
                .view("", LibraryKind::All, false, None)
                .items
                .is_empty()
        );
        assert!(still.is_file());
    }

    #[test]
    fn a_disconnected_root_keeps_its_last_subfolders_and_media() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().canonicalize().unwrap().join("media");
        let subfolder = root.join("set");
        fs::create_dir_all(&subfolder).unwrap();
        fs::write(subfolder.join("clip.mp4"), []).unwrap();
        let mut library = VjLibrary::default();
        library
            .change(LibraryOp::Link {
                paths: vec![root.clone()],
            })
            .unwrap();
        fs::rename(&root, root.with_extension("offline")).unwrap();
        library.change(LibraryOp::Refresh).unwrap();
        let view = library.view("", LibraryKind::All, false, Some(&subfolder));
        assert!(view.folders[0].offline);
        assert!(view.scopes.iter().any(|scope| scope.path == subfolder));
        assert!(view.items[0].offline);
    }

    #[test]
    fn a_legacy_favorite_does_not_override_an_explicit_unstar() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("clip.mp4");
        fs::write(&path, []).unwrap();
        let legacy = [VideoAsset {
            id: "legacy".into(),
            name: "Clip".into(),
            file: "video/clip.mp4".into(),
            favorite: true,
            bpm: None,
            link: Some(crate::MediaLink {
                path: path.to_str().unwrap().into(),
                relative: None,
            }),
        }];
        let mut library = VjLibrary::default();
        assert!(library.migrate(&legacy));
        assert_eq!(
            library.view("", LibraryKind::All, true, None).items.len(),
            1
        );
        library
            .change(LibraryOp::Favorite {
                path: path.canonicalize().unwrap(),
            })
            .unwrap();
        assert!(!library.migrate(&legacy));
        assert!(
            library
                .view("", LibraryKind::All, true, None)
                .items
                .is_empty()
        );
    }
}
