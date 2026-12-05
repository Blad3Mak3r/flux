use super::*;

fn read<T>(app: &AppHandle, state: &Store, get: impl FnOnce(&Preferences) -> T) -> T {
    let mut guard = state.0.lock().unwrap_or_else(PoisonError::into_inner);
    get(guard.get_or_insert_with(|| {
        file(app)
            .map(|p| load(&p))
            .unwrap_or_else(|error| Preferences {
                warning: Some(error),
                ..Default::default()
            })
    }))
}

/// What the audio analysis listens to now, loading the preferences if they are not yet.
pub fn analysis_source(app: &AppHandle) -> AnalysisSource {
    read(app, &app.state::<Store>(), |prefs| {
        prefs.analysis.clone().unwrap_or_default()
    })
}

pub(crate) fn timecode_inputs(app: &AppHandle) -> (Option<Microphone>, Option<String>) {
    read(app, &app.state::<Store>(), |prefs| {
        (prefs.ltc_in.clone(), prefs.mtc_in.clone())
    })
}

impl Preferences {
    /// What the window is sent: these preferences with the keys every action has now.
    pub(super) fn sent(mut self) -> Self {
        self.keymap = xhape_project::keymap::view(&self.shortcuts);
        self
    }
}

#[tauri::command]
pub fn preferences_get(app: AppHandle, state: State<'_, Store>) -> Result<Preferences, String> {
    Ok(read(&app, &state, Clone::clone).sent())
}

#[tauri::command]
pub fn preferences_change(
    app: AppHandle,
    state: State<'_, Store>,
    change: Change,
) -> Result<Preferences, String> {
    let path = file(&app)?;
    let mut guard = state.0.lock().unwrap_or_else(PoisonError::into_inner);
    let current = guard.get_or_insert_with(|| load(&path));
    let mut next = current.clone();
    next.apply(change)?;
    next.warning = None;
    save(&path, &next)?;
    next.revision = current.revision + 1;
    *current = next.clone();
    let next = next.sent();
    let _ = app.emit("preferences-changed", &next);
    Ok(next)
}

#[derive(Serialize)]
pub struct ResolvedOutputs {
    choices: Vec<xhape_project::routing::AudioChoice>,
    live: OutputConfig,
    edit: OutputConfig,
    audition: bool,
}

#[tauri::command]
pub fn preferences_resolve(
    app: AppHandle,
    state: State<'_, Store>,
    project: xhape_project::Project,
    session: State<'_, crate::commands::SharedSession>,
) -> Result<ResolvedOutputs, String> {
    project.validate().map_err(|e| e.to_string())?;
    let timeline = session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .active_timeline(&project)
        .map_err(|e| e.to_string())?
        .clone();
    let prefs = preferences_get(app, state)?;
    let audition = prefs.preview.is_some();
    Ok(ResolvedOutputs {
        choices: xhape_project::routing::choices(&project),
        live: prefs.resolve_project(&project, &timeline, false),
        edit: prefs.resolve_project(&project, &timeline, audition),
        audition,
    })
}
