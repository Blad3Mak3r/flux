use super::*;
use crate::graph::mixer_presets;
use crate::vj_mapping::{Source, Target};
use crate::vj_modulation::ModTarget;

const WIPE: &str = "builtin/wipe";

fn mixer(patch: &str, values: &[(&str, f32)]) -> Option<LayerMixer> {
    Some(LayerMixer {
        patch: patch.into(),
        values: values.iter().map(|&(k, v)| (k.into(), v)).collect(),
    })
}

fn set(layer: &str, mixer: Option<LayerMixer>) -> VjOp {
    VjOp::LayerMixer {
        layer: layer.into(),
        mixer,
    }
}

#[test]
fn a_layer_and_a_group_are_mixed_with_a_graph_and_go_back_to_their_blend() {
    let (mut project, mut new_id) = vj_project();
    run(
        &mut project,
        VjOp::LayerBlend {
            layer: "g1".into(),
            blend: Blend::Add,
        },
        &mut new_id,
    );
    // A built-in mixer, with a value out of range and one that is not a control.
    let op = set(
        "g1",
        mixer(
            WIPE,
            &[("mask.b", 9.0), ("mask.nope", 1.0), ("mask.a", 90.0)],
        ),
    );
    run(&mut project, op, &mut new_id);
    let held = project.vj.layers[0].mixer.clone().unwrap();
    assert_eq!(held.values["mask.b"], 1.0, "kept in the control's range");
    assert_eq!(held.values["mask.a"], 90.0);
    assert!(!held.values.contains_key("mask.nope"));
    assert_eq!(project.vj.layers[0].blend, Blend::Add, "the blend is kept");

    run(&mut project, set("g1", None), &mut new_id);
    assert!(project.vj.layers[0].mixer.is_none());
    // Picking a blend takes the mixer away.
    run(&mut project, set("g1", mixer(WIPE, &[])), &mut new_id);
    let op = VjOp::LayerBlend {
        layer: "g1".into(),
        blend: Blend::Screen,
    };
    run(&mut project, op, &mut new_id);
    assert!(project.vj.layers[0].mixer.is_none());
    assert_eq!(project.vj.layers[0].blend, Blend::Screen);

    // Only a mixer graph of the project (or built in) is a mixer.
    for patch in ["builtin/line-weave", "missing"] {
        assert!(apply(&mut project, set("g1", mixer(patch, &[])), &mut new_id).is_err());
    }
    let group = |mixer| VjOp::GroupMixer {
        group: "g100".into(),
        mixer,
    };
    run(
        &mut project,
        VjOp::GroupLayers {
            layers: vec!["g1".into(), "g2".into()],
        },
        &mut new_id,
    );
    let id = project.vj.groups[0].id.clone();
    let op = VjOp::GroupMixer {
        group: id.clone(),
        mixer: mixer(WIPE, &[]),
    };
    run(&mut project, op, &mut new_id);
    assert_eq!(project.vj.groups[0].mixer, mixer(WIPE, &[]));
    assert!(
        apply(&mut project, group(None), &mut new_id).is_err(),
        "no such group"
    );
    let op = VjOp::GroupBlend {
        group: id,
        blend: Blend::Add,
    };
    run(&mut project, op, &mut new_id);
    assert!(project.vj.groups[0].mixer.is_none());
    assert_eq!(project.vj.groups[0].blend, Blend::Add);
}

#[test]
fn a_mixer_from_before_is_not_in_the_file_and_one_set_survives_a_round_trip() {
    let (mut project, mut new_id) = vj_project();
    let before = serde_json::to_string(&project.vj).unwrap();
    assert!(!before.contains("mixer") && !before.contains("transitionMixer"));
    run(
        &mut project,
        set("g1", mixer(WIPE, &[("mask.a", 45.0)])),
        &mut new_id,
    );
    let op = VjOp::LayerTransitionMixer {
        layer: "g1".into(),
        mixer: Some("builtin/circle-reveal".into()),
    };
    run(&mut project, op, &mut new_id);
    let json = serde_json::to_string(&project.vj).unwrap();
    let back: Vj = serde_json::from_str(&json).unwrap();
    assert_eq!(back.layers[0].mixer, project.vj.layers[0].mixer);
    assert_eq!(
        back.layers[0].transition_mixer.as_deref(),
        Some("builtin/circle-reveal")
    );
}

#[test]
fn a_transition_mixer_is_a_mixer_graph_and_a_blend_takes_it_away() {
    let (mut project, mut new_id) = vj_project();
    let transition = |mixer: Option<&str>| VjOp::LayerTransitionMixer {
        layer: "g1".into(),
        mixer: mixer.map(Into::into),
    };
    for bad in ["builtin/line-weave", "missing"] {
        assert!(apply(&mut project, transition(Some(bad)), &mut new_id).is_err());
    }
    run(&mut project, transition(Some(WIPE)), &mut new_id);
    assert_eq!(project.vj.layers[0].transition_mixer.as_deref(), Some(WIPE));
    // Picking a blend (or the random one) for the transition leaves the graph.
    let op = VjOp::LayerTransitionEffect {
        layer: "g1".into(),
        effect: Blend::Add,
        random: true,
    };
    run(&mut project, op, &mut new_id);
    assert!(project.vj.layers[0].transition_mixer.is_none());
    assert!(project.vj.layers[0].transition_random);
    // And the graph takes the random one away.
    run(&mut project, transition(Some(WIPE)), &mut new_id);
    assert!(!project.vj.layers[0].transition_random);
    run(&mut project, transition(None), &mut new_id);
    assert!(project.vj.layers[0].transition_mixer.is_none());
}

#[test]
fn tidy_drops_the_values_and_modulations_of_a_control_the_mixer_no_longer_has() {
    let (mut project, mut new_id) = vj_project();
    let mut copy = mixer_presets()[0].clone();
    copy.id = "mine".into();
    project.vj.graphs.patches.push(copy);
    run(
        &mut project,
        set("g1", mixer("mine", &[("mask.a", 30.0), ("mask.b", 0.5)])),
        &mut new_id,
    );
    let modulation = |field: &str| VjOp::SetModulation {
        target: ModTarget::Layer {
            layer: "g1".into(),
            field: field.into(),
        },
        modulation: Some(sine(0.0, 90.0)),
    };
    run(&mut project, modulation("mixer.mask.a"), &mut new_id);
    assert!(
        apply(&mut project, modulation("mixer.mask.nope"), &mut new_id).is_err(),
        "not a control"
    );
    let range = &project.vj.layers[0].modulation["mixer.mask.a"];
    assert_eq!((range.min, range.max), (0.0, 90.0));

    project.vj.graphs.patches[0]
        .exposed
        .retain(|e| e.input == "b");
    crate::vj_graph::tidy(&mut project.vj);
    let held = project.vj.layers[0].mixer.clone().unwrap();
    assert_eq!(held.values.keys().collect::<Vec<_>>(), ["mask.b"]);
    assert!(project.vj.layers[0].modulation.is_empty());

    // A layer with no mixer holds no modulation of one.
    project.vj.layers[0]
        .modulation
        .insert("mixer.mask.b".into(), sine(0.0, 1.0));
    project.vj.layers[0].mixer = None;
    crate::vj_graph::tidy(&mut project.vj);
    assert!(project.vj.layers[0].modulation.is_empty());
}

#[test]
fn a_mixer_control_is_mapped_modulated_and_linked_like_a_clip_graph_control() {
    let (mut project, mut new_id) = vj_project();
    run(&mut project, set("g1", mixer(WIPE, &[])), &mut new_id);
    let angle = Target::LayerMixer {
        layer: "g1".into(),
        name: "mask.a".into(),
    };
    assert_eq!(angle.range(&project.vj), Some((0.0, 360.0)));
    let gone = Target::LayerMixer {
        layer: "g1".into(),
        name: "mask.zzz".into(),
    };
    assert!(!gone.exists(&project.vj));

    // A mapping moves it through the op, kept in range.
    let op = crate::vj_mapping::value_op(&project.vj, &angle, 120.0).unwrap();
    run(&mut project, op, &mut new_id);
    assert_eq!(
        project.vj.layers[0].mixer.as_ref().unwrap().values["mask.a"],
        120.0
    );
    let op = VjOp::AddMapping {
        source: Source::Osc {
            address: "/angle".into(),
        },
        target: angle.clone(),
    };
    run(&mut project, op, &mut new_id);

    // A modulation is drawn into the copy of the grid, which the stored one keeps as it was.
    run(
        &mut project,
        VjOp::SetModulation {
            target: ModTarget::Layer {
                layer: "g1".into(),
                field: "mixer.mask.a".into(),
            },
            modulation: Some(sine(0.0, 90.0)),
        },
        &mut new_id,
    );
    let mut modulator = crate::vj_modulation::Modulator::default();
    let drawn = crate::vj_modulation::modulate(
        &project.vj,
        &mut modulator,
        crate::vj_modulation::Clock {
            seconds: 0.0,
            beats: 0.25,
        },
        Default::default(),
    );
    let at = drawn.layers[0].mixer.as_ref().unwrap().values["mask.a"];
    assert!((0.0..=90.0).contains(&at) && at != 120.0, "{at}");
    assert_eq!(
        project.vj.layers[0].mixer.as_ref().unwrap().values["mask.a"],
        120.0
    );

    // A dashboard of the layer drives it; another layer's does not.
    let link = |layer: &str| VjOp::DashboardLink {
        scope: crate::vj::Scope::Layer {
            layer: layer.into(),
        },
        knob: 0,
        target: angle.clone(),
        min: None,
        max: None,
    };
    run(&mut project, link("g1"), &mut new_id);
    assert!(apply(&mut project, link("g2"), &mut new_id).is_err());

    // Taking the mixer away parks the mappings and takes the links that pointed at it.
    run(&mut project, set("g1", None), &mut new_id);
    assert!(
        project
            .vj
            .mappings
            .iter()
            .all(|m| m.target != angle || m.parked)
    );
    assert!(
        project.vj.layers[0]
            .dashboard
            .iter()
            .all(|knob| knob.links.is_empty())
    );
}
