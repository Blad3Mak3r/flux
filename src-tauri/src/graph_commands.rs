use std::collections::BTreeMap;
use std::path::PathBuf;

use flux_project::graph::{
    Library, Node, NodeKind, Patch, PatchKind, Spec, generator_presets, invalid,
};
use flux_project::{ProjectMode, Result, Session};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::commands::{SharedSession, run};

#[derive(Serialize)]
pub struct Catalog {
    nodes: Vec<Spec>,
    presets: &'static [Patch],
}

#[tauri::command]
pub fn graph_catalog() -> Catalog {
    Catalog {
        nodes: NodeKind::catalog().collect(),
        presets: generator_presets(),
    }
}

#[tauri::command]
pub fn graph_copy_preset(id: String) -> Result<Patch> {
    let mut patch = generator_presets()
        .iter()
        .find(|patch| patch.id == id)
        .cloned()
        .ok_or_else(|| invalid("the built-in graph preset is missing"))?;
    patch.id = Uuid::new_v4().to_string();
    Ok(patch)
}

#[tauri::command]
pub fn graph_template(kind: PatchKind) -> Patch {
    let node = Node {
        id: Uuid::new_v4().to_string(),
        kind: match kind {
            PatchKind::Generator => NodeKind::Color,
            PatchKind::Effect | PatchKind::Mixer => NodeKind::InputA,
        },
        x: 48.0,
        y: 48.0,
        values: BTreeMap::new(),
    };
    Patch {
        id: Uuid::new_v4().to_string(),
        name: String::new(),
        kind,
        duration: flux_project::vj::DEFAULT_DURATION,
        output: node.id.clone(),
        nodes: vec![node],
        edges: Vec::new(),
    }
}

#[tauri::command]
pub async fn graph_project(session: State<'_, SharedSession>) -> Result<Option<String>> {
    run(&session, |session| {
        Ok(session
            .project_state()
            .filter(|s| s.project.mode == ProjectMode::Vj)
            .map(|s| s.project.meta.id))
    })
    .await
}

#[tauri::command]
pub async fn graph_patches(session: State<'_, SharedSession>) -> Result<Vec<Patch>> {
    run(&session, |s| {
        Ok(s.project_state()
            .map(|s| s.project.vj.graphs.patches)
            .unwrap_or_default())
    })
    .await
}

#[tauri::command]
pub async fn graph_active(
    session: State<'_, SharedSession>,
) -> Result<BTreeMap<PatchKind, String>> {
    run(&session, |s| {
        Ok(s.project_state()
            .map(|s| s.project.vj.graphs.active)
            .unwrap_or_default())
    })
    .await
}

#[tauri::command]
pub fn graph_validate(patch: Patch) -> Result<()> {
    flux_render::validate_graph(&patch)
}

#[tauri::command]
pub async fn graph_import(path: PathBuf) -> Result<Patch> {
    file_job(move || {
        let mut patch = flux_project::graph::read(&path)?;
        flux_render::validate_graph(&patch)?;
        patch.id = Uuid::new_v4().to_string();
        Ok(patch)
    })
    .await
}

#[tauri::command]
pub async fn graph_export(path: PathBuf, patch: Patch) -> Result<()> {
    file_job(move || {
        flux_render::validate_graph(&patch)?;
        flux_project::graph::write(&path, &patch)
    })
    .await
}

async fn file_job<T: Send + 'static>(op: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(op)
        .await
        .map_err(|err| invalid(err.to_string()))?
}

fn change(
    session: &mut Session,
    app: &AppHandle,
    project_id: Option<String>,
    edit: impl FnOnce(&mut Library) -> Result<()>,
) -> Result<()> {
    let state = session.change(|project, _| {
        if project.mode != ProjectMode::Vj || project_id.is_some_and(|id| id != project.meta.id) {
            return Err(invalid("the VJ project for this graph is no longer open"));
        }
        edit(&mut project.vj.graphs)?;
        flux_render::validate_graph_library(&project.vj.graphs)
    })?;
    let _ = app.emit("graph-patches-changed", &state.project.vj.graphs.patches);
    let _ = app.emit("graph-project-changed", &state);
    Ok(())
}

#[tauri::command]
pub async fn graph_save(
    session: State<'_, SharedSession>,
    app: AppHandle,
    patch: Patch,
    expected: Option<Patch>,
    project_id: Option<String>,
) -> Result<Patch> {
    run(&session, move |session| {
        flux_render::validate_graph(&patch)?;
        change(session, &app, project_id, |library| {
            let current = library.patches.iter_mut().find(|p| p.id == patch.id);
            if current.as_deref() != expected.as_ref() {
                return Err(invalid("the graph changed while you were editing it"));
            }
            match current {
                Some(current) => *current = patch.clone(),
                None => library.patches.push(patch.clone()),
            }
            Ok(())
        })?;
        Ok(patch)
    })
    .await
}

#[tauri::command]
pub async fn graph_remove(
    session: State<'_, SharedSession>,
    app: AppHandle,
    id: String,
    expected: Patch,
    project_id: Option<String>,
) -> Result<()> {
    run(&session, move |session| {
        change(session, &app, project_id, |library| {
            if library.patches.iter().find(|p| p.id == id) != Some(&expected) {
                return Err(invalid("the graph changed while you were editing it"));
            }
            library.patches.retain(|p| p.id != id);
            library.active.retain(|_, active| *active != id);
            Ok(())
        })?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn graph_activate(
    session: State<'_, SharedSession>,
    app: AppHandle,
    id: String,
    project_id: Option<String>,
) -> Result<()> {
    run(&session, move |session| {
        change(session, &app, project_id, |library| {
            let patch = library
                .patches
                .iter()
                .find(|p| p.id == id)
                .ok_or_else(|| invalid("the graph is no longer in the project"))?;
            if patch.kind != PatchKind::Mixer {
                return Err(invalid(
                    "only mixer graphs can be assigned to the composition",
                ));
            }
            flux_render::validate_graph(patch)?;
            library.active.insert(patch.kind, id);
            Ok(())
        })?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn graph_deactivate(
    session: State<'_, SharedSession>,
    app: AppHandle,
    kind: PatchKind,
    project_id: Option<String>,
) -> Result<()> {
    run(&session, move |session| {
        change(session, &app, project_id, |library| {
            library.active.remove(&kind);
            Ok(())
        })?;
        Ok(())
    })
    .await
}

#[derive(Default)]
pub struct Preview(std::sync::Mutex<Option<flux_render::Screen>>);

#[tauri::command]
pub async fn graph_preview(app: AppHandle, patch: Patch) -> Result<tauri::ipc::Response> {
    file_job(move || {
        use flux_render::{Blend, Effects, Item, Picture, Post, Screen, Time};
        use std::sync::PoisonError;
        use tauri::Manager;

        flux_render::validate_graph(&patch)?;
        let mut library = Library::default();
        library.active.insert(patch.kind, patch.id.clone());
        let kind = patch.kind;
        library.patches.push(patch);
        if kind == PatchKind::Mixer {
            let mut sample = graph_template(PatchKind::Generator);
            sample.name = "Preview input B".into();
            library.active.insert(sample.kind, sample.id.clone());
            library.patches.push(sample);
        }

        let mut pixels = Vec::with_capacity(16 * 9 * 4);
        for y in 0..9 {
            for x in 0..16 {
                let checker = if (x + y) % 2 == 0 { 40 } else { 95 };
                pixels.extend_from_slice(&[20 + x * 13, 60 + y * 20, checker, 255]);
            }
        }
        let sample = Item::Picture(Picture {
            id: 1,
            width: 16,
            height: 9,
            rgba: &pixels,
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: Blend::Alpha,
            effects: Effects::default(),
            graph: None,
            graph_effects: None,
            nearest: true,
        });
        let items = [sample];
        let images = if kind == PatchKind::Generator {
            &[][..]
        } else {
            &items
        };
        let session = app.state::<SharedSession>();
        let clock =
            crate::modulation::clock(&session, &app.state::<crate::vj_commands::SharedGrid>());
        let bpm = session
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .tempo_bpm();
        let bands = app.state::<crate::modulation::SharedModulation>().bands();
        let post = Post::default().with_graph(
            &library,
            Time {
                seconds: clock.seconds,
                beats: clock.beats,
            },
            bpm,
            bands,
        );
        let preview = app.state::<Preview>();
        let mut preview = preview.0.lock().unwrap_or_else(PoisonError::into_inner);
        if preview.is_none() {
            *preview = Some(Screen::offscreen().map_err(|err| invalid(err.to_string()))?);
        }
        let screen = preview
            .as_mut()
            .ok_or_else(|| invalid("graph preview GPU unavailable"))?;
        let _ = screen.capture(images, (384, 216), &post, 1);
        let frame = screen
            .capture_finish()
            .into_iter()
            .find(|frame| frame.tag == 1)
            .ok_or_else(|| invalid("graph preview readback failed"))?;
        let mut rgba = Vec::with_capacity(4 + frame.rgba.len());
        rgba.extend_from_slice(&(frame.width as u16).to_le_bytes());
        rgba.extend_from_slice(&(frame.height as u16).to_le_bytes());
        rgba.extend_from_slice(&frame.rgba);
        Ok(tauri::ipc::Response::new(rgba))
    })
    .await
}
