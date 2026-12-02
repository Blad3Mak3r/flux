use super::*;
use crate::graph::{Control, ExposedInput, NodeKind, Patch, PatchKind, generator_presets};
use crate::vj_mapping::{Source, Target};
use crate::vj_modulation::ModTarget;

/// A copy of the first bundled graph as `kind`, with its colour node's red and green exposed.
fn graph(id: &str, kind: PatchKind, green: Control) -> Patch {
    let mut patch = generator_presets()[0].clone();
    patch.id = id.into();
    patch.kind = kind;
    let node = patch
        .nodes
        .iter_mut()
        .find(|node| node.kind == NodeKind::Color)
        .unwrap();
    node.values.insert("red".into(), 0.5);
    node.values.insert("green".into(), 1.0);
    let node = node.id.clone();
    patch.exposed = vec![
        ExposedInput {
            node: node.clone(),
            input: "red".into(),
            name: "Red".into(),
            control: Control::Number { min: 0.0, max: 2.0 },
        },
        ExposedInput {
            node,
            input: "green".into(),
            name: "Green".into(),
            control: green,
        },
    ];
    patch
}

fn keys(patch: &Patch) -> (String, String) {
    (patch.exposed[0].key(), patch.exposed[1].key())
}

fn two_clips(project: &mut Project, new_id: &mut impl FnMut() -> String) {
    for (column, patch) in [("g5", "custom"), ("g6", "custom")] {
        let op = VjOp::PlaceGenerator {
            generator: Generator::Graph {
                patch: patch.into(),
                values: Default::default(),
            },
            layer: "g1".into(),
            column: column.into(),
        };
        run(project, op, &mut *new_id);
    }
}

fn clip_values(project: &Project, at: usize) -> std::collections::BTreeMap<String, f32> {
    match &project.vj.layers[0].clips[at].generator {
        Some(Generator::Graph { values, .. }) => values.clone(),
        _ => panic!("not a graph clip"),
    }
}

#[test]
fn a_patch_and_a_clip_from_before_controls_load_as_they_were() {
    let mut patch = graph("custom", PatchKind::Generator, Control::Toggle);
    patch.exposed.truncate(1);
    // Taken out as an older file had it: no control on the exposed input.
    let mut old = serde_json::to_value(&patch).unwrap();
    old["exposed"][0].as_object_mut().unwrap().remove("control");
    let loaded: Patch = serde_json::from_value(old).unwrap();
    let Control::Number { min, max } = loaded.exposed[0].control else {
        panic!("a number");
    };
    assert_eq!((min, max), (0.0, 1.0));
    let node = loaded.nodes.iter().find(|n| n.id == loaded.exposed[0].node);
    assert_eq!(node.unwrap().values["red"], 0.5);
    loaded.order().unwrap();

    let clip: Generator = serde_json::from_str(r#"{"kind":"graph","patch":"custom"}"#).unwrap();
    assert!(matches!(&clip, Generator::Graph { values, .. } if values.is_empty()));
    assert!(!serde_json::to_string(&clip).unwrap().contains("values"));
}

#[test]
fn a_default_outside_its_control_is_brought_in_and_a_bad_range_refused() {
    let mut patch = graph("custom", PatchKind::Generator, Control::Toggle);
    let mut raw = serde_json::to_value(&patch).unwrap();
    // The green of 1.0 stays 1; a toggle takes any value to 0 or 1.
    let green = patch.exposed[1].node.clone();
    let node = raw["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| n["id"] == green.as_str())
        .unwrap();
    node["values"]["green"] = 0.3.into();
    let loaded: Patch = serde_json::from_value(raw).unwrap();
    let value = loaded.nodes.iter().find(|n| n.id == green).unwrap().values["green"];
    assert_eq!(value, 0.0);
    patch.exposed[0].control = Control::Number { min: 1.0, max: 1.0 };
    assert!(patch.order().is_err());
}

#[test]
fn two_clips_of_one_graph_keep_their_own_values_in_range() {
    let (mut project, mut new_id) = vj_project();
    let patch = graph("custom", PatchKind::Generator, Control::Toggle);
    let (red, green) = keys(&patch);
    project.vj.graphs.patches.push(patch);
    two_clips(&mut project, &mut new_id);
    let set = |clip: &str, values: [(&String, f32); 2]| VjOp::ClipGenerator {
        clip: clip.into(),
        generator: Generator::Graph {
            patch: "custom".into(),
            values: values.map(|(k, v)| (k.clone(), v)).into(),
        },
    };
    let (a, b) = {
        let clips = &project.vj.layers[0].clips;
        (clips[0].id.clone(), clips[1].id.clone())
    };
    run(
        &mut project,
        set(&a, [(&red, 9.0), (&green, 0.9)]),
        &mut new_id,
    );
    run(
        &mut project,
        set(&b, [(&red, 0.25), (&green, 0.1)]),
        &mut new_id,
    );
    assert_eq!(clip_values(&project, 0)[&red], 2.0, "kept in the range");
    assert_eq!(
        clip_values(&project, 0)[&green],
        1.0,
        "a toggle is on or off"
    );
    assert_eq!(clip_values(&project, 1)[&red], 0.25);
    assert_eq!(clip_values(&project, 1)[&green], 0.0);
    // The graph's own default is untouched.
    let node = &project.vj.graphs.patches[0].nodes;
    assert!(node.iter().any(|n| n.values.get("red") == Some(&0.5)));

    // An input the graph stops exposing goes from the clips.
    project.vj.graphs.patches[0].exposed.truncate(1);
    crate::vj_graph::tidy(&mut project.vj);
    assert_eq!(clip_values(&project, 0).len(), 1);
    project.validate().unwrap();
}

#[test]
fn a_graph_control_maps_and_modulates_like_a_built_in_number() {
    let (mut project, mut new_id) = vj_project();
    let patch = graph("custom", PatchKind::Generator, Control::Toggle);
    let (red, green) = keys(&patch);
    project.vj.graphs.patches.push(patch);
    let mut tint = graph("tint", PatchKind::Effect, Control::Toggle);
    tint.exposed[0].control = Control::Number {
        min: -1.0,
        max: 3.0,
    };
    project.vj.graphs.patches.push(tint);
    two_clips(&mut project, &mut new_id);
    let clip = project.vj.layers[0].clips[0].id.clone();
    let number = Target::GeneratorNumber {
        clip: clip.clone(),
        name: red.clone(),
    };
    assert_eq!(number.range(&project.vj), Some((0.0, 2.0)));
    let toggle = Target::GeneratorNumber {
        clip: clip.clone(),
        name: green.clone(),
    };
    assert_eq!(toggle.range(&project.vj), Some((0.0, 1.0)));
    let osc = |address: &str| Source::Osc {
        address: address.into(),
    };
    for (address, target) in [("/red", number), ("/green", toggle)] {
        let op = VjOp::AddMapping {
            source: osc(address),
            target,
        };
        run(&mut project, op, &mut new_id);
    }
    let gone = Target::GeneratorNumber {
        clip: clip.clone(),
        name: "nope.red".into(),
    };
    assert!(!gone.exists(&project.vj));

    let modulate = |field: &str| VjOp::SetModulation {
        target: ModTarget::Clip {
            clip: clip.clone(),
            field: format!("generator.{field}"),
        },
        modulation: Some(sine(0.5, 1.5)),
    };
    run(&mut project, modulate(&red), &mut new_id);
    assert!(
        apply(&mut project, modulate(&green), &mut new_id).is_err(),
        "a toggle"
    );
    let wide = VjOp::SetModulation {
        target: ModTarget::Clip {
            clip: clip.clone(),
            field: format!("generator.{red}"),
        },
        modulation: Some(sine(-5.0, 5.0)),
    };
    run(&mut project, wide, &mut new_id);
    let m = &project.vj.layers[0].clips[0].modulation[&format!("generator.{red}")];
    assert_eq!(
        (m.min, m.max),
        (0.0, 2.0),
        "brought into the control's range"
    );

    // An effect uses the same keys.
    run(
        &mut project,
        VjOp::AddGraphEffect {
            target: EffectTarget::Layer("g1".into()),
            patch: "tint".into(),
        },
        &mut new_id,
    );
    let effect = project.vj.layers[0].effects[0].id.clone();
    let target = Target::EffectParam {
        effect: effect.clone(),
        param: red.clone(),
    };
    assert_eq!(target.range(&project.vj), Some((-1.0, 3.0)));
    let op = VjOp::SetModulation {
        target: ModTarget::Effect {
            effect: effect.clone(),
            param: green.clone(),
        },
        modulation: Some(sine(0.0, 1.0)),
    };
    assert!(apply(&mut project, op, &mut new_id).is_err(), "a toggle");
    let kind = project.vj.layers[0].effects[0]
        .kind
        .with_numbers(&[(red.clone(), 7.0)]);
    run(
        &mut project,
        VjOp::EffectParams {
            effect,
            kind: kind.unwrap(),
        },
        &mut new_id,
    );
    let crate::vj_effects::EffectKind::Graph { values, .. } = &project.vj.layers[0].effects[0].kind
    else {
        panic!("a graph effect");
    };
    assert_eq!(values[&red], 3.0);
}

#[test]
fn a_mapping_follows_the_range_of_its_control_and_goes_with_it() {
    let (mut project, mut new_id) = vj_project();
    let patch = graph("custom", PatchKind::Generator, Control::Toggle);
    let (red, _) = keys(&patch);
    project.vj.graphs.patches.push(patch);
    two_clips(&mut project, &mut new_id);
    let clip = project.vj.layers[0].clips[0].id.clone();
    let op = VjOp::AddMapping {
        source: Source::Osc {
            address: "/red".into(),
        },
        target: Target::GeneratorNumber {
            clip,
            name: red.clone(),
        },
    };
    run(&mut project, op, &mut new_id);
    assert_eq!(project.vj.mappings[0].max, 2.0);
    project.vj.graphs.patches[0].exposed[0].control = Control::Number { min: 0.0, max: 1.0 };
    crate::vj_graph::tidy(&mut project.vj);
    assert_eq!(project.vj.mappings[0].max, 1.0);
    project.validate().unwrap();
    project.vj.graphs.patches[0].exposed.clear();
    crate::vj_graph::tidy(&mut project.vj);
    crate::vj_mapping::prune(&mut project.vj);
    assert!(project.vj.mappings.is_empty());
    project.validate().unwrap();
}

#[test]
fn the_editor_exposes_an_input_and_changes_its_control_through_the_backend() {
    use crate::graph::CanvasEdit;

    let mut patch = graph("custom", PatchKind::Generator, Control::Toggle);
    patch.exposed.clear();
    let node = patch
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Color)
        .unwrap()
        .id
        .clone();
    let expose = CanvasEdit::Expose {
        node: node.clone(),
        input: "blue".into(),
        name: "Blue".into(),
    };
    let patch = patch.edit_canvas(vec![], expose).unwrap().patch.unwrap();
    // A colour channel has its own range, 0 to 1.
    assert_eq!(
        patch.exposed[0].control,
        Control::Number { min: 0.0, max: 1.0 }
    );
    let again = CanvasEdit::Expose {
        node: node.clone(),
        input: "blue".into(),
        name: "Blue".into(),
    };
    assert!(patch.clone().edit_canvas(vec![], again).is_err());
    let set = |control| CanvasEdit::SetControl {
        node: node.clone(),
        input: "blue".into(),
        control,
    };
    let bad = Control::Number { min: 2.0, max: 1.0 };
    assert!(patch.clone().edit_canvas(vec![], set(bad)).is_err());
    let toggled = patch
        .edit_canvas(vec![], set(Control::Toggle))
        .unwrap()
        .patch
        .unwrap();
    assert_eq!(toggled.exposed[0].control, Control::Toggle);
    toggled.order().unwrap();
}

#[test]
fn a_range_that_shrinks_brings_the_stored_modulation_with_it() {
    let (mut project, mut new_id) = vj_project();
    let patch = graph("custom", PatchKind::Generator, Control::Toggle);
    let (red, _) = keys(&patch);
    project.vj.graphs.patches.push(patch);
    two_clips(&mut project, &mut new_id);
    let clip = project.vj.layers[0].clips[0].id.clone();
    let op = VjOp::SetModulation {
        target: ModTarget::Clip {
            clip,
            field: format!("generator.{red}"),
        },
        modulation: Some(sine(0.0, 2.0)),
    };
    run(&mut project, op, &mut new_id);
    project.vj.graphs.patches[0].exposed[0].control = Control::Number { min: 0.0, max: 1.0 };
    crate::vj_graph::tidy(&mut project.vj);
    let m = &project.vj.layers[0].clips[0].modulation[&format!("generator.{red}")];
    assert_eq!((m.min, m.max), (0.0, 1.0));
}
