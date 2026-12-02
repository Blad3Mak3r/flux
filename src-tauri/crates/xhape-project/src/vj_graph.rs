//! The controls a graph exposes, as each clip and effect that uses the graph holds them: its own
//! value of each, kept in the range of the control, and what is built on them (mappings, links,
//! modulations) kept in step when the graph changes.

use std::collections::BTreeMap;

use crate::Result;
use crate::generator::Generator;
use crate::graph::Library;
use crate::vj::{LayerMixer, Vj};
use crate::vj_effects::{Effect, EffectKind};
use crate::vj_mapping::Knob;
use crate::vj_modulation::{GENERATOR_FIELD, MIXER_FIELD, Modulation};

/// Keeps the values of `values` that the graph `patch` still exposes, each in its control.
fn fit(graphs: &Library, patch: &str, values: &mut BTreeMap<String, f32>) {
    values.retain(|key, value| {
        graphs.control(patch, key).is_some_and(|field| {
            *value = field.fit(*value);
            true
        })
    });
}

/// Keeps the modulations of a graph's controls that are numbers it still exposes, between the
/// ends of the control's range.
fn keep_numbers(
    graphs: &Library,
    patch: &str,
    modulation: &mut BTreeMap<String, Modulation>,
    prefix: &str,
) {
    modulation.retain(|field, m| {
        let Some(key) = field.strip_prefix(prefix) else {
            return true;
        };
        graphs
            .control(patch, key)
            .filter(|field| !field.is_toggle())
            .is_some_and(|field| {
                let (lo, hi) = field.range();
                m.min = m.min.clamp(lo, hi);
                m.max = m.max.clamp(lo, hi);
                true
            })
    });
}

/// `mixer` as a layer or a group keeps it: the graph must be a mixer of the library (a built-in
/// one too), and each value a control of it, in its range.
pub(crate) fn checked_mixer(
    graphs: &Library,
    mixer: Option<LayerMixer>,
) -> Result<Option<LayerMixer>> {
    let Some(mut mixer) = mixer else {
        return Ok(None);
    };
    if graphs.mixer(&mixer.patch).is_none() {
        return Err(crate::graph::invalid(
            "the mixer graph is not in the project",
        ));
    }
    if mixer.values.values().any(|value| !value.is_finite()) {
        return Err(crate::graph::invalid("a mixer value is a number"));
    }
    fit(graphs, &mixer.patch, &mut mixer.values);
    Ok(Some(mixer))
}

/// Keeps what a layer or group mixer holds in step with its graph; a graph that is gone leaves the
/// mixer as it is (the blend draws meanwhile).
fn tidy_mixer(graphs: &Library, mixer: &mut Option<LayerMixer>) {
    if let Some(mixer) = mixer {
        fit(graphs, &mixer.patch, &mut mixer.values);
    }
}

fn tidy_effects(graphs: &Library, stack: &mut [Effect]) {
    for effect in stack {
        if let EffectKind::Graph { patch, values } = &mut effect.kind {
            fit(graphs, patch, values);
            keep_numbers(graphs, patch, &mut effect.modulation, "");
        }
    }
}

fn tidy_links(vj: &Vj, knobs: &mut [Knob]) {
    for link in knobs.iter_mut().flat_map(|knob| &mut knob.links) {
        if let Some((lo, hi)) = link.target.range(vj) {
            link.min = link.min.clamp(lo, hi);
            link.max = link.max.clamp(lo, hi);
        }
    }
}

/// Brings what the grid keeps of the graphs' controls in step with the graphs: a value of an
/// input a graph no longer exposes goes, the others are kept in their control, and a mapping or a
/// link is kept in the range of its control (one whose control is gone is for
/// [`crate::vj_mapping::prune`]).
pub fn tidy(vj: &mut Vj) {
    let graphs = std::mem::take(&mut vj.graphs);
    tidy_effects(&graphs, &mut vj.composition_effects);
    for group in &mut vj.groups {
        tidy_effects(&graphs, &mut group.effects);
        tidy_mixer(&graphs, &mut group.mixer);
    }
    for layer in &mut vj.layers {
        tidy_effects(&graphs, &mut layer.effects);
        tidy_mixer(&graphs, &mut layer.mixer);
        if let Some(mixer) = &layer.mixer {
            keep_numbers(&graphs, &mixer.patch, &mut layer.modulation, MIXER_FIELD);
        } else {
            layer
                .modulation
                .retain(|field, _| !field.starts_with(MIXER_FIELD));
        }
        for clip in &mut layer.clips {
            tidy_effects(&graphs, &mut clip.effects);
            if let Some(Generator::Graph { patch, values }) = &mut clip.generator {
                fit(&graphs, patch, values);
                keep_numbers(&graphs, patch, &mut clip.modulation, GENERATOR_FIELD);
            }
        }
    }
    vj.graphs = graphs;
    let mut mappings = std::mem::take(&mut vj.mappings);
    for mapping in mappings.iter_mut().filter(|m| !m.parked) {
        if let Some((lo, hi)) = mapping.target.range(vj) {
            mapping.min = mapping.min.clamp(lo, hi);
            mapping.max = mapping.max.clamp(lo, hi);
        }
    }
    vj.mappings = mappings;
    let mut dashboard = std::mem::take(&mut vj.dashboard);
    tidy_links(vj, &mut dashboard);
    vj.dashboard = dashboard;
    for at in 0..vj.layers.len() {
        let mut knobs = std::mem::take(&mut vj.layers[at].dashboard);
        tidy_links(vj, &mut knobs);
        vj.layers[at].dashboard = knobs;
        for clip in 0..vj.layers[at].clips.len() {
            let mut knobs = std::mem::take(&mut vj.layers[at].clips[clip].dashboard);
            tidy_links(vj, &mut knobs);
            vj.layers[at].clips[clip].dashboard = knobs;
        }
    }
}
