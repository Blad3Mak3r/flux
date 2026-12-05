//! Starting, opening, saving and recovering the document.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use uuid::Uuid;

use super::{Document, ProjectState, Session, archive_sources, no_project};
use crate::archive::{self, AssetSource};
use crate::error::{ProjectError, Result};
use crate::media;
use crate::model::{FORMAT_VERSION, Project};
use crate::preview::StoredPreview;
use xhape_core::FrameRate;

pub struct SaveSnapshot {
    id: String,
    path: PathBuf,
    project: Project,
    sources: HashMap<String, AssetSource>,
    previews: Arc<HashMap<String, StoredPreview>>,
    preview_from: Option<PathBuf>,
}

impl SaveSnapshot {
    /// Writes the archive to a temporary file before taking the session lock to publish it.
    pub fn write(self) -> Result<impl FnOnce(&mut Session) -> Result<Project>> {
        self.write_with(false)
    }

    fn write_with(self, replace: bool) -> Result<impl FnOnce(&mut Session) -> Result<Project>> {
        let mut saved = self.project.clone();
        saved.format_version = FORMAT_VERSION;
        saved.meta.stamp();
        // Keep favorites in the browser even when no clip shows them.
        let used: HashSet<String> = saved.used_assets().into_iter().map(String::from).collect();
        saved
            .videos
            .retain(|video| video.favorite || used.contains(&video.id));
        media::relativize(&mut saved, &self.path);
        let archive = archive::prepare_save(
            &self.path,
            &saved,
            &self.sources,
            &self.previews,
            self.preview_from.as_deref(),
        )?;
        let saved_sources = archive_sources(&saved, &self.path);
        let overwritten_archives: HashSet<_> = if replace {
            HashSet::new()
        } else {
            let target = self.path.canonicalize().ok();
            self.sources
                .values()
                .filter_map(|source| match source {
                    AssetSource::Archive(path) => Some(path),
                    AssetSource::Disk(_) => None,
                })
                .collect::<HashSet<_>>()
                .into_iter()
                .filter(|&path| {
                    path == &self.path
                        || target.as_ref().is_some_and(|target| {
                            path.canonicalize().is_ok_and(|path| &path == target)
                        })
                })
                .cloned()
                .collect()
        };
        Ok(move |session: &mut Session| {
            if session.recovery_id != self.id {
                return Err(no_project());
            }
            let newer = session
                .document
                .as_ref()
                .filter(|doc| !replace && doc.project != self.project);
            if let Some(doc) = newer {
                let used = doc.project.used_assets();
                let audio = doc
                    .project
                    .assets
                    .iter()
                    .filter(|asset| asset.link.is_none())
                    .map(|asset| &asset.id);
                let video = doc
                    .project
                    .videos
                    .iter()
                    .filter(|asset| {
                        asset.link.is_none() && (asset.favorite || used.contains(asset.id.as_str()))
                    })
                    .map(|asset| &asset.id);
                if audio.chain(video).any(|id| {
                    matches!(session.sources.get(id), Some(AssetSource::Archive(path)) if overwritten_archives.contains(path))
                        && !saved_sources.contains_key(id)
                }) {
                    return Err(ProjectError::Invalid("the project changed during the save".into()));
                }
            }
            let has_newer_edits = newer.is_some();
            archive.commit()?;
            if let Some(document) = &mut session.document {
                document.baseline = saved.clone();
                document.path = Some(self.path);
                if has_newer_edits {
                    document.project.meta.clone_from(&saved.meta);
                } else {
                    document.project = saved.clone();
                }
                document.settle();
            } else {
                session.document = Some(Document::new(saved.clone(), Some(self.path)));
            }
            for (id, source) in saved_sources {
                if !session.voice_sources.contains_key(&id)
                    && session.sources.get(&id) == self.sources.get(&id)
                {
                    session.sources.insert(id, source);
                }
            }
            // Previews generated during this save still belong to the next one.
            if Arc::ptr_eq(&session.previews, &self.previews) {
                session.previews = Arc::default();
            }
            session.recovery_revision += 1;
            Ok(saved)
        })
    }
}

impl Session {
    /// Lets the worker skip cloning an unchanged document on each timer tick.
    pub fn recovery_revision(&self) -> (&str, u64) {
        (&self.recovery_id, self.recovery_revision)
    }

    /// Captures metadata and source paths only; never reads audio or preview bytes.
    pub fn recovery(&self) -> Option<crate::recovery::Recovery> {
        self.document.as_ref().map(|document| {
            crate::recovery::Recovery::new(
                self.recovery_id.clone(),
                document.clone(),
                self.sources.clone(),
            )
        })
    }

    pub fn restore_recovery(&mut self, recovery: crate::recovery::Recovery) -> Result<Document> {
        self.ensure_editable()?;
        recovery.validate()?;
        self.recovery_id.clone_from(&recovery.id);
        self.recovery_revision += 1;
        self.sources = recovery.sources;
        self.voice_sources = self
            .sources
            .iter()
            .filter(|(_, s)| matches!(s, AssetSource::Disk(_)))
            .map(|(id, s)| (id.clone(), s.clone()))
            .collect();
        self.previews = Arc::default();
        self.document = Some(recovery.document.clone());
        Ok(recovery.document)
    }

    pub fn set_autosave(&mut self, autosave: crate::model::Autosave) -> Result<ProjectState> {
        autosave.validate()?;
        self.change(|project, _| {
            project.autosave = autosave;
            Ok(())
        })
    }

    /// Forgets the open document and its audio sources without touching any project files.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn new_project(&mut self, name: &str, frame_rate: FrameRate) -> Project {
        self.new_project_of(name, frame_rate, crate::ProjectMode::Timeline)
    }

    /// Starts a new project of the given kind, which it keeps for good; a VJ project starts with
    /// the grid of [`crate::vj::Vj::starting`].
    pub fn new_project_of(
        &mut self,
        name: &str,
        frame_rate: FrameRate,
        mode: crate::ProjectMode,
    ) -> Project {
        let mut project = Project::new(name, frame_rate);
        if mode == crate::ProjectMode::Vj {
            project.mode = mode;
            project.vj = crate::vj::Vj::starting(|| Uuid::new_v4().to_string());
        }
        self.start(project)
    }

    /// Starts a new VJ project with the structure of a template (see [`crate::vj_presets`]),
    /// called `name`.
    pub fn new_project_from_template(
        &mut self,
        template: &crate::vj_presets::Template,
        name: &str,
    ) -> Result<Project> {
        Ok(self.start(template.project(name)?))
    }

    /// Makes `project` the new, unsaved document.
    fn start(&mut self, project: Project) -> Project {
        self.recovery_id = Uuid::new_v4().to_string();
        self.recovery_revision += 1;
        self.sources.clear();
        self.voice_sources.clear();
        self.previews = Arc::default();
        self.document = Some(Document::new(project.clone(), None));
        project
    }

    /// Opens and migrates a project in memory. Only an explicit save upgrades the archive on disk.
    pub fn open(&mut self, path: &Path) -> Result<Project> {
        self.ensure_editable()?;
        let path = std::path::absolute(path)?;
        let (mut project, _archive) = archive::open(&path)?;
        // A file that moved with the project is found again; the rest stays offline, and opening
        // never fails for it.
        media::resolve(&mut project, &path);
        self.recovery_id = Uuid::new_v4().to_string();
        self.recovery_revision += 1;
        self.sources = archive_sources(&project, &path);
        self.voice_sources.clear();
        self.previews = Arc::default();
        self.document = Some(Document::new(project.clone(), Some(path.to_path_buf())));
        Ok(project)
    }

    /// Validates and remembers the latest state of the project being edited.
    pub fn update(&mut self, mut project: Project) -> Result<()> {
        self.keep_graphs(&mut project);
        if self
            .document
            .as_ref()
            .is_some_and(|doc| doc.project == project)
        {
            return Ok(());
        }
        self.ensure_editable()?;
        project.validate()?;
        self.recovery_revision += 1;
        match &mut self.document {
            Some(document) => {
                document.project = project;
                document.settle();
            }
            None => {
                self.recovery_id = Uuid::new_v4().to_string();
                self.document = Some(Document::new(project, None));
            }
        }
        Ok(())
    }

    /// A delayed window sync must not resurrect a closed document or replace a different one.
    pub fn sync(&mut self, project: Project) -> Result<String> {
        if self
            .document
            .as_ref()
            .is_none_or(|doc| doc.project.meta.id != project.meta.id)
        {
            return Err(ProjectError::Invalid(
                "the document is no longer open".into(),
            ));
        }
        if self.document.as_ref().is_some_and(|d| d.project != project) {
            self.ensure_editable()?;
        }
        self.update(project)?;
        Ok(self.active())
    }

    /// Tells a reader whether the document changed: it changes whenever an edit is made.
    pub fn revision(&self) -> (u64, &str) {
        (
            self.recovery_revision,
            self.document.as_ref().map_or("", |d| d.active.as_str()),
        )
    }

    /// Writes `project` to `path` and returns it as written, with the save recorded in its
    /// metadata. Afterwards every asset is read from that file.
    pub fn save(&mut self, project: &Project, path: &Path) -> Result<Project> {
        self.save_snapshot(project.clone(), path)?
            .write_with(true)?(self)
    }

    /// Takes an owned save request for the open document.
    pub fn prepare_save(&self, project: Project, path: &Path) -> Result<SaveSnapshot> {
        if self
            .document
            .as_ref()
            .is_none_or(|doc| doc.project.meta.id != project.meta.id)
        {
            return Err(no_project());
        }
        self.save_snapshot(project, path)
    }

    // The graph window commits directly to the session while the VJ window may still be sending
    // older copies of the rest of the project.
    fn keep_graphs(&self, project: &mut Project) {
        if let Some(document) = &self.document
            && document.project.meta.id == project.meta.id
        {
            project.vj.graphs.clone_from(&document.project.vj.graphs);
        }
    }

    fn save_snapshot(&self, mut project: Project, path: &Path) -> Result<SaveSnapshot> {
        self.keep_graphs(&mut project);
        Ok(SaveSnapshot {
            id: self.recovery_id.clone(),
            path: std::path::absolute(path)?,
            project,
            sources: self.sources.clone(),
            previews: Arc::clone(&self.previews),
            preview_from: self.path().map(Path::to_path_buf),
        })
    }
}
