use super::*;

#[test]
fn starting_grid_should_be_a_valid_vj_project() {
    let (project, _) = vj_project();
    assert_eq!(project.vj.layers.len(), DEFAULT_LAYERS);
    assert_eq!(project.vj.decks.len(), 1);
    assert_eq!(
        project.vj.shown_deck().unwrap().columns.len(),
        DEFAULT_COLUMNS
    );
    project.validate().unwrap();
}

#[test]
fn a_timeline_project_should_have_no_grid() {
    let mut project = video_project();
    assert!(apply(&mut project, VjOp::AddLayer { global: false }, ids()).is_err());
    project.vj = Vj::starting(ids());
    assert!(project.validate().is_err());
}

#[test]
fn a_vj_project_should_need_its_grid_and_a_shown_deck() {
    let (mut project, _) = vj_project();
    project.vj.deck = "nope".into();
    assert!(project.validate().is_err());
    project.vj = Vj::default();
    assert!(project.validate().is_err());
}

#[test]
fn a_global_layer_should_keep_its_clips_in_slots_across_decks() {
    let (mut project, mut new_id) = vj_project();
    run(&mut project, VjOp::AddLayer { global: true }, &mut new_id); // g13
    place(&mut project, "g13", "g7", &mut new_id); // slot 2
    let clip = &project.vj.layers[3].clips[0];
    assert_eq!((clip.column.as_deref(), clip.slot), (None, Some(2)));

    run(&mut project, VjOp::AddDeck, &mut new_id); // g15, columns g16 to g23
    assert_eq!(project.vj.deck, "g15");
    place(&mut project, "g13", "g18", &mut new_id); // slot 2 again, from the other deck
    assert_eq!(project.vj.layers[3].clips.len(), 1);
    assert_eq!(project.vj.column_clips("g18").count(), DEFAULT_LAYERS);
}

#[test]
fn remove_deck_should_take_its_clips_and_show_another_deck() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // g13
    run(&mut project, VjOp::AddDeck, &mut new_id); // g14
    run(
        &mut project,
        VjOp::SelectDeck { deck: "g4".into() },
        &mut new_id,
    );
    run(
        &mut project,
        VjOp::RemoveDeck { deck: "g4".into() },
        &mut new_id,
    );
    assert_eq!(project.vj.deck, "g14");
    assert!(project.vj.layers[0].clips.is_empty());
    let op = VjOp::RemoveDeck { deck: "g14".into() };
    assert!(apply(&mut project, op, &mut new_id).is_err());
}

#[test]
fn remove_column_should_take_its_clips_and_keep_the_last_column() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    run(
        &mut project,
        VjOp::RemoveColumn {
            column: "g5".into(),
        },
        &mut new_id,
    );
    assert!(project.vj.layers[0].clips.is_empty());
    project.vj.decks[0].columns.truncate(1);
    let last = project.vj.decks[0].columns[0].id.clone();
    let op = VjOp::RemoveColumn { column: last };
    assert!(apply(&mut project, op, &mut new_id).is_err());
}

#[test]
fn move_layer_should_clamp_the_place() {
    let (mut project, mut new_id) = vj_project();
    let op = VjOp::MoveLayer {
        layer: "g1".into(),
        to: 99,
    };
    run(&mut project, op, &mut new_id);
    let order: Vec<_> = project.vj.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(order, ["g2", "g3", "g1"]);
}

#[test]
fn a_collapsed_layer_should_be_kept_in_the_file_and_unfold_again() {
    let (mut project, mut new_id) = vj_project();
    let collapse = |on| VjOp::LayerCollapse {
        layer: "g1".into(),
        on,
    };
    run(&mut project, collapse(true), &mut new_id);
    let json = serde_json::to_string(&project.vj.layers[0]).unwrap();
    assert!(json.contains(r#""collapsed":true"#), "{json}");
    run(&mut project, collapse(false), &mut new_id);
    let json = serde_json::to_string(&project.vj.layers[0]).unwrap();
    assert!(!json.contains("collapsed"), "absent when unfolded: {json}");
}

#[test]
fn the_tempo_should_be_set_nudged_scaled_and_kept_in_range() {
    let (mut project, mut new_id) = vj_project();
    let bpm = |p: &Project| p.timelines[0].tempo.bpm;
    run(&mut project, VjOp::SetBpm { bpm: 128.456 }, &mut new_id);
    assert_eq!(bpm(&project), 128.46);
    run(&mut project, VjOp::NudgeBpm { by: -1.0 }, &mut new_id);
    assert_eq!(bpm(&project), 127.46);
    run(&mut project, VjOp::ScaleBpm { factor: 0.5 }, &mut new_id);
    assert_eq!(bpm(&project), 63.73);
    run(&mut project, VjOp::ScaleBpm { factor: 100.0 }, &mut new_id);
    assert_eq!(bpm(&project), MAX_BPM);
    let nan = VjOp::SetBpm { bpm: f64::NAN };
    assert!(apply(&mut project, nan, &mut new_id).is_err());
}

#[test]
fn tapping_should_give_the_tempo_of_the_last_run_of_taps() {
    assert_eq!(tapped_bpm(&[]), None);
    assert_eq!(tapped_bpm(&[1000.0]), None);
    // Half a second apart is 120 BPM; the tap long before starts no run with them.
    assert_eq!(
        tapped_bpm(&[0.0, 5000.0, 5500.0, 6000.0, 6500.0]),
        Some(120.0)
    );
    let (mut project, mut new_id) = vj_project();
    let taps = VjOp::TapBpm {
        taps: vec![0.0, 400.0, 800.0],
    };
    run(&mut project, taps, &mut new_id);
    assert_eq!(project.timelines[0].tempo.bpm, 150.0);
}

#[test]
fn the_clock_source_should_be_kept_in_the_file() {
    let (mut project, mut new_id) = vj_project();
    let json = serde_json::to_string(&project.vj).unwrap();
    assert!(!json.contains("clock"), "internal is absent: {json}");
    let ltc = VjOp::SetClock {
        source: ClockSource::Ltc,
    };
    run(&mut project, ltc, &mut new_id);
    let json = serde_json::to_string(&project.vj).unwrap();
    assert!(json.contains(r#""clock":"ltc""#), "{json}");
}

#[test]
fn link_should_be_kept_in_the_file_only_while_on() {
    let (mut project, mut new_id) = vj_project();
    assert!(!serde_json::to_string(&project.vj).unwrap().contains("link"));
    run(&mut project, VjOp::SetLink { on: true }, &mut new_id);
    let json = serde_json::to_string(&project.vj).unwrap();
    assert!(json.contains(r#""link":true"#), "{json}");
}

#[test]
fn rename_should_take_an_empty_name_back_to_the_default() {
    let (mut project, mut new_id) = vj_project();
    for (name, expected) in [(" Intro ", Some("Intro")), ("  ", None)] {
        let op = VjOp::RenameLayer {
            layer: "g1".into(),
            name: name.into(),
        };
        run(&mut project, op, &mut new_id);
        assert_eq!(project.vj.layers[0].name.as_deref(), expected);
    }
}

#[test]
fn validate_should_refuse_a_slot_on_a_deck_layer() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    project.vj.layers[0].clips[0].put(Cell::Slot(0));
    assert!(project.validate().is_err());
}

#[test]
fn validate_should_refuse_cue_content_in_a_vj_show() {
    let (project, _) = vj_project();
    let mut with_track = project.clone();
    with_track.timelines[0].tracks = video_project().timelines[0].tracks.clone();
    assert!(with_track.validate().is_err());
    let mut two = project.clone();
    two.timelines
        .push(Timeline::new("Other", crate::FrameRate::Fps25));
    assert!(two.validate().is_err());
}

#[test]
fn json_should_leave_out_a_timeline_project_without_a_grid() {
    let value = serde_json::to_value(video_project()).unwrap();
    assert!(value.get("mode").is_none());
    assert!(value.get("vj").is_none());
}

#[test]
fn json_should_round_trip_a_grid() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    let layer = &mut project.vj.layers[0];
    layer.crossfade = Some(Side::B);
    layer.blend = Blend::Screen;
    layer.transition = 1.5;
    layer.clips[0].playback = Playback::PingPong;
    layer.clips[0].trigger = Trigger::Piano;
    let json = serde_json::to_string(&project).unwrap();
    assert!(json.contains(r#""mode":"vj""#));
    assert!(json.contains(r#""trigger":"piano""#));
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back, project);
}

#[test]
fn used_assets_should_count_the_clips_of_the_grid() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    assert!(project.used_assets().contains("v1"));
}

fn video(asset: &str) -> DropSource {
    DropSource::Video {
        asset: asset.into(),
    }
}

fn drop_op(sources: Vec<DropSource>, layer: &str, at: DropAt) -> VjOp {
    VjOp::DropClips {
        sources,
        layer: layer.into(),
        at,
    }
}

fn column_ids(project: &Project) -> Vec<String> {
    let deck = project.vj.shown_deck().unwrap();
    deck.columns.iter().map(|c| c.id.clone()).collect()
}

/// The column (or slot) of each clip of layer `at`, in the order of the deck.
fn filled(project: &Project, at: usize) -> Vec<usize> {
    let columns = column_ids(project);
    let mut places: Vec<usize> = project.vj.layers[at]
        .clips
        .iter()
        .filter_map(|clip| match clip.cell()? {
            Cell::Column(c) => columns.iter().position(|id| *id == c),
            Cell::Slot(slot) => Some(slot),
        })
        .collect();
    places.sort_unstable();
    places
}

#[test]
fn dropping_on_a_cell_should_fill_rightward_replacing_what_is_there() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g7", &mut new_id); // column 2
    let at = DropAt::Cell {
        column: "g6".into(),
    }; // column 1
    run(
        &mut project,
        drop_op(vec![video("v1"), video("v1"), video("v1")], "g1", at),
        &mut new_id,
    );
    assert_eq!(filled(&project, 0), [1, 2, 3]);
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS);
}

#[test]
fn dropping_past_the_last_column_should_append_columns() {
    let (mut project, mut new_id) = vj_project();
    let at = DropAt::Cell {
        column: "g11".into(),
    }; // column 6 of 8
    run(
        &mut project,
        drop_op(vec![video("v1"); 4].into_iter().collect(), "g1", at),
        &mut new_id,
    );
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS + 2);
    assert_eq!(filled(&project, 0), [6, 7, 8, 9]);
    assert!(
        project.vj.shown_deck().unwrap().columns[8].name.is_none(),
        "new columns have the default name"
    );
}

#[test]
fn dropping_at_the_end_should_append_one_column_per_source() {
    let (mut project, mut new_id) = vj_project();
    run(
        &mut project,
        drop_op(vec![video("v1"), video("v1")], "g2", DropAt::End),
        &mut new_id,
    );
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS + 2);
    assert_eq!(filled(&project, 1), [8, 9]);
}

#[test]
fn dropping_before_a_column_should_insert_columns_and_shift_global_slots() {
    let (mut project, mut new_id) = vj_project();
    run(&mut project, VjOp::AddLayer { global: true }, &mut new_id); // g13
    place(&mut project, "g13", "g6", &mut new_id); // slot 1
    place(&mut project, "g13", "g9", &mut new_id); // slot 4
    place(&mut project, "g1", "g7", &mut new_id); // column 2 of g1
    let before = column_ids(&project);

    let at = DropAt::Before {
        column: "g8".into(),
    }; // column 3
    run(
        &mut project,
        drop_op(vec![video("v1"), video("v1")], "g1", at),
        &mut new_id,
    );

    let after = column_ids(&project);
    assert_eq!(after.len(), before.len() + 2);
    // The old columns keep their order around the two new ones.
    assert_eq!(after[..3], before[..3]);
    assert_eq!(after[5..], before[3..]);
    assert_eq!(filled(&project, 0), [2, 3, 4]);
    // The global clips stay under the same columns: slot 1 stays, slot 4 moves to 6.
    assert_eq!(filled(&project, 3), [1, 6]);
}

#[test]
fn dropping_more_columns_than_a_deck_holds_should_change_nothing() {
    let (mut project, mut new_id) = vj_project();
    let sources = vec![video("v1"); MAX_COLUMNS - DEFAULT_COLUMNS + 1];
    let before = project.clone();
    let op = drop_op(sources, "g1", DropAt::End);
    assert!(apply(&mut project, op, &mut new_id).is_err());
    assert_eq!(project, before);

    let fits = vec![video("v1"); MAX_COLUMNS - DEFAULT_COLUMNS];
    run(&mut project, drop_op(fits, "g1", DropAt::End), &mut new_id);
    assert_eq!(column_ids(&project).len(), MAX_COLUMNS);
}

#[test]
fn dropping_an_unknown_asset_or_layer_should_be_refused() {
    let (mut project, mut new_id) = vj_project();
    let before = project.clone();
    for op in [
        drop_op(vec![video("nope")], "g1", DropAt::End),
        drop_op(vec![video("v1")], "nope", DropAt::End),
        drop_op(
            vec![video("v1")],
            "g1",
            DropAt::Before {
                column: "nope".into(),
            },
        ),
    ] {
        assert!(apply(&mut project, op, &mut new_id).is_err());
    }
    assert_eq!(project, before);
}

#[test]
fn moving_a_clip_into_an_inserted_column_should_leave_its_old_cell_empty() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // g13 in column 0
    let at = DropAt::Before {
        column: "g7".into(),
    };
    let op = drop_op(vec![DropSource::Clip { clip: "g13".into() }], "g1", at);
    run(&mut project, op, &mut new_id);
    assert_eq!(project.vj.layers[0].clips.len(), 1);
    assert_eq!(filled(&project, 0), [2]);
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS + 1);
}

#[test]
fn dropping_a_generator_should_place_a_new_generator_clip() {
    let (mut project, mut new_id) = vj_project();
    let generator = Generator::Solid {
        colour: "#ff0000".into(),
    };
    let source = DropSource::Generator { generator };
    let at = DropAt::Cell {
        column: "g5".into(),
    };
    run(&mut project, drop_op(vec![source], "g1", at), &mut new_id);
    assert!(project.vj.layers[0].clips[0].generator.is_some());
}

#[test]
fn dropping_a_graph_in_a_gap_copies_its_duration() {
    let (mut project, mut new_id) = vj_project();
    let mut patch = crate::graph::generator_presets()[0].clone();
    patch.id = "custom-generator".into();
    patch.duration = 12.5;
    let generator = Generator::Graph {
        patch: patch.id.clone(),
        values: Default::default(),
    };
    project.vj.graphs.patches.push(patch);
    let source = DropSource::Generator {
        generator: generator.clone(),
    };
    let at = DropAt::Before {
        column: "g5".into(),
    };
    run(&mut project, drop_op(vec![source], "g1", at), &mut new_id);
    let clip = &project.vj.layers[0].clips[0];
    assert_eq!(clip.generator.as_ref(), Some(&generator));
    assert_eq!(clip.duration, 12.5);
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS + 1);
}

#[test]
fn dropping_a_missing_graph_does_not_insert_a_column() {
    let (mut project, mut new_id) = vj_project();
    let source = DropSource::Generator {
        generator: Generator::Graph {
            patch: "missing".into(),
            values: Default::default(),
        },
    };
    let op = drop_op(vec![source], "g1", DropAt::End);
    assert!(apply(&mut project, op, &mut new_id).is_err());
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS);
    assert!(project.vj.layers[0].clips.is_empty());
}

#[test]
fn a_drop_should_read_from_json() {
    let op: VjOp = serde_json::from_str(
        r#"{"op":"dropClips","layer":"l","at":{"kind":"before","column":"c"},
            "sources":[{"kind":"video","asset":"a"},{"kind":"clip","clip":"k"}]}"#,
    )
    .unwrap();
    assert_eq!(
        op,
        drop_op(
            vec![video("a"), DropSource::Clip { clip: "k".into() }],
            "l",
            DropAt::Before { column: "c".into() }
        )
    );
}

fn copy_op(clip: Clip, column: &str) -> VjOp {
    let at = DropAt::Cell {
        column: column.into(),
    };
    drop_op(
        vec![DropSource::Copy {
            clip: Box::new(clip),
        }],
        "g1",
        at,
    )
}

#[test]
fn a_copy_should_get_new_ids_and_its_knobs_should_follow_them() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // clip g13
    add_effect(
        &mut project,
        EffectTarget::Clip("g13".into()),
        "blur",
        &mut new_id,
    ); // g14
    let link = VjOp::DashboardLink {
        scope: Scope::Clip { clip: "g13".into() },
        knob: 0,
        target: Target::EffectParam {
            effect: "g14".into(),
            param: "radius".into(),
        },
        min: None,
        max: None,
    };
    run(&mut project, link, &mut new_id);
    let original = project.vj.layers[0].clips[0].clone();
    run(&mut project, copy_op(original.clone(), "g7"), &mut new_id);
    let copy = project.vj.layers[0]
        .clips
        .iter()
        .find(|c| c.column.as_deref() == Some("g7"))
        .unwrap();
    assert_ne!(copy.id, original.id);
    assert_ne!(copy.effects[0].id, original.effects[0].id);
    let Target::EffectParam { effect, .. } = &copy.dashboard[0].links[0].target else {
        unreachable!()
    };
    assert_eq!(*effect, copy.effects[0].id);
    // The original keeps its own.
    let kept = &project.vj.layers[0]
        .clips
        .iter()
        .find(|c| c.id == "g13")
        .unwrap();
    assert_eq!(kept.effects[0].id, "g14");
}

#[test]
fn a_copy_with_a_missing_asset_should_be_refused() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    let mut clip = project.vj.layers[0].clips[0].clone();
    clip.asset = "nope".into();
    let before = project.clone();
    let result = apply(&mut project, copy_op(clip, "g6"), &mut new_id);
    assert!(matches!(result, Err(ProjectError::MissingAsset(_))));
    assert_eq!(project, before);
}

#[test]
fn duplicate_should_fill_the_empty_cell_to_the_right() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    let op = VjOp::DuplicateClip { clip: "g13".into() };
    run(&mut project, op, &mut new_id);
    assert_eq!(filled(&project, 0), [0, 1]);
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS);
}

#[test]
fn duplicate_should_insert_a_column_when_the_right_cell_is_taken_or_last() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    place(&mut project, "g1", "g6", &mut new_id);
    let op = VjOp::DuplicateClip { clip: "g13".into() };
    run(&mut project, op, &mut new_id);
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS + 1);
    assert_eq!(filled(&project, 0), [0, 1, 2]);
    let last = column_ids(&project).last().unwrap().clone();
    place(&mut project, "g1", &last, &mut new_id);
    let id = project.vj.layers[0]
        .clips
        .iter()
        .find(|c| c.column.as_deref() == Some(&last))
        .unwrap()
        .id
        .clone();
    run(&mut project, VjOp::DuplicateClip { clip: id }, &mut new_id);
    assert_eq!(column_ids(&project).len(), DEFAULT_COLUMNS + 2);
    assert_eq!(filled(&project, 0).last(), Some(&(DEFAULT_COLUMNS + 1)));
}

#[test]
fn duplicate_should_work_on_a_global_layer() {
    let (mut project, mut new_id) = vj_project();
    run(&mut project, VjOp::AddLayer { global: true }, &mut new_id); // layer g13
    let op = VjOp::PlaceVideo {
        asset: "v1".into(),
        layer: "g13".into(),
        column: "g5".into(),
    };
    run(&mut project, op, &mut new_id);
    let id = project.vj.layers[3].clips[0].id.clone();
    run(&mut project, VjOp::DuplicateClip { clip: id }, &mut new_id);
    assert_eq!(filled(&project, 3), [0, 1]);
}

#[test]
fn video_bpm_is_validated_and_saved_with_the_asset() {
    let (mut project, mut new_id) = vj_project();
    let op = |value: &str| VjOp::SetVideoBpm {
        asset: "v1".into(),
        value: value.into(),
    };
    run(&mut project, op("127.456"), &mut new_id);
    assert_eq!(project.videos[0].bpm, Some(127.46));
    let json = serde_json::to_string(&project).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.videos[0].bpm, Some(127.46));
    assert!(apply(&mut project, op("NaN"), &mut new_id).is_err());
    assert!(apply(&mut project, op("10"), &mut new_id).is_err());
    run(&mut project, op(""), &mut new_id);
    assert_eq!(project.videos[0].bpm, None);
}

#[test]
fn a_look_only_preview_should_leave_the_sound_out() {
    let opacity = VjOp::LayerOpacity {
        layer: "g1".into(),
        value: 0.5,
    };
    let volume = VjOp::LayerVolume {
        layer: "g1".into(),
        value: 0.5,
    };
    assert!(opacity.is_look_only() && opacity.is_preview());
    assert!(!volume.is_look_only() && volume.is_preview());
}
