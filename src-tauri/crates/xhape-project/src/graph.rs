use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::generator::{Generator, TextAlign, TextLines};
use crate::vj::{DEFAULT_DURATION, MAX_DURATION, MIN_DURATION};
use crate::{ProjectError, Result};

mod edit;
mod groups;
mod macros;
mod presets;
pub mod shader;
pub use edit::{CanvasEdit, CanvasEditResult};
pub use groups::{Group, GroupBox, Inlet, MacroTag, Outlet, Port, ScopeView, ViewEdge, ViewEnd};
pub use macros::{Macro, MacroInput};
pub use presets::{effect_presets, generator_presets, mixer_presets};

const MAX_NODES: usize = 64;
const MAX_PATCHES: usize = 64;
const MAX_GROUPS: usize = 32;
const MAX_MACROS: usize = 64;
const MAX_COORDINATE: f32 = 100_000.0;
pub const MAX_EXPOSED_INPUTS: usize = 32;
/// Most filter nodes a graph can use; each one renders its input in a pass of its own.
pub const MAX_FILTER_NODES: usize = 8;
/// Most media nodes (a video or image, a live input, a text block) a graph can use; each one's
/// picture is a texture its passes read.
pub const MAX_MEDIA_NODES: usize = 4;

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
    /// Reusable subgraphs; a patch's linked subgraph is a copy of one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macros: Vec<Macro>,
}

impl Library {
    pub fn generator(&self, id: &str) -> Option<&Patch> {
        self.patches
            .iter()
            .chain(generator_presets())
            .find(|patch| patch.kind == PatchKind::Generator && patch.id == id)
    }

    /// The effect graph `id`: one of the project's, or a built-in one.
    pub fn effect(&self, id: &str) -> Option<&Patch> {
        self.patches
            .iter()
            .chain(effect_presets())
            .find(|patch| patch.kind == PatchKind::Effect && patch.id == id)
    }

    /// The mixer graph `id`: one of the project's, or a built-in one.
    pub fn mixer(&self, id: &str) -> Option<&Patch> {
        self.patches
            .iter()
            .chain(mixer_presets())
            .find(|patch| patch.kind == PatchKind::Mixer && patch.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.patches.is_empty() && self.active.is_empty() && self.macros.is_empty()
    }

    /// The exposed input of the generator, effect or mixer graph `patch` that `key` names.
    pub fn control(&self, patch: &str, key: &str) -> Option<&ExposedInput> {
        self.generator(patch)
            .or_else(|| self.effect(patch))
            .or_else(|| self.mixer(patch))?
            .exposed
            .iter()
            .find(|field| field.key() == key)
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
        if self.macros.len() > MAX_MACROS {
            return Err(invalid("too many graph macros"));
        }
        let mut macros = BTreeSet::new();
        for item in &self.macros {
            if !macros.insert(&item.id) {
                return Err(invalid("duplicate graph macro ID"));
            }
            item.check()?;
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
#[serde(from = "RawPatch")]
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exposed: Vec<ExposedInput>,
    /// Subgraphs: nodes drawn as one box. They change nothing in the picture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Comment {
    pub id: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
}

fn default_duration() -> f32 {
    DEFAULT_DURATION
}

/// How an exposed input is controlled from the VJ window; the value on the patch node is its default.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Control {
    /// A number from `min` to `max`.
    Number { min: f32, max: f32 },
    /// Off (0) or on (1).
    Toggle,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ExposedInput {
    pub node: String,
    pub input: String,
    pub name: String,
    pub control: Control,
}

impl Control {
    /// The control a new exposed input starts with: a number in the input's own `range`, or else
    /// from 0 to 1, widened to twice the `value` when that lies outside.
    pub fn starting(range: Option<(f32, f32)>, value: f32) -> Self {
        let (min, max) = range.unwrap_or(((value * 2.0).min(0.0), (value * 2.0).max(1.0)));
        Self::Number { min, max }
    }
}

impl ExposedInput {
    /// The key a clip or an effect stores its own value of this input under, and a mapping,
    /// modulation or dashboard link names it by. Input names have no dot, so it is unambiguous.
    pub fn key(&self) -> String {
        format!("{}.{}", self.node, self.input)
    }

    /// The range of its values; a toggle's is 0 to 1.
    pub fn range(&self) -> (f32, f32) {
        match self.control {
            Control::Number { min, max } => (min, max),
            Control::Toggle => (0.0, 1.0),
        }
    }

    /// `value` as this control can hold it: inside the range, or 0 or 1 for a toggle.
    pub fn fit(&self, value: f32) -> f32 {
        match self.control {
            Control::Number { min, max } if min < max => value.clamp(min, max),
            Control::Number { .. } => value,
            Control::Toggle => f32::from(value >= 0.5),
        }
    }

    pub fn is_toggle(&self) -> bool {
        self.control == Control::Toggle
    }
}

/// A patch as it is read: a file from before controls had a type and a range has none.
#[derive(Deserialize)]
struct RawPatch {
    id: String,
    name: String,
    kind: PatchKind,
    #[serde(default = "default_duration")]
    duration: f32,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    output: String,
    #[serde(default)]
    comments: Vec<Comment>,
    #[serde(default)]
    exposed: Vec<RawExposed>,
    #[serde(default)]
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct RawExposed {
    node: String,
    input: String,
    name: String,
    #[serde(default)]
    control: Option<Control>,
}

impl From<RawPatch> for Patch {
    /// A control left out is a number: the input's own range, or 0 to 1 widened to twice its
    /// value when that is larger. Each default is then brought into its control.
    fn from(raw: RawPatch) -> Self {
        let mut nodes = raw.nodes;
        let exposed = raw
            .exposed
            .into_iter()
            .map(|field| {
                let node = nodes.iter_mut().find(|node| node.id == field.node);
                let input = node.as_ref().and_then(|node| {
                    node.kind
                        .spec()
                        .inputs
                        .iter()
                        .find(|p| p.name == field.input)
                });
                let value = node
                    .as_ref()
                    .and_then(|node| node.values.get(&field.input))
                    .copied()
                    .or_else(|| input.and_then(|p| p.default))
                    .unwrap_or_default();
                let control = field
                    .control
                    .unwrap_or_else(|| Control::starting(input.and_then(|p| p.range), value));
                let field = ExposedInput {
                    node: field.node,
                    input: field.input,
                    name: field.name,
                    control,
                };
                if let Some(slot) = node.and_then(|node| node.values.get_mut(&field.input)) {
                    *slot = field.fit(*slot);
                }
                field
            })
            .collect();
        Self {
            id: raw.id,
            name: raw.name,
            kind: raw.kind,
            duration: raw.duration,
            nodes,
            edges: raw.edges,
            output: raw.output,
            comments: raw.comments,
            exposed,
            groups: raw.groups,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Node {
    pub id: String,
    pub kind: NodeKind,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub values: BTreeMap<String, f32>,
    /// The WGSL of a Shader node; `None` runs [`shader::DEFAULT_SHADER`]. Only a Shader node has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// What a media node shows; `None` shows nothing. Only a media node has it, and its kind must
    /// match the node's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<NodeMedia>,
}

/// What a media node brings into the graph. A video or image missing from the project, a device
/// that is not connected: each shows as a transparent picture, never as an error.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum NodeMedia {
    /// A video, image or SVG of the project's media (`Project::videos`), by asset id.
    Asset { asset: String },
    /// The newest picture of a camera or capture card, by device name.
    Live { device: String },
    /// A text block; the size is a fraction of the picture's height.
    Text {
        text: String,
        font: String,
        size: f32,
        colour: String,
        #[serde(default)]
        align: TextAlign,
    },
}

impl NodeMedia {
    /// The text block of a text node as a generator, which draws it; `None` for the others.
    pub fn text_block(&self) -> Option<Generator> {
        match self {
            Self::Text {
                text,
                font,
                size,
                colour,
                align,
            } => Some(Generator::Text {
                text: text.clone(),
                font: font.clone(),
                style: "Bold".into(),
                size: *size,
                colour: colour.clone(),
                opacity: 1.0,
                align: *align,
                position_x: 0.5,
                position_y: 0.5,
                rotation: 0.0,
                tracking: 0.0,
                leading: 0.0,
                lines: TextLines::All,
                line: 0,
                advance: 0,
            }),
            _ => None,
        }
    }

    /// Whether it is what a node of `kind` shows.
    fn fits(&self, kind: NodeKind) -> bool {
        matches!(
            (self, kind),
            (Self::Asset { .. }, NodeKind::Media)
                | (Self::Live { .. }, NodeKind::LiveInput)
                | (Self::Text { .. }, NodeKind::Text)
        )
    }

    fn check(&self) -> Result<()> {
        match self {
            Self::Asset { asset } if !valid_text(asset) => {
                Err(invalid("a media node's asset name is not valid"))
            }
            // No device chosen yet is fine: it shows nothing.
            Self::Live { device } if device.len() > 128 || device.chars().any(char::is_control) => {
                Err(invalid("a media node's device name is not valid"))
            }
            Self::Asset { .. } | Self::Live { .. } => Ok(()),
            Self::Text { .. } => self.text_block().map_or(Ok(()), |text| text.validate()),
        }
    }
}

impl Node {
    /// Whether its id, position and values are in range.
    pub(crate) fn is_sound(&self) -> bool {
        let spec = self.kind.spec();
        valid_text(&self.id)
            && self.x.is_finite()
            && self.y.is_finite()
            && self.x.abs() <= MAX_COORDINATE
            && self.y.abs() <= MAX_COORDINATE
            && self.values.iter().all(|(name, value)| {
                value.is_finite()
                    && value.abs() <= 1_000_000.0
                    && spec
                        .inputs
                        .iter()
                        .any(|p| p.name == name && p.default.is_some())
            })
    }

    /// Checks its media and its shader code.
    pub(crate) fn check_content(&self) -> Result<()> {
        if let Some(media) = &self.media {
            if !media.fits(self.kind) {
                return Err(invalid(format!(
                    "node {} cannot show that kind of media",
                    self.id
                )));
            }
            media
                .check()
                .map_err(|why| invalid(format!("media node {}: {why}", self.id)))?;
        }
        match (&self.code, self.kind) {
            (Some(code), NodeKind::Shader) => shader::check(code)
                .map_err(|why| invalid(format!("shader node {}: {why}", self.id))),
            (Some(_), _) => Err(invalid(format!(
                "only a shader node holds code (node {})",
                self.id
            ))),
            _ => Ok(()),
        }
    }

    /// The code a Shader node runs.
    pub fn shader_code(&self) -> &str {
        self.code.as_deref().unwrap_or(shader::DEFAULT_SHADER)
    }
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
    /// How far a transition is, 0 to 1: only in a mixer graph, and 1 outside a transition.
    Transition,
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
    Subtract,
    Divide,
    Min,
    Max,
    Clamp,
    Remap,
    Abs,
    Fract,
    Floor,
    Step,
    Smoothstep,
    Power,
    Lfo,
    Random,
    Noise,
    Simplex,
    Fbm,
    Voronoi,
    Hsv,
    Levels,
    BrightnessContrast,
    Invert,
    Threshold,
    LumaKey,
    ChromaKey,
    GradientMap,
    Blend,
    Polar,
    Mirror,
    Kaleidoscope,
    Tile,
    Displace,
    Polygon,
    Star,
    Ring,
    RoundedRect,
    Line,
    Blur,
    Bloom,
    Edges,
    Sharpen,
    Feedback,
    Trails,
    Shader,
    Media,
    LiveInput,
    Text,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<(f32, f32)>,
    /// The names of a choice: the input is then the number of one of them, from 0.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub options: &'static [&'static str],
}

/// Where the editor lists a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Signals,
    Math,
    Shapes,
    Patterns,
    Colour,
    Uv,
    Compose,
    /// Nodes that read their input at more than one point.
    Filters,
    /// Nodes that remember the frames before.
    History,
    Inputs,
}

#[derive(Serialize)]
pub struct Spec {
    pub kind: NodeKind,
    pub category: Category,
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
        step: Some(0.01),
        range: None,
        options: &[],
    }
}

const fn discrete(name: &'static str, value: f32, step: f32) -> Input {
    Input {
        step: Some(step),
        ..scalar(name, value)
    }
}

const fn unit(name: &'static str, value: f32) -> Input {
    Input {
        range: Some((0.0, 1.0)),
        ..scalar(name, value)
    }
}

const fn count(name: &'static str, value: f32) -> Input {
    Input {
        range: Some((1.0, 32.0)),
        ..discrete(name, value, 1.0)
    }
}

const fn image(name: &'static str) -> Input {
    Input {
        name,
        ty: ValueType::Image,
        default: None,
        step: None,
        range: None,
        options: &[],
    }
}

/// A number kept between `low` and `high` by its slider.
const fn bounded(name: &'static str, value: f32, low: f32, high: f32) -> Input {
    Input {
        range: Some((low, high)),
        ..scalar(name, value)
    }
}

/// A whole number from `low` to `high`.
const fn whole(name: &'static str, value: f32, low: f32, high: f32) -> Input {
    Input {
        range: Some((low, high)),
        ..discrete(name, value, 1.0)
    }
}

/// One of `options`, by its place in the list.
const fn choice(name: &'static str, value: f32, options: &'static [&'static str]) -> Input {
    Input {
        options,
        ..whole(name, value, 0.0, options.len() as f32 - 1.0)
    }
}

/// The layer blends a Blend node offers: the first 21 of `vj::Blend::ALL`, which the graph blends
/// with the same shader code. The keys and masks need a layer's own cover, so they are left out.
pub const BLEND_MODES: &[&str] = &[
    "alpha",
    "add",
    "subtract",
    "multiply",
    "screen",
    "lighten",
    "darken",
    "difference",
    "exclusion",
    "overlay",
    "softLight",
    "hardLight",
    "colorDodge",
    "colorBurn",
    "linearLight",
    "vividLight",
    "pinLight",
    "hue",
    "saturation",
    "color",
    "luminosity",
];

impl NodeKind {
    pub fn spec(self) -> Spec {
        use NodeKind::*;
        use ValueType::Image;
        let (output, inputs): (_, &'static [Input]) = match self {
            Scalar => (ValueType::Scalar, const { &[scalar("value", 1.0)] }),
            Time | Tempo | Beat | Bass | Mid | Treble | Level | Transition => {
                (ValueType::Scalar, const { &[] })
            }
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
                        unit("red", 0.52),
                        unit("green", 0.9),
                        unit("blue", 0.3),
                        unit("alpha", 1.0),
                    ]
                },
            ),
            Gradient => (
                Image,
                const {
                    &[
                        image("a"),
                        image("b"),
                        discrete("angle", 0.0, 1.0),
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
                        discrete("rotation", 0.0, 1.0),
                    ]
                },
            ),
            Tint => (
                Image,
                const {
                    &[
                        image("image"),
                        unit("red", 1.0),
                        unit("green", 1.0),
                        unit("blue", 1.0),
                        unit("alpha", 1.0),
                    ]
                },
            ),
            Over => (Image, const { &[image("a"), image("b")] }),
            Mix => (
                Image,
                const { &[image("a"), image("b"), unit("amount", 0.5)] },
            ),
            Instances => (
                Image,
                const { &[image("image"), count("columns", 3.0), count("rows", 3.0)] },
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
            Subtract => (
                ValueType::Scalar,
                const { &[scalar("a", 0.0), scalar("b", 0.0)] },
            ),
            Divide => (
                ValueType::Scalar,
                const { &[scalar("a", 1.0), scalar("b", 1.0)] },
            ),
            Min | Max => (
                ValueType::Scalar,
                const { &[scalar("a", 0.0), scalar("b", 1.0)] },
            ),
            Clamp => (
                ValueType::Scalar,
                const { &[scalar("value", 0.0), scalar("min", 0.0), scalar("max", 1.0)] },
            ),
            Remap => (
                ValueType::Scalar,
                const {
                    &[
                        scalar("value", 0.0),
                        scalar("inMin", 0.0),
                        scalar("inMax", 1.0),
                        scalar("outMin", 0.0),
                        scalar("outMax", 1.0),
                    ]
                },
            ),
            Abs | Fract | Floor => (ValueType::Scalar, const { &[scalar("value", 0.0)] }),
            Step => (
                ValueType::Scalar,
                const { &[scalar("edge", 0.5), scalar("value", 0.0)] },
            ),
            Smoothstep => (
                ValueType::Scalar,
                const {
                    &[
                        scalar("edge0", 0.0),
                        scalar("edge1", 1.0),
                        scalar("value", 0.0),
                    ]
                },
            ),
            Power => (
                ValueType::Scalar,
                const { &[scalar("base", 1.0), scalar("exponent", 2.0)] },
            ),
            Lfo => (
                ValueType::Scalar,
                const {
                    &[
                        choice(
                            "shape",
                            0.0,
                            &["sine", "triangle", "sawUp", "sawDown", "square"],
                        ),
                        bounded("beats", 1.0, 0.0625, 64.0),
                        unit("phase", 0.0),
                    ]
                },
            ),
            Random => (
                ValueType::Scalar,
                const {
                    &[
                        bounded("beats", 1.0, 0.0625, 64.0),
                        discrete("seed", 0.0, 1.0),
                    ]
                },
            ),
            Noise | Simplex => (
                Image,
                const {
                    &[
                        image("a"),
                        image("b"),
                        scalar("density", 4.0),
                        scalar("phase", 0.0),
                    ]
                },
            ),
            Fbm => (
                Image,
                const {
                    &[
                        image("a"),
                        image("b"),
                        scalar("density", 3.0),
                        scalar("phase", 0.0),
                        whole("octaves", 4.0, 1.0, 6.0),
                    ]
                },
            ),
            Voronoi => (
                Image,
                const {
                    &[
                        image("a"),
                        image("b"),
                        scalar("density", 5.0),
                        scalar("phase", 0.0),
                        unit("edges", 0.0),
                    ]
                },
            ),
            Hsv => (
                Image,
                const {
                    &[
                        image("image"),
                        whole("hue", 0.0, -180.0, 180.0),
                        bounded("saturation", 1.0, 0.0, 2.0),
                        bounded("value", 1.0, 0.0, 2.0),
                    ]
                },
            ),
            Levels => (
                Image,
                const {
                    &[
                        image("image"),
                        unit("black", 0.0),
                        unit("white", 1.0),
                        bounded("gamma", 1.0, 0.1, 4.0),
                    ]
                },
            ),
            BrightnessContrast => (
                Image,
                const {
                    &[
                        image("image"),
                        bounded("brightness", 0.0, -1.0, 1.0),
                        bounded("contrast", 1.0, 0.0, 3.0),
                    ]
                },
            ),
            Invert => (Image, const { &[image("image"), unit("amount", 1.0)] }),
            Threshold => (
                Image,
                const {
                    &[
                        image("image"),
                        unit("level", 0.5),
                        bounded("softness", 0.05, 0.0, 0.5),
                    ]
                },
            ),
            LumaKey => (
                Image,
                const {
                    &[
                        image("image"),
                        unit("level", 0.5),
                        bounded("softness", 0.1, 0.0, 0.5),
                        whole("invert", 0.0, 0.0, 1.0),
                    ]
                },
            ),
            ChromaKey => (
                Image,
                const {
                    &[
                        image("image"),
                        unit("red", 0.0),
                        unit("green", 1.0),
                        unit("blue", 0.0),
                        bounded("tolerance", 0.2, 0.0, 1.0),
                        bounded("softness", 0.1, 0.0, 1.0),
                    ]
                },
            ),
            GradientMap => (Image, const { &[image("image"), image("a"), image("b")] }),
            Blend => (
                Image,
                const {
                    &[
                        image("top"),
                        image("base"),
                        choice("mode", 0.0, BLEND_MODES),
                        unit("amount", 1.0),
                    ]
                },
            ),
            Polar => (
                Image,
                const { &[image("image"), discrete("rotation", 0.0, 1.0)] },
            ),
            Mirror => (
                Image,
                const {
                    &[
                        image("image"),
                        choice("axis", 0.0, &["horizontal", "vertical", "both"]),
                    ]
                },
            ),
            Kaleidoscope => (
                Image,
                const {
                    &[
                        image("image"),
                        whole("segments", 6.0, 2.0, 32.0),
                        discrete("rotation", 0.0, 1.0),
                    ]
                },
            ),
            Tile => (
                Image,
                const {
                    &[
                        image("image"),
                        count("columns", 2.0),
                        count("rows", 2.0),
                        scalar("offsetX", 0.0),
                        scalar("offsetY", 0.0),
                        whole("mirror", 0.0, 0.0, 1.0),
                    ]
                },
            ),
            Displace => (
                Image,
                const {
                    &[
                        image("image"),
                        image("map"),
                        bounded("amount", 0.1, -1.0, 1.0),
                        discrete("angle", 0.0, 1.0),
                    ]
                },
            ),
            Polygon => (
                Image,
                const {
                    &[
                        image("image"),
                        whole("sides", 6.0, 3.0, 32.0),
                        scalar("radius", 0.25),
                        discrete("rotation", 0.0, 1.0),
                    ]
                },
            ),
            Star => (
                Image,
                const {
                    &[
                        image("image"),
                        whole("points", 5.0, 3.0, 32.0),
                        scalar("outer", 0.3),
                        scalar("inner", 0.13),
                        discrete("rotation", 0.0, 1.0),
                    ]
                },
            ),
            Ring => (
                Image,
                const {
                    &[
                        image("image"),
                        scalar("radius", 0.25),
                        scalar("width", 0.05),
                    ]
                },
            ),
            RoundedRect => (
                Image,
                const {
                    &[
                        image("image"),
                        scalar("width", 0.5),
                        scalar("height", 0.3),
                        scalar("radius", 0.08),
                    ]
                },
            ),
            Line => (
                Image,
                const {
                    &[
                        image("image"),
                        discrete("angle", 0.0, 1.0),
                        scalar("thickness", 0.02),
                        scalar("length", 0.6),
                    ]
                },
            ),
            Blur => (
                Image,
                const { &[image("image"), bounded("radius", 2.0, 0.0, 10.0)] },
            ),
            Bloom => (
                Image,
                const {
                    &[
                        image("image"),
                        unit("threshold", 0.6),
                        bounded("radius", 3.0, 0.0, 10.0),
                        bounded("intensity", 1.0, 0.0, 4.0),
                    ]
                },
            ),
            Edges => (
                Image,
                const { &[image("image"), bounded("strength", 1.0, 0.0, 4.0)] },
            ),
            Sharpen => (
                Image,
                const { &[image("image"), bounded("amount", 1.0, 0.0, 4.0)] },
            ),
            Feedback => (
                Image,
                const {
                    &[
                        image("image"),
                        unit("amount", 0.97),
                        bounded("zoom", 1.01, 0.9, 1.1),
                        bounded("rotation", 0.0, -360.0, 360.0),
                        bounded("offsetX", 0.0, -1.0, 1.0),
                        bounded("offsetY", 0.0, -1.0, 1.0),
                    ]
                },
            ),
            Trails => (Image, const { &[image("image"), unit("decay", 0.95)] }),
            Shader => (
                Image,
                const {
                    &[
                        image("source"),
                        scalar("a", 0.0),
                        scalar("b", 0.0),
                        scalar("c", 0.0),
                        scalar("d", 0.0),
                        scalar("e", 0.0),
                        scalar("f", 0.0),
                        scalar("g", 0.0),
                        scalar("h", 0.0),
                    ]
                },
            ),
            Media => (
                Image,
                const {
                    &[
                        scalar("speed", 1.0),
                        scalar("offset", 0.0),
                        unit("opacity", 1.0),
                    ]
                },
            ),
            LiveInput | Text => (Image, const { &[unit("opacity", 1.0)] }),
            InputA | InputB => (Image, const { &[] }),
        };
        let patch_kinds: &'static [PatchKind] = match self {
            // Their pictures are uploaded for the passes of a clip's graph.
            Media | LiveInput | Text => &[PatchKind::Generator],
            InputA => &[PatchKind::Effect, PatchKind::Mixer],
            InputB => &[PatchKind::Mixer],
            Transition => &[PatchKind::Mixer],
            // Mixers draw in one pass for now.
            Blur | Bloom | Edges | Sharpen | Feedback | Trails => {
                &[PatchKind::Generator, PatchKind::Effect]
            }
            _ => &[],
        };
        Spec {
            kind: self,
            category: self.category(),
            output,
            inputs,
            patch_kinds,
        }
    }

    pub fn category(self) -> Category {
        use NodeKind::*;
        match self {
            Scalar | Time | Tempo | Beat | Bass | Mid | Treble | Level | Transition | Lfo
            | Random => Category::Signals,
            Add | Multiply | Sine | Subtract | Divide | Min | Max | Clamp | Remap | Abs | Fract
            | Floor | Step | Smoothstep | Power => Category::Math,
            Circle | Rectangle | Polygon | Star | Ring | RoundedRect | Line => Category::Shapes,
            Color | Gradient | Rings | Checkerboard | Waves | Spiral | Tunnel | Noise | Simplex
            | Fbm | Voronoi => Category::Patterns,
            Tint | Hsv | Levels | BrightnessContrast | Invert | Threshold | LumaKey | ChromaKey
            | GradientMap => Category::Colour,
            Transform | Instances | Polar | Mirror | Kaleidoscope | Tile | Displace => Category::Uv,
            Over | Mix | Blend | Shader => Category::Compose,
            Blur | Bloom | Edges | Sharpen => Category::Filters,
            Feedback | Trails => Category::History,
            InputA | InputB | Media | LiveInput | Text => Category::Inputs,
        }
    }

    /// A media node: it shows a picture from outside the graph, which is uploaded for its passes.
    pub fn is_media(self) -> bool {
        matches!(self, NodeKind::Media | NodeKind::LiveInput | NodeKind::Text)
    }

    /// A filter: it reads its image at more than one point, or remembers the frames before, so
    /// the picture it reads is drawn first, in a pass of its own, and it is not part of the
    /// single shader the other nodes make.
    pub fn is_filter(self) -> bool {
        use NodeKind::*;
        matches!(self, Blur | Bloom | Edges | Sharpen | Feedback | Trails)
    }

    /// A filter that keeps its last output to draw it again in the next frame.
    pub fn keeps_history(self) -> bool {
        matches!(self, NodeKind::Feedback | NodeKind::Trails)
    }

    /// Every node, grouped by category in the order the editor lists them.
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
            Transition,
            Lfo,
            Random,
            Add,
            Subtract,
            Multiply,
            Divide,
            Min,
            Max,
            Clamp,
            Remap,
            Abs,
            Fract,
            Floor,
            Step,
            Smoothstep,
            Power,
            Sine,
            Circle,
            Rectangle,
            RoundedRect,
            Polygon,
            Star,
            Ring,
            Line,
            Color,
            Gradient,
            Rings,
            Checkerboard,
            Waves,
            Spiral,
            Tunnel,
            Noise,
            Simplex,
            Fbm,
            Voronoi,
            Tint,
            Hsv,
            Levels,
            BrightnessContrast,
            Invert,
            Threshold,
            LumaKey,
            ChromaKey,
            GradientMap,
            Transform,
            Instances,
            Tile,
            Mirror,
            Kaleidoscope,
            Polar,
            Displace,
            Over,
            Mix,
            Blend,
            Shader,
            Blur,
            Bloom,
            Edges,
            Sharpen,
            Feedback,
            Trails,
            InputA,
            InputB,
            Media,
            LiveInput,
            Text,
        ]
        .into_iter()
        .map(Self::spec)
    }
}

pub fn invalid(message: impl Into<String>) -> ProjectError {
    ProjectError::Invalid(message.into())
}

impl Patch {
    pub fn set_exposed_value(&mut self, node: &str, input: &str, value: f32) -> Result<()> {
        if !value.is_finite() || value.abs() > 1_000_000.0 {
            return Err(invalid("invalid graph parameter value"));
        }
        let Some(field) = self
            .exposed
            .iter()
            .find(|field| field.node == node && field.input == input)
        else {
            return Err(invalid("the graph parameter is no longer exposed"));
        };
        let value = field.fit(value);
        let node = self
            .nodes
            .iter_mut()
            .find(|item| item.id == node)
            .ok_or_else(|| invalid("the graph parameter node is missing"))?;
        node.values.insert(input.to_owned(), value);
        Ok(())
    }

    /// The media nodes that make the picture, in the order the graph draws them.
    pub fn media_nodes(&self) -> Vec<&Node> {
        self.order()
            .map(|order| order.into_iter().filter(|n| n.kind.is_media()).collect())
            .unwrap_or_default()
    }

    /// Validates all connections and returns dependencies before consumers.
    /// Detached nodes may have unwired inputs while an active branch must be complete.
    pub fn order(&self) -> Result<Vec<&Node>> {
        if !valid_text(&self.id)
            || !valid_text(&self.name)
            || self.nodes.len() > MAX_NODES
            || self.edges.len() > MAX_NODES * 5
            || self.exposed.len() > MAX_EXPOSED_INPUTS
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
            if !node.is_sound() || nodes.insert(node.id.as_str(), node).is_some() {
                return Err(invalid(format!(
                    "invalid or duplicate graph node {}",
                    node.id
                )));
            }
            node.check_content()?;
            if !spec.patch_kinds.is_empty() && !spec.patch_kinds.contains(&self.kind) {
                return Err(invalid(if node.kind.is_filter() {
                    format!(
                        "filters are not available in mixer graphs yet (node {})",
                        node.id
                    )
                } else if node.kind.is_media() {
                    format!(
                        "media nodes are only available in generator graphs (node {})",
                        node.id
                    )
                } else if node.kind == NodeKind::Transition {
                    format!(
                        "the transition node is only available in mixer graphs (node {})",
                        node.id
                    )
                } else {
                    format!("image input is unavailable at node {}", node.id)
                }));
            }
        }
        self.validate_comments(&nodes)?;
        self.validate_groups(&nodes)?;
        let mut inputs = BTreeMap::new();
        for edge in &self.edges {
            let from = nodes.get(edge.from.as_str());
            let to = nodes.get(edge.to.as_str());
            // The player reads them before the graph is drawn, so they hold numbers, not wires.
            if to.is_some_and(|to| to.kind == NodeKind::Media)
                && matches!(edge.input.as_str(), "speed" | "offset")
            {
                return Err(invalid(format!(
                    "set {}.{} on the node: it cannot be wired",
                    edge.to, edge.input
                )));
            }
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
        let mut exposed = BTreeSet::new();
        for field in &self.exposed {
            let key = (field.node.as_str(), field.input.as_str());
            if !valid_text(&field.name)
                || !exposed.insert(key)
                || inputs.contains_key(&key)
                || !valid_control(field.control)
                || !nodes
                    .get(key.0)
                    .and_then(|node| node.values.get(key.1))
                    .is_some_and(|&value| field.fit(value) == value)
            {
                return Err(invalid("invalid or duplicate exposed graph input"));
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
        if reachable
            .iter()
            .filter(|node| node.kind.is_filter())
            .count()
            > MAX_FILTER_NODES
        {
            return Err(invalid(format!(
                "a graph can use at most {MAX_FILTER_NODES} filter nodes"
            )));
        }
        if reachable.iter().filter(|node| node.kind.is_media()).count() > MAX_MEDIA_NODES {
            return Err(invalid(format!(
                "a graph can use at most {MAX_MEDIA_NODES} media nodes"
            )));
        }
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

pub(crate) fn valid_control(control: Control) -> bool {
    match control {
        Control::Number { min, max } => {
            min.is_finite()
                && max.is_finite()
                && min < max
                && min.abs().max(max.abs()) <= 1_000_000.0
        }
        Control::Toggle => true,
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
        } else if complete && port.default.is_none() && !(node.kind == NodeKind::Shader) {
            // A shader's image is optional: a generator has none to give it.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_lists_every_node_once_with_defaults_inside_their_ranges() {
        let specs: Vec<Spec> = NodeKind::catalog().collect();
        let kinds: BTreeSet<String> = specs
            .iter()
            .map(|spec| serde_json::to_string(&spec.kind).unwrap())
            .collect();
        assert_eq!(kinds.len(), specs.len());
        for spec in &specs {
            for input in spec.inputs {
                if let (Some(value), Some((low, high))) = (input.default, input.range) {
                    assert!(
                        low <= value && value <= high,
                        "{:?}.{}",
                        spec.kind,
                        input.name
                    );
                }
            }
        }
    }

    #[test]
    fn a_choice_input_is_a_whole_number_over_its_options() {
        let spec = NodeKind::Lfo.spec();
        let shape = &spec.inputs[0];
        assert_eq!(shape.options.len(), 5);
        assert_eq!(shape.range, Some((0.0, 4.0)));
        assert_eq!(shape.step, Some(1.0));
        let json = serde_json::to_value(shape).unwrap();
        assert_eq!(json["options"][2], "sawUp");
        let plain = serde_json::to_value(&NodeKind::Add.spec().inputs[0]).unwrap();
        assert!(plain.get("options").is_none());
    }

    #[test]
    fn the_blend_node_offers_the_layer_blends_in_the_order_of_the_shader() {
        let names: Vec<String> = crate::vj::Blend::ALL
            .iter()
            .take(BLEND_MODES.len())
            .map(|blend| {
                serde_json::to_value(blend)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(names, BLEND_MODES);
        assert_eq!(
            serde_json::to_value(crate::vj::Blend::ALL[BLEND_MODES.len()]).unwrap(),
            "alphaCut"
        );
    }

    /// A solid colour through `count` blurs.
    fn blurred(kind: PatchKind, count: usize) -> Patch {
        let node = |id: String, kind| Node {
            id,
            kind,
            x: 0.0,
            y: 0.0,
            values: Default::default(),
            code: None,
            media: None,
        };
        let mut nodes = vec![node("0".into(), NodeKind::Color)];
        let mut edges = Vec::new();
        for at in 1..=count {
            nodes.push(node(at.to_string(), NodeKind::Blur));
            edges.push(Edge {
                from: (at - 1).to_string(),
                to: at.to_string(),
                input: "image".into(),
            });
        }
        Patch {
            id: "blurred".into(),
            name: "Blurred".into(),
            kind,
            duration: DEFAULT_DURATION,
            nodes,
            edges,
            output: count.to_string(),
            comments: Vec::new(),
            exposed: Vec::new(),
            groups: Vec::new(),
        }
    }

    #[test]
    fn a_graph_can_use_a_limited_number_of_filters() {
        blurred(PatchKind::Generator, MAX_FILTER_NODES)
            .order()
            .unwrap();
        let error = blurred(PatchKind::Generator, MAX_FILTER_NODES + 1)
            .order()
            .unwrap_err();
        assert!(
            error.to_string().contains("at most 8 filter nodes"),
            "{error}"
        );
    }

    #[test]
    fn filters_are_refused_in_mixer_graphs() {
        blurred(PatchKind::Effect, 1).order().unwrap();
        let error = blurred(PatchKind::Mixer, 1).order().unwrap_err();
        assert!(
            error
                .to_string()
                .contains("not available in mixer graphs yet"),
            "{error}"
        );
    }

    #[test]
    fn only_feedback_and_trails_keep_history() {
        let kept: Vec<_> = NodeKind::catalog()
            .filter(|spec| spec.kind.keeps_history())
            .map(|spec| spec.kind)
            .collect();
        assert_eq!(kept, [NodeKind::Feedback, NodeKind::Trails]);
        assert!(kept.iter().all(|kind| kind.is_filter()));
    }

    #[test]
    fn every_bundled_preset_is_a_valid_graph() {
        for preset in generator_presets() {
            preset.order().unwrap();
        }
        assert_eq!(generator_presets().len(), 15);
    }

    #[test]
    fn the_built_in_mixers_are_valid_mixer_graphs_with_controls_a_layer_can_use() {
        let library = Library::default();
        for preset in mixer_presets() {
            preset.order().unwrap();
            assert_eq!(preset.kind, PatchKind::Mixer);
            assert!(preset.id.starts_with("builtin/"));
            assert!(library.mixer(&preset.id).is_some());
            assert!(
                library.generator(&preset.id).is_none(),
                "a mixer is not a generator"
            );
            assert!(preset.nodes.iter().any(|n| n.kind == NodeKind::Transition));
            for field in &preset.exposed {
                assert!(library.control(&preset.id, &field.key()).is_some());
            }
        }
        assert_eq!(mixer_presets().len(), 3);
    }

    #[test]
    fn the_built_in_effects_are_valid_effect_graphs_the_library_finds() {
        let library = Library::default();
        let names: Vec<_> = effect_presets().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            ["Soft Glow", "Echo Trails", "RGB Split", "Kaleido Mirror"]
        );
        for preset in effect_presets() {
            preset.order().unwrap();
            assert_eq!(preset.kind, PatchKind::Effect);
            assert!(preset.id.starts_with("builtin/"));
            assert!(library.effect(&preset.id).is_some());
            assert!(library.generator(&preset.id).is_none());
            assert!(preset.nodes.iter().any(|n| n.kind == NodeKind::InputA));
        }
    }

    #[test]
    fn the_transition_node_is_only_for_mixers() {
        let node = |kind| Node {
            id: "t".into(),
            kind,
            x: 0.0,
            y: 0.0,
            values: BTreeMap::new(),
            code: None,
            media: None,
        };
        let with = |kind| Patch {
            id: "p".into(),
            name: "p".into(),
            kind,
            duration: 1.0,
            nodes: vec![node(NodeKind::Transition)],
            edges: Vec::new(),
            output: "t".into(),
            comments: Vec::new(),
            exposed: Vec::new(),
            groups: Vec::new(),
        };
        for kind in [PatchKind::Generator, PatchKind::Effect] {
            let error = with(kind).order().unwrap_err().to_string();
            assert!(error.contains("only available in mixer graphs"), "{error}");
        }
        // A mixer takes it; the output of one is a number, which is not an image.
        let error = with(PatchKind::Mixer).order().unwrap_err().to_string();
        assert!(!error.contains("only available"), "{error}");
        assert_eq!(NodeKind::Transition.category(), Category::Signals);
    }

    #[test]
    fn code_belongs_to_shader_nodes_and_must_define_shade() {
        let mut patch = generator_presets()[0].clone();
        patch.nodes[0].code = Some(shader::DEFAULT_SHADER.into());
        assert!(
            patch
                .order()
                .unwrap_err()
                .to_string()
                .contains("only a shader node")
        );
        let mut patch = generator_presets().last().unwrap().clone();
        patch.nodes[0].code = Some("fn other() {}".into());
        let error = patch.order().unwrap_err().to_string();
        assert!(error.contains("shader node output"), "{error}");
        patch.nodes[0].code = Some(shader::DEFAULT_SHADER.into());
        patch.order().unwrap();
        patch.nodes[0].code = None;
        patch.order().unwrap();
    }

    /// A generator graph of `count` media nodes joined by Over nodes, the last one the output.
    fn mediated(kind: PatchKind, count: usize) -> Patch {
        let node = |id: String, kind| Node {
            id,
            kind,
            x: 0.0,
            y: 0.0,
            values: BTreeMap::new(),
            code: None,
            media: None,
        };
        let mut nodes: Vec<Node> = (0..count)
            .map(|n| node(format!("m{n}"), NodeKind::Media))
            .collect();
        let mut edges = Vec::new();
        let mut last = "m0".to_owned();
        for n in 1..count {
            let id = format!("over{n}");
            nodes.push(node(id.clone(), NodeKind::Over));
            for (from, input) in [(last.clone(), "a"), (format!("m{n}"), "b")] {
                edges.push(Edge {
                    from,
                    to: id.clone(),
                    input: input.into(),
                });
            }
            last = id;
        }
        Patch {
            id: "media".into(),
            name: "Media".into(),
            kind,
            duration: DEFAULT_DURATION,
            nodes,
            edges,
            output: last,
            comments: Vec::new(),
            exposed: Vec::new(),
            groups: Vec::new(),
        }
    }

    #[test]
    fn a_graph_can_use_a_limited_number_of_media_nodes() {
        mediated(PatchKind::Generator, MAX_MEDIA_NODES)
            .order()
            .unwrap();
        let error = mediated(PatchKind::Generator, MAX_MEDIA_NODES + 1)
            .order()
            .unwrap_err();
        assert!(
            error.to_string().contains("at most 4 media nodes"),
            "{error}"
        );
    }

    #[test]
    fn media_nodes_are_refused_outside_generator_graphs() {
        for kind in [PatchKind::Effect, PatchKind::Mixer] {
            let error = mediated(kind, 1).order().unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("only available in generator graphs"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_media_node_holds_only_the_media_of_its_kind_and_a_missing_one_is_no_error() {
        let mut patch = mediated(PatchKind::Generator, 1);
        // Nothing chosen yet, and an asset the project does not have: both draw nothing.
        patch.order().unwrap();
        let asset = NodeMedia::Asset {
            asset: "not-in-the-project".into(),
        };
        patch.nodes[0].media = Some(asset.clone());
        patch.order().unwrap();
        for (kind, media) in [
            (NodeKind::LiveInput, asset.clone()),
            (
                NodeKind::Media,
                NodeMedia::Live {
                    device: "cam".into(),
                },
            ),
        ] {
            let mut wrong = patch.clone();
            wrong.nodes[0].kind = kind;
            wrong.nodes[0].media = Some(media);
            assert!(wrong.order().is_err());
        }
        patch.nodes[0].kind = NodeKind::Color;
        assert!(patch.order().is_err(), "only a media node has media");
        let mut text = mediated(PatchKind::Generator, 1);
        text.nodes[0].kind = NodeKind::Text;
        text.nodes[0].media = Some(NodeMedia::Text {
            text: "Hello".into(),
            font: "Inter".into(),
            size: 0.2,
            colour: "#ff00aa".into(),
            align: Default::default(),
        });
        text.order().unwrap();
        for bad in [
            NodeMedia::Text {
                text: "x".into(),
                font: "Inter".into(),
                size: 9.0,
                colour: "#fff".into(),
                align: Default::default(),
            },
            NodeMedia::Text {
                text: "x".into(),
                font: "Inter".into(),
                size: 0.2,
                colour: "red".into(),
                align: Default::default(),
            },
        ] {
            text.nodes[0].media = Some(bad);
            assert!(text.order().is_err());
        }
    }

    #[test]
    fn a_media_node_reads_and_writes_its_media_and_speed_and_offset_are_not_wired() {
        let node: Node = serde_json::from_str(
            r#"{"id":"a","kind":"liveInput","x":0,"y":0,"media":{"type":"live","device":"cam"}}"#,
        )
        .unwrap();
        assert_eq!(
            node.media,
            Some(NodeMedia::Live {
                device: "cam".into()
            })
        );
        let written = serde_json::to_value(&node).unwrap();
        assert_eq!(written["media"]["device"], "cam");
        let mut patch = mediated(PatchKind::Generator, 1);
        patch.nodes.push(Node {
            id: "n".into(),
            kind: NodeKind::Time,
            x: 0.0,
            y: 0.0,
            values: BTreeMap::new(),
            code: None,
            media: None,
        });
        patch.edges.push(Edge {
            from: "n".into(),
            to: "m0".into(),
            input: "opacity".into(),
        });
        patch.order().unwrap();
        patch.edges[0].input = "speed".into();
        assert!(
            patch
                .order()
                .unwrap_err()
                .to_string()
                .contains("cannot be wired")
        );
    }
}
