use super::*;

#[test]
fn legacy_clip_transform_fields_keep_their_shape_and_default_the_new_settings() {
    let raw = serde_json::json!({ "id": "clip", "scale": 2.0, "position": [0.25, 0.0] });
    let mut clip: Clip = serde_json::from_value(raw.clone()).unwrap();
    assert_eq!(clip.transform.scale, 2.0);
    assert_eq!(serde_json::to_value(&clip).unwrap(), raw);
    clip.transform.set(TransformField::Rotation, 90.0).unwrap();
    CropEdge::Left.set(&mut clip.crop, 0.25).unwrap();
    let value = serde_json::to_value(&clip).unwrap();
    assert_eq!(value["rotation"], 90.0);
    assert_eq!(value["crop"], serde_json::json!([0.25, 0.0, 0.0, 0.0]));
    assert_eq!(serde_json::from_value::<Clip>(value).unwrap(), clip);

    let layer = Layer::new("layer".into(), false);
    let mut raw = serde_json::to_value(&layer).unwrap();
    assert!(raw.get("transform").is_none());
    raw["transform"] = serde_json::json!({ "scaleX": 1.5 });
    let restored: Layer = serde_json::from_value(raw).unwrap();
    assert_eq!(restored.transform.scale_x, 1.5);
    assert_eq!(restored.transform.scale_y, 1.0);
}

#[test]
fn place_video_should_replace_the_clip_of_the_cell() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    place(&mut project, "g1", "g5", &mut new_id);
    let clips = &project.vj.layers[0].clips;
    assert_eq!(clips.len(), 1);
    assert_eq!(clips[0].id, "g14");
}

#[test]
fn place_video_should_refuse_an_unknown_video() {
    let (mut project, mut new_id) = vj_project();
    let op = VjOp::PlaceVideo {
        asset: "nope".into(),
        layer: "g1".into(),
        column: "g5".into(),
    };
    assert!(apply(&mut project, op, &mut new_id).is_err());
}

#[test]
fn a_generator_should_be_placed_edited_and_saved_without_a_video() {
    let (mut project, mut new_id) = vj_project();
    let strobe = Generator::Strobe {
        colour: "#ff0000".into(),
        rate: 4.0,
        width: 0.25,
    };
    let op = VjOp::PlaceGenerator {
        generator: Generator::Solid {
            colour: "#ffffff".into(),
        },
        layer: "g1".into(),
        column: "g5".into(),
    };
    run(&mut project, op, &mut new_id);
    let clip = project.vj.layers[0].clips[0].id.clone();
    let op = VjOp::ClipGenerator {
        clip: clip.clone(),
        generator: strobe.clone(),
    };
    run(&mut project, op, &mut new_id);
    let json = serde_json::to_value(&project.vj.layers[0].clips[0]).unwrap();
    assert!(json.get("asset").is_none(), "{json}");
    let back: Clip = serde_json::from_value(json).unwrap();
    assert_eq!(back.generator, Some(strobe));
    project.vj.layers[0].clips[0].generator = Some(Generator::Noise {
        colour: "#ffffff".into(),
        rate: 0.0,
    });
    assert!(project.validate().is_err());
    project.vj.layers[0].clips[0].generator = None;
    assert!(project.validate().is_err(), "a clip without a video");
}

#[test]
fn clip_generator_should_refuse_a_video_clip() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id);
    let op = VjOp::ClipGenerator {
        clip: project.vj.layers[0].clips[0].id.clone(),
        generator: Generator::Bars,
    };
    assert!(apply(&mut project, op, &mut new_id).is_err());
}

#[test]
fn graph_duration_is_copied_at_placement_and_round_trips_independently() {
    use crate::graph::{Patch, generator_presets};

    let (mut project, mut new_id) = vj_project();
    let preset = &generator_presets()[0];
    let mut legacy_graph = serde_json::to_value(preset).unwrap();
    legacy_graph.as_object_mut().unwrap().remove("duration");
    let mut graph: Patch = serde_json::from_value(legacy_graph).unwrap();
    assert_eq!(graph.duration, DEFAULT_DURATION);
    graph.id = "custom".into();
    graph.duration = 12.5;
    project.vj.graphs.patches.push(graph);

    let place = |patch: &str, column: &str| VjOp::PlaceGenerator {
        generator: Generator::Graph {
            patch: patch.into(),
            values: Default::default(),
        },
        layer: "g1".into(),
        column: column.into(),
    };
    run(&mut project, place("custom", "g5"), &mut new_id);
    assert_eq!(transport(&project).duration, 12.5);
    run(
        &mut project,
        VjOp::ClipDuration {
            clip: "g13".into(),
            value: 8.0,
        },
        &mut new_id,
    );
    project.vj.graphs.patches[0].duration = 20.0;
    run(&mut project, place(&preset.id, "g6"), &mut new_id);
    let loaded: Project = serde_json::from_value(serde_json::to_value(project).unwrap()).unwrap();
    assert_eq!(transport(&loaded).duration, 8.0);
    assert_eq!(loaded.vj.layers[0].clips[1].duration, preset.duration);
    assert_eq!(loaded.vj.graphs.patches[0].duration, 20.0);
    assert!(loaded.validate().is_ok());
    let mut invalid = loaded;
    invalid.vj.graphs.patches[0].duration = 0.0;
    assert!(invalid.validate().is_err());
}

#[test]
fn exposed_graph_input_changes_the_shared_patch_and_round_trips() {
    use crate::graph::{ExposedInput, generator_presets};

    let (mut project, mut new_id) = vj_project();
    let mut patch = generator_presets()[0].clone();
    patch.id = "custom".into();
    let node = patch
        .nodes
        .iter_mut()
        .find(|node| node.kind == crate::graph::NodeKind::Color)
        .unwrap();
    node.values.insert("red".into(), 0.2);
    let id = node.id.clone();
    patch.exposed.push(ExposedInput {
        node: id.clone(),
        input: "red".into(),
        name: "Red".into(),
        control: crate::graph::Control::Number { min: 0.0, max: 1.0 },
    });
    project.vj.graphs.patches.push(patch);
    let edit = |input: &str, value| VjOp::SetGraphParameter {
        patch: "custom".into(),
        node: id.clone(),
        input: input.into(),
        value,
    };
    assert!(apply(&mut project, edit("blue", 0.1), &mut new_id).is_err());
    run(&mut project, edit("red", 0.7), &mut new_id);
    let loaded: Project = serde_json::from_value(serde_json::to_value(project).unwrap()).unwrap();
    assert!(loaded.validate().is_ok());
    let patch = loaded.vj.graphs.generator("custom").unwrap();
    assert_eq!(patch.exposed[0].name, "Red");
    let node = patch.nodes.iter().find(|node| node.id == id).unwrap();
    assert_eq!(node.values["red"], 0.7);
}

#[test]
fn bundled_graph_clips_and_a_custom_copy_survive_reopening_the_show() {
    use crate::graph::generator_presets;

    let (mut project, mut new_id) = vj_project();
    project.videos.clear();
    let presets = generator_presets();
    assert_eq!(presets.len(), 15);
    for (index, preset) in presets.iter().enumerate() {
        run(
            &mut project,
            VjOp::PlaceGenerator {
                generator: Generator::Graph {
                    patch: preset.id.clone(),
                    values: Default::default(),
                },
                layer: format!("g{}", index / 5 + 1),
                column: format!("g{}", index % 5 + 5),
            },
            &mut new_id,
        );
    }
    let mut custom = presets[2].clone();
    custom.id = "custom-rings".into();
    project.vj.graphs.patches.push(custom.clone());
    run(
        &mut project,
        VjOp::PlaceGenerator {
            generator: Generator::Graph {
                patch: custom.id.clone(),
                values: Default::default(),
            },
            layer: "g3".into(),
            column: "g10".into(),
        },
        &mut new_id,
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("presets.xhape");
    crate::save(&path, &project, &Default::default(), &Default::default()).unwrap();
    let (reopened, _) = crate::open(&path).unwrap();
    assert_eq!(reopened.vj.graphs.patches, std::slice::from_ref(&custom));
    let mut clips = reopened.vj.layers.iter().flat_map(|layer| &layer.clips);
    for preset in presets.iter().chain([&custom]) {
        let clip = clips.next().unwrap();
        assert_eq!(clip.duration, preset.duration);
        let Some(Generator::Graph { patch, .. }) = &clip.generator else {
            panic!("expected a graph clip");
        };
        assert_eq!(reopened.vj.graphs.generator(patch), Some(preset));
    }
    assert!(clips.next().is_none());
}

#[test]
fn text_line_should_step_a_text_block_and_refuse_anything_else() {
    let (mut project, mut new_id) = vj_project();
    let text: Generator = serde_json::from_value(
        serde_json::json!({ "kind": "text", "text": "a\n\nb", "lines": "one" }),
    )
    .unwrap();
    let op = VjOp::PlaceGenerator {
        generator: text,
        layer: "g1".into(),
        column: "g5".into(),
    };
    run(&mut project, op, &mut new_id);
    let clip = project.vj.layers[0].clips[0].id.clone();
    let step = |project: &mut Project, new_id: &mut dyn FnMut() -> String, step: i32| {
        let op = VjOp::TextLine {
            clip: clip.clone(),
            step,
        };
        apply(project, op, new_id).unwrap();
        match &project.vj.layers[0].clips[0].generator {
            Some(Generator::Text { line, .. }) => *line,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(step(&mut project, &mut new_id, 1), 2);
    assert_eq!(step(&mut project, &mut new_id, 1), 0, "wraps");
    assert_eq!(step(&mut project, &mut new_id, -1), 2);
    project.vj.layers[0].clips[0].generator = Some(Generator::Bars);
    let op = VjOp::TextLine { clip, step: 1 };
    assert!(apply(&mut project, op, &mut new_id).is_err());
}

#[test]
fn a_clip_should_scale_and_move_within_its_limits_and_keep_them_in_the_file() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // g13
    let clip = |project: &Project| project.vj.layers[0].clips[0].clone();
    assert_eq!(
        (
            clip(&project).transform.scale,
            clip(&project).transform.position
        ),
        (1.0, [0.0, 0.0])
    );
    let scale = |value| VjOp::ClipScale {
        clip: "g13".into(),
        value,
    };
    run(&mut project, scale(50.0), &mut new_id);
    assert_eq!(clip(&project).transform.scale, MAX_SCALE);
    run(&mut project, scale(0.5), &mut new_id);
    let op = VjOp::ClipPosition {
        clip: "g13".into(),
        x: 0.25,
        y: -9.0,
    };
    run(&mut project, op, &mut new_id);
    assert_eq!(clip(&project).transform.position, [0.25, -MAX_OFFSET]);
    assert!(apply(&mut project, scale(f32::NAN), &mut new_id).is_err());
    project.vj.layers[0].clips[0].transform.position[1] = f32::NAN;
    assert!(project.validate().is_err(), "a file can carry anything");
    project.vj.layers[0].clips[0].transform.position[1] = -MAX_OFFSET;

    let json = serde_json::to_value(clip(&project)).unwrap();
    assert_eq!(
        (json["scale"].as_f64(), json["position"][0].as_f64()),
        (Some(0.5), Some(0.25))
    );
    let back: Clip = serde_json::from_value(json).unwrap();
    assert_eq!(back, clip(&project));
}

fn transport(project: &Project) -> &Clip {
    project.vj.find_clip("g13").unwrap().1
}

#[test]
fn a_clip_should_start_with_the_transport_of_a_plain_clip_and_store_none_of_it() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // g13
    let clip = transport(&project);
    assert_eq!(clip.speed, 1.0);
    assert_eq!(clip.direction, Direction::Forward);
    assert_eq!(clip.tempo, Tempo::Free);
    assert_eq!(clip.region, Region::default());
    assert_eq!(clip.cues, [None; CUES]);
    let json = serde_json::to_value(clip).unwrap();
    assert_eq!(clip.duration, DEFAULT_DURATION);
    for field in ["speed", "duration", "direction", "tempo", "region", "cues"] {
        assert!(json.get(field).is_none(), "{field} is left out");
    }
    // A clip written before the transport has the same.
    let back: Clip = serde_json::from_value(json).unwrap();
    assert_eq!(&back, clip);
}

#[test]
fn the_transport_ops_should_set_bring_into_range_and_round_trip() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // g13
    let clip = || "g13".to_owned();
    run(
        &mut project,
        VjOp::ClipSpeed {
            clip: clip(),
            value: 50.0,
        },
        &mut new_id,
    );
    assert_eq!(transport(&project).speed, MAX_SPEED);
    run(
        &mut project,
        VjOp::ClipSpeed {
            clip: clip(),
            value: 0.0,
        },
        &mut new_id,
    );
    assert_eq!(transport(&project).speed, MIN_SPEED);
    assert!(
        apply(
            &mut project,
            VjOp::ClipSpeed {
                clip: clip(),
                value: f32::NAN
            },
            &mut new_id
        )
        .is_err()
    );
    run(
        &mut project,
        VjOp::ClipDirection {
            clip: clip(),
            direction: Direction::Reverse,
        },
        &mut new_id,
    );
    run(
        &mut project,
        VjOp::ClipTempo {
            clip: clip(),
            tempo: Tempo::Beats { beats: 5 },
        },
        &mut new_id,
    );
    assert_eq!(transport(&project).tempo, Tempo::Beats { beats: 4 });
    run(
        &mut project,
        VjOp::ClipRegion {
            clip: clip(),
            start: 0.3,
            end: 0.2,
        },
        &mut new_id,
    );
    let region = transport(&project).region;
    assert_eq!(region.start, 0.3);
    assert!(region.span() >= MIN_REGION * 0.999, "a minimum span");
    run(
        &mut project,
        VjOp::ClipRegion {
            clip: clip(),
            start: -2.0,
            end: 9.0,
        },
        &mut new_id,
    );
    assert_eq!(transport(&project).region, Region::default());
    for (index, position) in [(0, Some(0.25)), (7, Some(7.0)), (3, None)] {
        let op = VjOp::ClipCue {
            clip: clip(),
            index,
            position,
        };
        run(&mut project, op, &mut new_id);
    }
    let cues = transport(&project).cues;
    assert_eq!((cues[0], cues[7], cues[3]), (Some(0.25), Some(1.0), None));
    let outside = VjOp::ClipCue {
        clip: clip(),
        index: CUES,
        position: Some(0.5),
    };
    assert!(apply(&mut project, outside, &mut new_id).is_err());
    // What was set is stored, and read back the same.
    let json = serde_json::to_value(transport(&project)).unwrap();
    assert_eq!(json["direction"], "reverse");
    assert_eq!(json["tempo"]["kind"], "beats");
    let back: Clip = serde_json::from_value(json).unwrap();
    assert_eq!(&back, transport(&project));
}

#[test]
fn the_duration_op_should_bring_into_range_round_trip_and_refuse_what_is_not_a_number() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // g13
    let duration = |value| VjOp::ClipDuration {
        clip: "g13".into(),
        value,
    };
    run(&mut project, duration(3.0), &mut new_id);
    assert_eq!(transport(&project).duration, 3.0);
    run(&mut project, duration(0.0), &mut new_id);
    assert_eq!(transport(&project).duration, MIN_DURATION);
    run(&mut project, duration(1e9), &mut new_id);
    assert_eq!(transport(&project).duration, MAX_DURATION);
    assert!(apply(&mut project, duration(f32::NAN), &mut new_id).is_err());
    run(&mut project, duration(2.5), &mut new_id);
    let json = serde_json::to_value(transport(&project)).unwrap();
    assert_eq!(json["duration"].as_f64(), Some(2.5));
    let back: Clip = serde_json::from_value(json).unwrap();
    assert_eq!(&back, transport(&project));
    let mut without = serde_json::to_value(transport(&project)).unwrap();
    without.as_object_mut().unwrap().remove("duration");
    let old: Clip = serde_json::from_value(without).unwrap();
    assert_eq!(
        old.duration, DEFAULT_DURATION,
        "an old file has the default"
    );
}

#[test]
fn validate_should_refuse_a_transport_out_of_range() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // g13
    let broken = |change: &dyn Fn(&mut Clip)| {
        let mut project = project.clone();
        change(project.vj.clip_mut("g13").unwrap());
        project.validate().is_err()
    };
    assert!(broken(&|c| c.speed = 9.0));
    assert!(broken(&|c| c.speed = 0.0));
    assert!(broken(&|c| c.duration = 0.0));
    assert!(broken(&|c| c.duration = MAX_DURATION + 1.0));
    assert!(broken(&|c| c.duration = f32::NAN));
    assert!(broken(&|c| c.tempo = Tempo::Beats { beats: 3 }));
    assert!(broken(&|c| c.region = Region {
        start: 0.5,
        end: 0.5
    }));
    assert!(broken(&|c| c.region = Region {
        start: 0.1,
        end: 1.5
    }));
    assert!(broken(&|c| c.cues[2] = Some(1.5)));
    assert!(!broken(&|c| c.tempo = Tempo::Beats { beats: 128 }));
}

#[test]
fn move_clip_should_swap_with_the_clip_already_in_the_cell() {
    let (mut project, mut new_id) = vj_project();
    place(&mut project, "g1", "g5", &mut new_id); // g13
    place(&mut project, "g2", "g6", &mut new_id); // g14
    let op = VjOp::MoveClip {
        clip: "g13".into(),
        layer: "g2".into(),
        column: "g6".into(),
    };
    run(&mut project, op, &mut new_id);
    let (layer, clip) = project.vj.find_clip("g13").unwrap();
    assert_eq!(
        (layer.id.as_str(), clip.column.as_deref()),
        ("g2", Some("g6"))
    );
    let (layer, clip) = project.vj.find_clip("g14").unwrap();
    assert_eq!(
        (layer.id.as_str(), clip.column.as_deref()),
        ("g1", Some("g5"))
    );
}

#[test]
fn move_clip_should_turn_a_column_into_a_slot_on_a_global_layer() {
    let (mut project, mut new_id) = vj_project();
    run(&mut project, VjOp::AddLayer { global: true }, &mut new_id); // g13
    place(&mut project, "g1", "g8", &mut new_id); // g14
    let op = VjOp::MoveClip {
        clip: "g14".into(),
        layer: "g13".into(),
        column: "g9".into(),
    };
    run(&mut project, op, &mut new_id);
    let (layer, clip) = project.vj.find_clip("g14").unwrap();
    assert_eq!((layer.id.as_str(), clip.slot), ("g13", Some(4)));
}
