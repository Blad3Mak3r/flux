use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::vj::{DEFAULT_DURATION, MAX_DURATION, MIN_DURATION};
use crate::{ProjectError, Result};

mod presets;
pub use presets::generator_presets;

const MAX_NODES: usize = 64;
const MAX_PATCHES: usize = 64;
const MAX_COORDINATE: f32 = 100_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PatchKind {
    Generator,
    Effect,
    Mixer,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Library {
    #[serde(default)]
    pub patches: Vec<Patch>,
    #[serde(default)]
    pub active: BTreeMap<PatchKind, String>,
}

impl Library {
    pub fn generator(&self, id: &str) -> Option<&Patch> {
        self.patches
            .iter()
            .chain(generator_presets())
            .find(|patch| patch.kind == PatchKind::Generator && patch.id == id)
    }

    pub fn effect(&self, id: &str) -> Option<&Patch> {
        self.patches
            .iter()
            .find(|patch| patch.kind == PatchKind::Effect && patch.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.patches.is_empty() && self.active.is_empty()
    }

    pub fn validate(&self) -> Result<()> {
        if self.patches.len() > MAX_PATCHES {
            return Err(invalid("too many graph patches"));
        }
        let mut ids = BTreeSet::new();
        for patch in &self.patches {
            if patch.id.starts_with("builtin/") || !ids.insert(&patch.id) {
                return Err(invalid("duplicate graph patch ID"));
            }
            patch.order()?;
        }
        for (&kind, id) in &self.active {
            if kind != PatchKind::Mixer {
                return Err(invalid("only the mixer graph can be assigned to an output"));
            }
            if !self.patches.iter().any(|p| p.kind == kind && p.id == *id) {
                return Err(invalid("active graph patch is missing or has changed type"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Patch {
    pub id: String,
    pub name: String,
    pub kind: PatchKind,
    /// Initial length in seconds of a new clip made from this generator graph.
    #[serde(default = "default_duration")]
    pub duration: f32,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub output: String,
}

fn default_duration() -> f32 {
    DEFAULT_DURATION
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Node {
    pub id: String,
    pub kind: NodeKind,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub values: BTreeMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub input: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Scalar,
    Time,
    Tempo,
    Beat,
    Bass,
    Mid,
    Treble,
    Level,
    Add,
    Multiply,
    Sine,
    Color,
    Gradient,
    Circle,
    Rectangle,
    Transform,
    Tint,
    Over,
    Mix,
    Instances,
    Rings,
    Checkerboard,
    Waves,
    Spiral,
    Tunnel,
    InputA,
    InputB,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ValueType {
    Scalar,
    Image,
}

#[derive(Serialize)]
pub struct Input {
    pub name: &'static str,
    #[serde(rename = "type")]
    pub ty: ValueType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<f32>,
}

#[derive(Serialize)]
pub struct Spec {
    pub kind: NodeKind,
    pub output: ValueType,
    #[serde(rename = "patchKinds", skip_serializing_if = "<[_]>::is_empty")]
    pub patch_kinds: &'static [PatchKind],
    pub inputs: &'static [Input],
}

const fn scalar(name: &'static str, value: f32) -> Input {
    Input {
        name,
        ty: ValueType::Scalar,
        default: Some(value),
    }
}

const fn image(name: &'static str) -> Input {
    Input {
        name,
        ty: ValueType::Image,
        default: None,
    }
}

impl NodeKind {
    pub fn spec(self) -> Spec {
        use NodeKind::*;
        use ValueType::Image;
        let (output, inputs): (_, &'static [Input]) = match self {
            Scalar => (ValueType::Scalar, const { &[scalar("value", 1.0)] }),
            Time | Tempo | Beat | Bass | Mid | Treble | Level => (ValueType::Scalar, const { &[] }),
            Add => (
                ValueType::Scalar,
                const { &[scalar("a", 0.0), scalar("b", 0.0)] },
            ),
            Multiply => (
                ValueType::Scalar,
                const { &[scalar("a", 1.0), scalar("b", 1.0)] },
            ),
            Sine => (ValueType::Scalar, const { &[scalar("value", 0.0)] }),
            Color => (
                Image,
                const {
                    &[
                        scalar("red", 0.52),
                        scalar("green", 0.9),
                        scalar("blue", 0.3),
                        scalar("alpha", 1.0),
                    ]
                },
            ),
            Gradient => (
                Image,
                const {
                    &[
                        image("a"),
                        image("b"),
                        scalar("angle", 0.0),
                        scalar("offset", 0.0),
                    ]
                },
            ),
            Circle => (Image, const { &[image("image"), scalar("radius", 0.25)] }),
            Rectangle => (
                Image,
                const { &[image("image"), scalar("width", 0.5), scalar("height", 0.5)] },
            ),
            Transform => (
                Image,
                const {
                    &[
                        image("image"),
                        scalar("x", 0.0),
                        scalar("y", 0.0),
                        scalar("scale", 1.0),
                        scalar("rotation", 0.0),
                    ]
                },
            ),
            Tint => (
                Image,
                const {
                    &[
                        image("image"),
                        scalar("red", 1.0),
                        scalar("green", 1.0),
                        scalar("blue", 1.0),
                        scalar("alpha", 1.0),
                    ]
                },
            ),
            Over => (Image, const { &[image("a"), image("b")] }),
            Mix => (
                Image,
                const { &[image("a"), image("b"), scalar("amount", 0.5)] },
            ),
            Instances => (
                Image,
                const { &[image("image"), scalar("columns", 3.0), scalar("rows", 3.0)] },
            ),
            Rings | Checkerboard | Spiral | Tunnel => (
                Image,
                const {
                    &[
                        image("a"),
                        image("b"),
                        scalar("density", 6.0),
                        scalar("phase", 0.0),
                    ]
                },
            ),
            Waves => (
                Image,
                const {
                    &[
                        image("a"),
                        image("b"),
                        scalar("density", 6.0),
                        scalar("phase", 0.0),
                        scalar("amplitude", 0.12),
                    ]
                },
            ),
            InputA | InputB => (Image, const { &[] }),
        };
        let patch_kinds: &'static [PatchKind] = match self {
            InputA => &[PatchKind::Effect, PatchKind::Mixer],
            InputB => &[PatchKind::Mixer],
            _ => &[],
        };
        Spec {
            kind: self,
            output,
            inputs,
            patch_kinds,
        }
    }

    pub fn catalog() -> impl Iterator<Item = Spec> {
        use NodeKind::*;
        [
            Scalar,
            Time,
            Tempo,
            Beat,
            Bass,
            Mid,
            Treble,
            Level,
            Add,
            Multiply,
            Sine,
            Color,
            Gradient,
            Circle,
            Rectangle,
            Transform,
            Tint,
            Over,
            Mix,
            Instances,
            Rings,
            Checkerboard,
            Waves,
            Spiral,
            Tunnel,
            InputA,
            InputB,
        ]
        .into_iter()
        .map(Self::spec)
    }
}

pub fn invalid(message: impl Into<String>) -> ProjectError {
    ProjectError::Invalid(message.into())
}

impl Patch {
    /// Validates all connections and returns dependencies before consumers.
    /// Detached nodes may have unwired inputs while an active branch must be complete.
    pub fn order(&self) -> Result<Vec<&Node>> {
        if !valid_text(&self.id)
            || !valid_text(&self.name)
            || self.nodes.len() > MAX_NODES
            || self.edges.len() > MAX_NODES * 5
        {
            return Err(invalid("invalid graph patch identity or size"));
        }
        if self.kind == PatchKind::Generator
            && !(MIN_DURATION..=MAX_DURATION).contains(&self.duration)
        {
            return Err(invalid(format!(
                "generator duration must be {MIN_DURATION} to {MAX_DURATION} seconds"
            )));
        }
        let mut nodes = BTreeMap::new();
        for node in &self.nodes {
            let spec = node.kind.spec();
            if !valid_text(&node.id)
                || !node.x.is_finite()
                || !node.y.is_finite()
                || node.x.abs() > MAX_COORDINATE
                || node.y.abs() > MAX_COORDINATE
                || node.values.iter().any(|(name, value)| {
                    !value.is_finite()
                        || value.abs() > 1_000_000.0
                        || !spec
                            .inputs
                            .iter()
                            .any(|p| p.name == name && p.default.is_some())
                })
                || nodes.insert(node.id.as_str(), node).is_some()
            {
                return Err(invalid(format!(
                    "invalid or duplicate graph node {}",
                    node.id
                )));
            }
            if !spec.patch_kinds.is_empty() && !spec.patch_kinds.contains(&self.kind) {
                return Err(invalid(format!(
                    "image input is unavailable at node {}",
                    node.id
                )));
            }
        }
        let mut inputs = BTreeMap::new();
        for edge in &self.edges {
            let from = nodes.get(edge.from.as_str());
            let to = nodes.get(edge.to.as_str());
            let types = from.zip(to).and_then(|(from, to)| {
                let dest = to
                    .kind
                    .spec()
                    .inputs
                    .iter()
                    .find(|p| p.name == edge.input)?;
                Some((from.kind.spec().output, dest.ty))
            });
            if !types.is_some_and(|(a, b)| a == b)
                || inputs
                    .insert((edge.to.as_str(), edge.input.as_str()), edge.from.as_str())
                    .is_some()
            {
                return Err(invalid(format!(
                    "invalid or duplicate wire to {}.{}",
                    edge.to, edge.input
                )));
            }
        }
        let output = nodes
            .get(self.output.as_str())
            .filter(|node| node.kind.spec().output == ValueType::Image)
            .ok_or_else(|| invalid("graph needs an image output"))?;
        let mut done = BTreeSet::new();
        let mut visiting = BTreeSet::new();
        let mut reachable = Vec::new();
        visit(
            output,
            &nodes,
            &inputs,
            &mut visiting,
            &mut done,
            &mut reachable,
            true,
        )?;
        let mut detached = Vec::new();
        for node in &self.nodes {
            visit(
                node,
                &nodes,
                &inputs,
                &mut visiting,
                &mut done,
                &mut detached,
                false,
            )?;
        }
        Ok(reachable)
    }
}

pub(crate) fn valid_text(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 128 && !text.chars().any(char::is_control)
}

fn visit<'a>(
    node: &'a Node,
    nodes: &BTreeMap<&str, &'a Node>,
    inputs: &BTreeMap<(&str, &str), &str>,
    visiting: &mut BTreeSet<&'a str>,
    done: &mut BTreeSet<&'a str>,
    ordered: &mut Vec<&'a Node>,
    complete: bool,
) -> Result<()> {
    if done.contains(node.id.as_str()) {
        return Ok(());
    }
    if !visiting.insert(&node.id) {
        return Err(invalid(format!("the graph loops through node {}", node.id)));
    }
    for port in node.kind.spec().inputs {
        if let Some(from) = inputs.get(&(node.id.as_str(), port.name)) {
            if let Some(source) = nodes.get(from) {
                visit(source, nodes, inputs, visiting, done, ordered, complete)?;
            }
        } else if complete && port.default.is_none() {
            return Err(invalid(format!("connect {}.{}", node.id, port.name)));
        }
    }
    visiting.remove(node.id.as_str());
    done.insert(&node.id);
    ordered.push(node);
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct PatchFile {
    version: u32,
    patch: Patch,
}

pub fn read(path: &std::path::Path) -> Result<Patch> {
    use std::io::Read as _;
    const MAX_FILE: u64 = 256 * 1024;
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(invalid("graph file is too large"));
    }
    let file: PatchFile = serde_json::from_slice(&bytes).map_err(|err| invalid(err.to_string()))?;
    if file.version != 1 {
        return Err(invalid("unsupported graph file version"));
    }
    file.patch.order()?;
    Ok(file.patch)
}

pub fn write(path: &std::path::Path, patch: &Patch) -> Result<()> {
    patch.order()?;
    let file = PatchFile {
        version: 1,
        patch: patch.clone(),
    };
    let bytes = serde_json::to_vec_pretty(&file).map_err(|err| invalid(err.to_string()))?;
    crate::vj_presets::write_atomic(path, &bytes)
}
