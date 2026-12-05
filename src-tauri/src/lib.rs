use std::sync::Arc;

mod analysis;
mod audio_commands;
mod commands;
mod control;
mod device_commands;
mod diagnostics;
mod drop_commands;
mod export_commands;
mod graph_commands;
mod graphics;
mod live_commands;
mod media_commands;
mod media_progress;
mod modulation;
mod osc_api;
mod preferences;
mod recents;
mod recovery;
mod show_commands;
mod snapshot;
mod startup;
mod timecode_in;
mod transport_commands;
mod update_commands;
mod video_commands;
mod video_output;
mod vj_audio;
mod vj_commands;
mod vj_control;
mod vj_hardware;
mod vj_layout_commands;
mod vj_library_commands;
mod vj_link;
mod vj_media_tempos;
mod vj_osc_feedback;
mod vj_presets_commands;
mod vj_record;
mod vj_stream;
mod voice_commands;
mod voice_jobs;
mod watch;
mod windows;

/// WSLg's Wayland compositor places every window itself and ignores the position an app asks for,
/// so the windows would not open centred. Its X11 server honours it.
#[cfg(target_os = "linux")]
fn prefer_x11_under_wsl() {
    use std::env::{set_var, var_os};

    if var_os("WSL_DISTRO_NAME").is_some() && var_os("GDK_BACKEND").is_none() {
        // SAFETY: called first thing in `run`, before any thread exists.
        unsafe { set_var("GDK_BACKEND", "x11") };
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    prefer_x11_under_wsl();
    // Before the first window: the webview reads these once, when it starts.
    graphics::apply_early();

    let analysis = analysis::SharedAnalysis::default();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update_commands::PendingUpdate::default())
        .manage(graph_commands::Preview::default())
        .manage(graph_commands::Thumbnails::default())
        .manage(commands::SharedSession::default())
        .manage(watch::Watches::default())
        .manage(vj_commands::frames::FrameStreams::default())
        .manage(preferences::Store::default())
        .manage(std::sync::Arc::new(voice_commands::VoiceState::default()))
        .manage(xhape_audio::SharedAudio::default())
        .manage(transport_commands::SharedOutput::default())
        .manage(video_output::SharedVideoOutput::default())
        .manage(vj_record::SharedRecording::default())
        .manage(vj_commands::SharedGrid::default())
        .manage(Arc::clone(&analysis))
        .manage(Arc::new(modulation::Modulation::new(analysis)))
        .manage(video_commands::shared_probes())
        .manage(control::SharedControl::default())
        .manage(timecode_in::SharedTimecodeIn::default())
        .manage(windows::PendingOpen::from_args(std::env::args_os().skip(1)))
        .manage(windows::GraphWindow::default())
        .manage(windows::AdvancedOutputWindow::default())
        .setup(move |app| {
            recovery::start(app.handle())?;
            diagnostics::start(app.handle());
            log::info!("{}", graphics::describe());
            if let Err(err) = video_commands::video_cache(app.handle()) {
                log::warn!("no video cache folder: {err}");
            }
            // The fonts a text block can use, read before the first one is drawn.
            xhape_text::warm();
            analysis::start(app.handle());
            modulation::start(app.handle());
            vj_link::start(app.handle());
            vj_osc_feedback::start(app.handle());
            let app = app.handle().clone();
            let video = app.clone();
            tauri::async_runtime::spawn_blocking(move || control::start(&app));
            // Follows the project's screens for as long as the app runs.
            let _ = std::thread::Builder::new()
                .name("xhape-video-screens".into())
                .spawn(move || video_output::restore(&video));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            graph_commands::graph_catalog,
            graph_commands::graph_copy_preset,
            graph_commands::graph_template,
            graph_commands::graph_project,
            graph_commands::graph_patches,
            graph_commands::graph_media_assets,
            graph_commands::graph_active,
            graph_commands::graph_validate,
            graph_commands::graph_canvas_edit,
            graph_commands::graph_connectable,
            graph_commands::graph_view,
            graph_commands::graph_macros,
            graph_commands::graph_macro_save,
            graph_commands::graph_macro_rename,
            graph_commands::graph_macro_remove,
            graph_commands::graph_thumbnail,
            graph_commands::graph_preview,
            graph_commands::graph_import,
            graph_commands::graph_export,
            graph_commands::graph_save,
            graph_commands::graph_remove,
            graph_commands::graph_activate,
            graph_commands::graph_deactivate,
            update_commands::update_check,
            update_commands::update_install,
            voice_commands::provider::voice_key_status,
            voice_commands::provider::voice_key_set,
            voice_commands::provider::voice_key_delete,
            voice_commands::provider::voice_list,
            voice_commands::operator::operator_views,
            voice_commands::operator::operator_preflight,
            voice_commands::operator::operator_edit,
            voice_commands::jobs::voice_generate,
            voice_commands::jobs::voice_commit,
            voice_commands::jobs::voice_jobs,
            voice_commands::jobs::voice_import,
            voice_commands::recording::voice_inputs,
            voice_commands::recording::voice_record_start,
            voice_commands::recording::voice_record_watch,
            voice_commands::recording::voice_record_stop,
            voice_commands::recording::voice_record_cancel,
            voice_commands::recording::voice_job_discard,
            voice_commands::activity::voice_activity,
            voice_commands::activity::voice_cache,
            voice_commands::activity::operator_freeze,
            voice_commands::preview::voice_test_output,
            voice_commands::preview::voice_job_preview,
            voice_commands::jobs::voice_pending,
            voice_commands::jobs::voice_retry_save,
            voice_commands::preview::voice_preview,
            voice_commands::preview::voice_preview_stop,
            show_commands::show_state,
            show_commands::show_watch,
            show_commands::show_overview,
            show_commands::show_action,
            show_commands::show_edit,
            show_commands::show_control_add,
            commands::project_document,
            commands::project_sync,
            commands::clip_edit,
            commands::cue_edit,
            commands::dmx_edit,
            commands::item_edit,
            commands::items_edit,
            commands::marks_edit,
            commands::tempo_segments,
            commands::parse_timecode,
            commands::marker_step_at,
            commands::items_extent,
            commands::output_signal_edit,
            commands::audio_routing_edit,
            preferences::commands::preferences_get,
            preferences::commands::preferences_change,
            preferences::commands::preferences_resolve,
            commands::timeline_add,
            commands::timeline_rename,
            commands::timeline_remove,
            commands::timeline_select,
            commands::timeline_move,
            commands::timeline_set_timecode,
            commands::project_new,
            commands::project_open,
            commands::project_import_audio,
            commands::project_import_video,
            commands::project_import_vj_video,
            drop_commands::project_add_vj_media,
            commands::project_import_image,
            drop_commands::project_drop_timeline,
            drop_commands::project_drop_vj,
            commands::vj_edit,
            commands::vj_mappings_export,
            commands::vj_mappings_import,
            commands::vj_mappings_import_preview,
            commands::vj_preview,
            commands::vj_effect_catalog,
            commands::vj_fonts,
            commands::vj_capture_devices,
            commands::vj_capture_watch,
            vj_layout_commands::vj_layout_get,
            vj_layout_commands::vj_layout_move,
            vj_layout_commands::vj_layout_reorder,
            vj_layout_commands::vj_layout_activate,
            vj_layout_commands::vj_layout_close,
            vj_layout_commands::vj_layout_open,
            vj_layout_commands::vj_layout_resize,
            vj_layout_commands::vj_layout_equalize,
            vj_layout_commands::vj_layout_set_monitor,
            vj_layout_commands::vj_layout_set_clip_size,
            vj_layout_commands::vj_layout_apply,
            vj_layout_commands::vj_layout_save,
            vj_layout_commands::vj_layout_rename,
            vj_layout_commands::vj_layout_delete,
            vj_layout_commands::vj_layout_reset,
            vj_presets_commands::vj_presets_list,
            vj_presets_commands::vj_preset_save,
            vj_presets_commands::vj_preset_rename,
            vj_presets_commands::vj_preset_delete,
            vj_presets_commands::vj_preset_apply,
            vj_presets_commands::vj_templates_list,
            vj_presets_commands::vj_template_save,
            vj_presets_commands::vj_template_rename,
            vj_presets_commands::vj_template_delete,
            vj_presets_commands::vj_template_new,
            vj_commands::launch::vj_launch,
            vj_commands::beat::vj_lights_preset,
            vj_commands::launch::vj_launch_column,
            vj_commands::launch::vj_launch_group_column,
            vj_commands::launch::vj_scrub,
            vj_commands::launch::vj_cue,
            vj_commands::launch::vj_release,
            vj_commands::launch::vj_stop,
            vj_commands::launch::vj_crossfader,
            vj_commands::launch::vj_crossfader_reset,
            vj_commands::launch::vj_master,
            vj_commands::launch::vj_toggle_blackout,
            vj_commands::beat::vj_play_watch,
            vj_hardware::vj_hardware_watch,
            watch::watch_stop,
            vj_record::vj_record_start,
            vj_record::vj_record_stop,
            vj_record::vj_record_watch,
            vj_commands::beat::vj_beat,
            vj_control::vj_learn,
            vj_commands::frames::vj_frames_watch,
            vj_commands::frames::vj_frames_ready,
            vj_commands::frames::vj_frames_stop,
            modulation::vj_modulation_values,
            analysis::vj_analysis_levels,
            video_commands::video_probe,
            video_commands::video_clip_edit,
            video_commands::video_thumbnails,
            video_commands::vj_find_media,
            video_commands::vj_media_hover,
            vj_library_commands::vj_media_library,
            vj_library_commands::vj_library_hover,
            video_commands::video_sound,
            vj_audio::vj_prepare_sound,
            video_commands::video_mapping_edit,
            video_commands::video_mapping_preview,
            video_commands::video_mapping_transform,
            video_commands::video_screen_edit,
            video_commands::video_composition_set,
            video_commands::video_hap_available,
            video_commands::video_convert_hap,
            video_commands::video_convert_cancel,
            video_commands::project_replace_video,
            media_commands::media_list,
            media_commands::media_relink,
            media_commands::media_search_folder,
            media_commands::media_collect,
            video_commands::video_mask_edit,
            video_output::card::video_output_pattern,
            video_output::card::video_card_preview,
            video_output::card::video_card_base,
            video_output::menu::video_output_watch,
            video_output::menu::video_output_toggle,
            video_output::menu::video_output_fullscreen,
            video_output::menu::video_output_snapshot,
            video_output::outputs::video_output_status_watch,
            video_commands::video_output_preset_export,
            video_commands::video_output_preset_import,
            commands::project_save,
            commands::project_set_autosave,
            recovery::recovery_list,
            recovery::recovery_discard,
            recovery::project_close,
            windows::window_restore_recovery,
            windows::window_open_original,
            commands::project_delete,
            recents::recents_list,
            recents::recents_forget,
            startup::startup_run,
            windows::window_show_welcome,
            windows::window_pending_path,
            windows::window_open_editor,
            windows::window_close_editor,
            windows::window_open_graph,
            windows::window_close_graph,
            windows::window_open_advanced_output,
            windows::window_close_advanced_output,
            audio_commands::audio_analyze,
            audio_commands::audio_detect_bpm,
            device_commands::devices_list_hosts,
            device_commands::devices_list_audio,
            device_commands::devices_list_midi,
            device_commands::devices_find_audio,
            device_commands::devices_find_midi,
            control::commands::control_get,
            control::commands::control_watch,
            timecode_in::timecode_in_status,
            timecode_in::timecode_in_close,
            timecode_in::timecode_midi_inputs,
            control::commands::control_set,
            control::commands::control_learn,
            control::commands::control_key,
            graphics::graphics_get,
            graphics::graphics_set,
            graphics::graphics_restart,
            diagnostics::diagnostics_open_log_dir,
            diagnostics::diagnostics_export,
            export_commands::cue_sheet_export,
            live_commands::live_cues,
            live_commands::live_state,
            live_commands::live_search,
            live_commands::show_lock_get,
            live_commands::show_lock_set,
            live_commands::midi_panic,
            export_commands::ltc_export,
            transport_commands::setup::output_start,
            transport_commands::setup::output_attach,
            transport_commands::setup::output_set_clips,
            transport_commands::setup::output_reconfigure,
            transport_commands::setup::output_set_track_gain,
            transport_commands::setup::output_set_tempo,
            transport_commands::playback::output_stop,
            transport_commands::playback::transport_play,
            transport_commands::playback::transport_pause,
            transport_commands::playback::transport_stop,
            transport_commands::playback::transport_seek,
            transport_commands::playback::transport_position,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // A recording is finished before the app goes, or its file has no trailer.
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) {
                vj_record::shutdown(app);
            }
            if let tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Destroyed,
                ..
            } = &event
            {
                video_output::window_gone(app, label);
                windows::window_gone(app, label);
            }
            // macOS passes the opened file in an event, not on the command line. Once the launcher
            // is past, the editor is already up and replacing it could lose unsaved work.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = event {
                use tauri::Manager;

                if let Some(path) = urls.iter().find_map(|url| url.to_file_path().ok()) {
                    app.state::<windows::PendingOpen>().set(path);
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = event;
        });
}
