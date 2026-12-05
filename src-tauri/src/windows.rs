//! Xhape's startup windows and the tools owned by an open VJ window.
//!
//! Only the launcher is created from `tauri.conf.json`; the others are declared there with
//! `create: false` and built here, one after the other. The next window is always created before
//! the previous one closes, so the app never has zero windows and never exits in between.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use xhape_project::ProjectMode;

use crate::commands::SharedSession;
use crate::recovery::{self, SharedRecoveries};
use crate::transport_commands::{SharedOutput, release};

const LAUNCHER: &str = "launcher";
const WELCOME: &str = "welcome";
const EDITOR: &str = "main";
const GRAPH: &str = "graph";
const ADVANCED_OUTPUT: &str = "advanced-video-output";

#[derive(Default)]
pub struct GraphWindow(tauri::async_runtime::Mutex<()>);

#[derive(Default)]
pub struct AdvancedOutputWindow(tauri::async_runtime::Mutex<()>);

fn build(app: &AppHandle, label: &str, url: &str) -> Result<WebviewWindow, String> {
    let mut config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == label)
        .cloned()
        .ok_or_else(|| format!("no window `{label}` in tauri.conf.json"))?;
    config.url = WebviewUrl::App(url.into());
    WebviewWindowBuilder::from_config(app, &config)
        .and_then(WebviewWindowBuilder::build)
        .map_err(|err| err.to_string())
}

fn close(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.destroy();
    }
}

pub fn window_gone(app: &AppHandle, label: &str) {
    if label == EDITOR {
        close(app, GRAPH);
        close(app, ADVANCED_OUTPUT);
    } else if label == GRAPH {
        let _ = app.emit_to(EDITOR, "graph-window-closed", ());
    } else if label == ADVANCED_OUTPUT {
        crate::video_output::card::video_output_pattern(app.state(), false);
        let _ = app.emit_to(EDITOR, "advanced-output-closed", ());
    }
}

#[tauri::command]
pub async fn window_open_graph(
    app: AppHandle,
    session: State<'_, SharedSession>,
    graph: State<'_, GraphWindow>,
) -> Result<(), String> {
    let _opening = graph.0.lock().await;
    if !session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_vj()
        || app.get_webview_window(EDITOR).is_none()
    {
        return Err("the graph editor requires an open VJ project".into());
    }
    let window = match app.get_webview_window(GRAPH) {
        Some(window) => window,
        None => build(&app, GRAPH, "/graph")?,
    };
    (|| {
        window.show()?;
        window.unminimize()?;
        window.set_focus()
    })()
    .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn window_close_graph(
    app: AppHandle,
    caller: WebviewWindow,
    graph: State<'_, GraphWindow>,
) -> Result<(), String> {
    if caller.label() != EDITOR {
        return Err("only the main editor can close its graph window".into());
    }
    let _closing = graph.0.lock().await;
    if let Some(window) = app.get_webview_window(GRAPH) {
        window.destroy().map_err(|err| err.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn window_open_advanced_output(
    app: AppHandle,
    session: State<'_, SharedSession>,
    tool: State<'_, AdvancedOutputWindow>,
) -> Result<(), String> {
    let _opening = tool.0.lock().await;
    if !session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_vj()
        || app.get_webview_window(EDITOR).is_none()
    {
        return Err("advanced output requires an open VJ project".into());
    }
    let window = match app.get_webview_window(ADVANCED_OUTPUT) {
        Some(window) => window,
        None => build(&app, ADVANCED_OUTPUT, "/advanced-video-output")?,
    };
    (|| {
        window.show()?;
        window.unminimize()?;
        window.set_focus()
    })()
    .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn window_close_advanced_output(
    app: AppHandle,
    caller: WebviewWindow,
    tool: State<'_, AdvancedOutputWindow>,
) -> Result<(), String> {
    if caller.label() != EDITOR {
        return Err("only the main editor can close its advanced output window".into());
    }
    let _closing = tool.0.lock().await;
    if let Some(window) = app.get_webview_window(ADVANCED_OUTPUT) {
        window.destroy().map_err(|err| err.to_string())?;
    }
    Ok(())
}

/// Percent-encodes everything but unreserved characters, for a path in a query string.
fn encode_component(path: &Path) -> String {
    use std::fmt::Write;

    path.to_string_lossy()
        .bytes()
        .fold(String::new(), |mut out, byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                out.push(char::from(byte));
            } else {
                let _ = write!(out, "%{byte:02X}");
            }
            out
        })
}

/// The project file the OS asked Xhape to open, kept until the launcher is done.
#[derive(Default)]
pub struct PendingOpen(Mutex<Option<PathBuf>>);

impl PendingOpen {
    /// Reads the file from the command line, where Linux and Windows pass it.
    pub fn from_args(args: impl IntoIterator<Item = OsString>) -> Self {
        Self(Mutex::new(project_arg(args)))
    }

    /// macOS hands the file over in an event instead of the command line.
    #[cfg(target_os = "macos")]
    pub fn set(&self, path: PathBuf) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    }

    fn take(&self) -> Option<PathBuf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    fn path(&self) -> Option<PathBuf> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[tauri::command]
pub fn window_pending_path(pending: State<'_, PendingOpen>) -> Option<PathBuf> {
    pending.path()
}

/// The first argument that is an existing `.xhape` file.
fn project_arg(args: impl IntoIterator<Item = OsString>) -> Option<PathBuf> {
    args.into_iter()
        .map(PathBuf::from)
        .find(|path| xhape_project::is_project_path(path) && path.is_file())
}

/// A template id is a file name the backend made (letters, digits, dashes), so it needs no escaping.
fn is_template_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn editor_url(path: Option<&Path>, mode: ProjectMode, template: Option<&str>) -> String {
    let route = match mode {
        ProjectMode::Timeline => "/cue",
        ProjectMode::Vj => "/vj",
    };
    if let Some(path) = path {
        return format!("{route}?open={}", encode_component(path));
    }
    match template.filter(|id| mode == ProjectMode::Vj && is_template_id(id)) {
        Some(id) => format!("{route}?template={id}"),
        None => route.to_owned(),
    }
}

async fn opening_mode(path: &Path) -> ProjectMode {
    let path = path.to_path_buf();
    // The normal project open still reports an unreadable or malformed file to the editor.
    tauri::async_runtime::spawn_blocking(move || {
        xhape_project::read_meta(&path).map_or(ProjectMode::default(), |meta| meta.mode)
    })
    .await
    .unwrap_or_default()
}

fn current_mode(session: &SharedSession) -> ProjectMode {
    if session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_vj()
    {
        ProjectMode::Vj
    } else {
        ProjectMode::Timeline
    }
}

/// Replaces the launcher with the welcome window, or straight with the editor when the OS asked
/// Xhape to open a file.
#[tauri::command]
pub async fn window_show_welcome(
    app: AppHandle,
    pending: State<'_, PendingOpen>,
    store: State<'_, SharedRecoveries>,
) -> Result<(), String> {
    let dir = store.dir.clone();
    let recoveries =
        tauri::async_runtime::spawn_blocking(move || xhape_project::recovery::list(&dir))
            .await
            .map_err(|err| err.to_string())?;
    // Even an unreadable record is offered for discard. Failure to read the directory is nonfatal.
    if recoveries.is_ok_and(|entries| !entries.is_empty()) {
        build(&app, WELCOME, "/")?;
        close(&app, LAUNCHER);
        return Ok(());
    }
    match pending.path() {
        Some(path) => build(
            &app,
            EDITOR,
            &editor_url(Some(&path), opening_mode(&path).await, None),
        )?,
        None => build(&app, WELCOME, "/")?,
    };
    pending.take();
    close(&app, LAUNCHER);
    Ok(())
}

/// Replaces the welcome window with the editor, which opens `path` or starts a new show of the
/// kind `mode` (a timeline show when absent), or from the VJ template `template`.
#[expect(
    clippy::too_many_arguments,
    reason = "injected state and arguments of a command"
)]
#[tauri::command]
pub async fn window_open_editor(
    app: AppHandle,
    session: State<'_, SharedSession>,
    output: State<'_, SharedOutput>,
    pending: State<'_, PendingOpen>,
    store: State<'_, SharedRecoveries>,
    path: Option<PathBuf>,
    use_pending: Option<bool>,
    mode: Option<ProjectMode>,
    template: Option<String>,
) -> Result<(), String> {
    if app.get_webview_window(EDITOR).is_some() {
        return Err("the editor is already open".into());
    }
    // Only a reload of the same editor may restore its document. A new window must honor `path`.
    recovery::transition(&session, &store, |s| {
        s.clear();
        Ok(())
    })
    .await
    .map_err(|err| err.to_string())?;
    release(&output).await;
    let requested = pending.path();
    let path = if use_pending == Some(true) {
        requested
    } else {
        path
    };
    let mode = match &path {
        Some(path) => opening_mode(path).await,
        None => mode.unwrap_or_default(),
    };
    build(
        &app,
        EDITOR,
        &editor_url(path.as_deref(), mode, template.as_deref()),
    )?;
    pending.take();
    close(&app, WELCOME);
    Ok(())
}

/// Replaces the editor with the welcome window after its frontend has resolved unsaved changes.
#[tauri::command]
pub async fn window_close_editor(
    app: AppHandle,
    session: State<'_, SharedSession>,
    store: State<'_, SharedRecoveries>,
    voice: State<'_, std::sync::Arc<crate::voice_commands::VoiceState>>,
) -> Result<(), String> {
    // Leaving the editor closes the project: a locked show stays where it is.
    session
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .ensure_editable()
        .map_err(|e| match e {
            // The code of a locked show is a message key the window translates.
            xhape_project::ProjectError::Invalid(code) => code,
            other => other.to_string(),
        })?;
    let _voice_transition = voice.begin_transition().map_err(|e| e.to_string())?;
    build(&app, WELCOME, "/")?;
    recovery::transition(&session, &store, |s| {
        s.clear();
        Ok(())
    })
    .await
    .map_err(|err| err.to_string())?;
    close(&app, EDITOR);
    Ok(())
}

#[tauri::command]
pub async fn window_restore_recovery(
    app: AppHandle,
    session: State<'_, SharedSession>,
    store: State<'_, SharedRecoveries>,
    pending: State<'_, PendingOpen>,
    id: String,
) -> Result<(), String> {
    if app.get_webview_window(EDITOR).is_some() {
        return Err("the editor is already open".into());
    }
    recovery::restore(&session, &store, id)
        .await
        .map_err(|err| err.to_string())?;
    if let Err(err) = build(
        &app,
        EDITOR,
        &editor_url(None, current_mode(&session), None),
    ) {
        recovery::abandon(&session, &store)
            .await
            .map_err(|error| error.to_string())?;
        return Err(err);
    }
    pending.take();
    close(&app, WELCOME);
    Ok(())
}

#[tauri::command]
pub async fn window_open_original(
    app: AppHandle,
    session: State<'_, SharedSession>,
    store: State<'_, SharedRecoveries>,
    pending: State<'_, PendingOpen>,
    id: String,
) -> Result<(), String> {
    if app.get_webview_window(EDITOR).is_some() {
        return Err("the editor is already open".into());
    }
    let dir = store.dir.clone();
    let record_id = id.clone();
    let (original, _lease) = tauri::async_runtime::spawn_blocking(move || {
        let lease = xhape_project::recovery::claim(&dir, &record_id)?;
        let original = xhape_project::recovery::read(&dir, &record_id)?
            .document
            .path
            .ok_or_else(|| {
                xhape_project::ProjectError::Invalid("the project has never been saved".into())
            })?;
        Ok::<_, xhape_project::ProjectError>((original, lease))
    })
    .await
    .map_err(|err| err.to_string())?
    .map_err(|err| err.to_string())?;
    let recent = original.clone();
    recovery::transition(&session, &store, move |s| s.open(&original))
        .await
        .map_err(|err| err.to_string())?;
    build(
        &app,
        EDITOR,
        &editor_url(None, current_mode(&session), None),
    )?;
    crate::recents::remember(&app, &recent);
    let dir = store.dir.clone();
    tauri::async_runtime::spawn_blocking(move || xhape_project::recovery::remove(&dir, &id))
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
    pending.take();
    close(&app, WELCOME);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_arg_should_pick_an_existing_project() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder.xhape");
        std::fs::create_dir(&folder).unwrap();
        for name in ["Show.xhape", "Show.XHAPE"] {
            let show = dir.path().join(name);
            std::fs::write(&show, b"").unwrap();
            let args = [
                "--flag",
                "notes.txt",
                "missing.xhape",
                folder.to_str().unwrap(),
                show.to_str().unwrap(),
            ]
            .map(OsString::from);

            assert_eq!(project_arg(args), Some(show));
        }
    }

    #[test]
    fn encode_component_should_escape_what_a_query_string_cannot_carry() {
        let path = Path::new("/home/ana/My Show & Co/día #1.xhape");

        assert_eq!(
            encode_component(path),
            "%2Fhome%2Fana%2FMy%20Show%20%26%20Co%2Fd%C3%ADa%20%231.xhape"
        );
    }

    #[test]
    fn editor_url_carries_project_intent_through_the_mode_route() {
        assert_eq!(editor_url(None, ProjectMode::Timeline, None), "/cue");
        assert_eq!(
            editor_url(None, ProjectMode::Vj, Some("vj-template")),
            "/vj?template=vj-template"
        );
        assert_eq!(
            editor_url(Some(Path::new("my & show.xhape")), ProjectMode::Vj, None),
            "/vj?open=my%20%26%20show.xhape"
        );
    }
}
