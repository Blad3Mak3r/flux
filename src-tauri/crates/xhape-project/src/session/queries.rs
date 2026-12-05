//! Read-only copies of what the document holds.

use std::sync::Arc;

use super::{ProjectState, Session};
use crate::model::{Project, Timeline};

impl Session {
    /// The composition size set in the project, if any.
    pub fn composition(&self) -> Option<crate::mapping::Composition> {
        self.document.as_ref()?.project.output.composition
    }

    /// The project's first video, which the mapping measures its picture in.
    pub fn first_video(&self) -> Option<crate::VideoAsset> {
        self.document.as_ref()?.project.videos.first().cloned()
    }

    /// The screens of an open project, including its implicit main screen.
    pub fn video_screens(&self) -> Vec<crate::mapping::VideoScreen> {
        self.document.as_ref().map_or_else(Vec::new, |document| {
            crate::mapping::screens(&document.project.output.screens)
        })
    }

    /// The identity of this open document, even across a Save As. Reopening begins a new session.
    pub fn document_id(&self) -> Option<&str> {
        self.document.as_ref().map(|_| self.recovery_id.as_str())
    }

    /// Whether the project open is a VJ project.
    pub fn is_vj(&self) -> bool {
        self.document
            .as_ref()
            .is_some_and(|document| document.project.mode == crate::ProjectMode::Vj)
    }

    /// The VJ grid, shared: readers that poll it get the same `Arc` until the document changes
    /// (the key is the document's identity and revision), so no one copies the grid per tick.
    /// `None` unless the project is a VJ project.
    pub fn grid_shared(&mut self) -> Option<Arc<crate::vj::Vj>> {
        let key = (self.recovery_id.clone(), self.recovery_revision);
        if let Some((held, grid)) = &self.shared_grid
            && *held == key
        {
            return Some(Arc::clone(grid));
        }
        let project = &self.document.as_ref()?.project;
        if project.mode != crate::ProjectMode::Vj {
            return None;
        }
        let grid = Arc::new(project.vj.clone());
        self.shared_grid = Some((key, Arc::clone(&grid)));
        Some(grid)
    }

    /// The project of a VJ show, where it is held.
    pub fn vj_project(&self) -> Option<&Project> {
        let project = &self.document.as_ref()?.project;
        (project.mode == crate::ProjectMode::Vj).then_some(project)
    }

    /// The project and its active timeline as they are now, copied.
    pub fn project_state(&self) -> Option<ProjectState> {
        let document = self.document.as_ref()?;
        Some(ProjectState {
            project: document.project.clone(),
            active: document.active.clone(),
        })
    }

    /// The VJ grid of a VJ project, where it is held.
    pub fn grid_ref(&self) -> Option<&crate::vj::Vj> {
        let project = &self.document.as_ref()?.project;
        (project.mode == crate::ProjectMode::Vj).then_some(&project.vj)
    }

    /// The tempo of the timeline being played, in beats a minute; 120 with no project.
    pub fn tempo_bpm(&self) -> f64 {
        let Some(document) = self.document.as_ref() else {
            return 120.0;
        };
        document
            .project
            .timeline(&document.active)
            .map_or(120.0, |timeline| timeline.tempo.bpm)
    }

    /// A copy of the project's video `id`.
    pub fn video_copy(&self, id: &str) -> Option<crate::VideoAsset> {
        let document = self.document.as_ref()?;
        document.project.videos.iter().find(|v| v.id == id).cloned()
    }

    /// A copy of the timeline being edited and played.
    pub fn active_timeline_copy(&self) -> Option<Timeline> {
        let document = self.document.as_ref()?;
        document.project.timeline(&document.active).cloned()
    }
}
