use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;
use xhape_project::graph::{
    Library, Node, NodeKind, Patch, PatchKind, Spec, generator_presets, invalid,
};
use xhape_project::{ProjectMode, Result, Session};

use crate::commands::{SharedSession, run};

#[derive(Serialize)]
pub struct Catalog {
    nodes: Vec<Spec>,
    presets: &'static [Patch],
    /// The code a Shader node runs until it is given its own.
    #[serde(rename = "defaultShader")]
    default_shader: &'static str,
}

#[tauri::command]
pub fn graph_catalog() -> Catalog {
    Catalog {
        nodes: NodeKind::catalog().collect(),
        presets: generator_presets(),
        default_shader: xhape_project::graph::shader::DEFAULT_SHADER,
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
        code: None,
    };
    Patch {
        id: Uuid::new_v4().to_string(),
        name: String::new(),
        kind,
        duration: xhape_project::vj::DEFAULT_DURATION,
        output: node.id.clone(),
        comments: Vec::new(),
        exposed: Vec::new(),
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
    xhape_render::validate_graph(&patch)
}

#[tauri::command]
pub fn graph_canvas_edit(
    patch: Patch,
    selected: Vec<String>,
    edit: xhape_project::graph::CanvasEdit,
) -> Result<xhape_project::graph::CanvasEditResult> {
    patch.edit_canvas(selected, edit)
}

#[tauri::command]
pub async fn graph_import(path: PathBuf) -> Result<Patch> {
    file_job(move || {
        let mut patch = if is_isf(&path) {
            read_isf(&path)?
        } else {
            xhape_project::graph::read(&path)?
        };
        xhape_render::validate_graph(&patch)?;
        patch.id = Uuid::new_v4().to_string();
        Ok(patch)
    })
    .await
}

/// An Interactive Shader Format file: `.fs`, `.frag` or `.isf`.
fn is_isf(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["fs", "frag", "isf"]
                .iter()
                .any(|isf| ext.eq_ignore_ascii_case(isf))
        })
}

fn read_isf(path: &std::path::Path) -> Result<Patch> {
    use std::io::Read as _;
    const MAX_FILE: u64 = 256 * 1024;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(invalid("the shader file is too large"));
    }
    let source =
        String::from_utf8(bytes).map_err(|_| invalid("the shader file is not UTF-8 text"))?;
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("shader");
    xhape_render::isf::import(&source, stem).map_err(invalid)
}

#[tauri::command]
pub async fn graph_export(path: PathBuf, patch: Patch) -> Result<()> {
    file_job(move || {
        xhape_render::validate_graph(&patch)?;
        xhape_project::graph::write(&path, &patch)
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
        // What clips, effects, mappings and links keep of a graph's controls follows the graph.
        xhape_project::vj_graph::tidy(&mut project.vj);
        xhape_project::vj_mapping::prune(&mut project.vj);
        xhape_render::validate_graph_library(&project.vj.graphs)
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
        xhape_render::validate_graph(&patch)?;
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
            xhape_render::validate_graph(patch)?;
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

mod preview;
pub use preview::Preview;

#[tauri::command]
pub async fn graph_preview(
    app: AppHandle,
    patch: Patch,
    show_input: bool,
) -> Result<tauri::ipc::Response> {
    file_job(move || preview::draw(&app, patch, show_input)).await
}
