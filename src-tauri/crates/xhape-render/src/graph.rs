use std::collections::BTreeMap;
use std::fmt::Write as _;

use xhape_project::Result;
use xhape_project::graph::shader;
use xhape_project::graph::{
    Library, MAX_EXPOSED_INPUTS, Node, NodeKind, Patch, PatchKind, ValueType, invalid,
};
use xhape_project::vj_modulation::Bands;

use crate::graph_passes::{self as passes, Frame, Program, Role, State, Upload, needs_passes};
use crate::{GraphSource, Time};

/// The graph helpers and the layer blend functions they share with the picture shader.
pub(crate) const PRELUDE: &str = concat!(include_str!("graph.wgsl"), include_str!("blend.wgsl"));
const SIGNAL_VALUES: usize = 16;
pub(crate) const UNIFORM_VALUES: usize = SIGNAL_VALUES + 3 * MAX_EXPOSED_INPUTS;
pub(crate) const UNIFORM_BYTES: u64 = (UNIFORM_VALUES * size_of::<f32>()) as u64;

/// Writes the value of each exposed input: the clip's or effect's own (`values`, by key) or else
/// the graph's default, kept in the control.
pub(crate) fn fill_controls(
    settings: &mut [f32],
    patch: &Patch,
    values: &BTreeMap<String, f32>,
    stage: usize,
) {
    for (index, field) in patch.exposed.iter().enumerate().take(MAX_EXPOSED_INPUTS) {
        let default = patch
            .nodes
            .iter()
            .find(|node| node.id == field.node)
            .and_then(|node| node.values.get(&field.input))
            .copied()
            .unwrap_or_default();
        let value = values.get(&field.key()).copied().unwrap_or(default);
        settings[SIGNAL_VALUES + stage * MAX_EXPOSED_INPUTS + index] = field.fit(value);
    }
}

pub(crate) fn same_controls(a: &Patch, b: &Patch) -> bool {
    a.exposed
        .iter()
        .map(|field| (&field.node, &field.input))
        .eq(b.exposed.iter().map(|field| (&field.node, &field.input)))
}

pub(crate) fn same_program(a: &Patch, b: &Patch) -> bool {
    a.kind == b.kind
        && a.edges == b.edges
        && a.output == b.output
        && same_controls(a, b)
        && a.nodes.iter().zip(&b.nodes).all(|(a_node, b_node)| {
            let literal = |name: &str| {
                !a.exposed
                    .iter()
                    .any(|field| field.node == a_node.id && field.input == name)
            };
            a_node.id == b_node.id
                && a_node.kind == b_node.kind
                && a_node.code == b_node.code
                && a_node
                    .values
                    .iter()
                    .filter(|(name, _)| literal(name))
                    .eq(b_node.values.iter().filter(|(name, _)| literal(name)))
        })
        && a.nodes.len() == b.nodes.len()
}

pub(crate) struct PictureProgram {
    pub patch: Patch,
    pub pipeline: Option<wgpu::RenderPipeline>,
    pub uniform: wgpu::Buffer,
    pub bindings: wgpu::BindGroup,
    /// A graph with filters: its passes, and what it keeps between frames (`None` while it is not
    /// drawn).
    filters: Option<(Option<Program>, Option<State>)>,
}

impl PictureProgram {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, patch: &Patch) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("graph picture"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                },
                count: None,
            }],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("graph picture signals"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("graph picture"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 3,
                resource: uniform.as_entire_binding(),
            }],
        });
        let filters = needs_passes(patch);
        Self {
            patch: patch.clone(),
            pipeline: if filters {
                None
            } else {
                generator_pipeline(device, &layout, format, patch)
            },
            uniform,
            bindings,
            filters: filters.then(|| (Program::new(device, format, patch, Role::Generator), None)),
        }
    }

    /// Lets go of what a graph with filters keeps: it is not drawn now.
    pub fn release(&mut self) {
        if let Some((_, state)) = &mut self.filters {
            *state = None;
        }
    }

    /// Draws `clip`'s frame into `view`; `false` when the graph cannot be drawn.
    pub fn draw(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (size, clip): ((u32, u32), u64),
        (source, mut upload): (GraphSource<'_>, Upload<'_>),
        signals: (f32, Bands),
    ) -> bool {
        if let Some((program, state)) = &mut self.filters {
            let Some(program) = program else {
                return false;
            };
            if !state
                .as_ref()
                .is_some_and(|state| state.fits(program, size))
            {
                *state = Some(State::new((device, queue), program, size, clip));
            }
            return state.as_mut().is_some_and(|state| {
                state.draw(
                    program,
                    encoder,
                    (view, None),
                    Frame {
                        source,
                        size,
                        signals,
                        clip,
                    },
                    &mut upload,
                )
            });
        }
        let GraphSource {
            patch,
            values,
            time,
            ..
        } = source;
        let (bpm, bands) = signals;
        let Some(pipeline) = &self.pipeline else {
            return false;
        };
        let width = size.0 as f32;
        let height = size.1 as f32;
        let mut settings = [0.0; UNIFORM_VALUES];
        settings[..9].copy_from_slice(&[
            time.seconds as f32,
            time.beats as f32,
            bpm,
            bands.low,
            bands.mid,
            bands.high,
            bands.level,
            width / height,
            1.0 / height,
        ]);
        fill_controls(&mut settings, patch, values, 0);
        queue.write_buffer(
            &self.uniform,
            0,
            settings.map(f32::to_le_bytes).as_flattened(),
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("graph picture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Programs {
    pub blend: bool,
    /// For a mixer drawn per picture or group: the result keeps the transparency of what is mixed.
    pub keep_alpha: bool,
    generator: Option<Patch>,
    mixer: Option<Patch>,
    effect: Option<Patch>,
}

impl Programs {
    pub(crate) fn same_control_layout(&self, other: &Self) -> bool {
        (self.blend, self.keep_alpha) == (other.blend, other.keep_alpha)
            && Self::same_patches(self, other, same_controls)
    }

    pub(crate) fn same_program(&self, other: &Self) -> bool {
        (self.blend, self.keep_alpha) == (other.blend, other.keep_alpha)
            && Self::same_patches(self, other, same_program)
    }

    fn same_patches(&self, other: &Self, compare: impl Fn(&Patch, &Patch) -> bool) -> bool {
        [&self.generator, &self.mixer, &self.effect]
            .into_iter()
            .zip([&other.generator, &other.mixer, &other.effect])
            .all(|(a, b)| match (a, b) {
                (Some(a), Some(b)) => compare(a, b),
                (None, None) => true,
                _ => false,
            })
    }

    pub(crate) fn fill_controls(&self, settings: &mut [f32]) {
        if self.blend {
            if let Some(patch) = &self.mixer {
                fill_controls(settings, patch, &BTreeMap::new(), 0);
            }
        } else {
            for (stage, patch) in [&self.generator, &self.mixer, &self.effect]
                .into_iter()
                .enumerate()
            {
                if let Some(patch) = patch {
                    fill_controls(settings, patch, &BTreeMap::new(), stage);
                }
            }
        }
    }

    /// `patch` as the mixer of a picture or a group.
    pub(crate) fn for_mixer(patch: &Patch) -> Self {
        Self {
            blend: true,
            keep_alpha: true,
            mixer: Some(patch.clone()),
            ..Default::default()
        }
    }

    fn active(library: &Library) -> Self {
        let find = |kind| {
            let id = library.active.get(&kind)?;
            library.patches.iter().find(|p| p.id == *id).cloned()
        };
        Self {
            blend: false,
            keep_alpha: false,
            generator: find(PatchKind::Generator),
            mixer: find(PatchKind::Mixer),
            effect: find(PatchKind::Effect),
        }
    }

    fn is_empty(&self) -> bool {
        self.generator.is_none() && self.mixer.is_none() && self.effect.is_none()
    }

    fn source(&self) -> Result<String> {
        let mut shader = String::from(PRELUDE);
        if self.blend {
            let patch = self
                .mixer
                .as_ref()
                .ok_or_else(|| invalid("missing mixer"))?;
            let (output, _) = stage(&mut shader, patch, 0, "scene", "layer_image")?;
            let alpha = if self.keep_alpha { "color.a" } else { "1.0" };
            let _ = writeln!(
                shader,
                "@fragment fn fs(in: Out) -> @location(0) vec4f {{ let color = {output}(in.uv); return vec4f(clamp(color.rgb, vec3f(0.0), vec3f(1.0)), clamp({alpha}, 0.0, 1.0)); }}"
            );
            return Ok(shader);
        }
        let mut cost = 1;
        for (patch, index, name, a, b) in [
            (
                &self.generator,
                0,
                "generator",
                "empty_image",
                "empty_image",
            ),
            (&self.mixer, 1, "mixer", "scene", "generator"),
            (&self.effect, 2, "effect", "mixer", "empty_image"),
        ] {
            let fallback = match name {
                "generator" => "empty_image(uv)",
                "mixer" => "over_image(generator(uv), scene(uv))",
                _ => "mixer(uv)",
            };
            let expression = if let Some(patch) = patch {
                let (name, stage_cost) = stage(&mut shader, patch, index, a, b)?;
                cost *= stage_cost + 1;
                if cost > 4096 {
                    return Err(invalid("the combined graph has too many image samples"));
                }
                format!("{name}(uv)")
            } else {
                fallback.to_owned()
            };
            let _ = writeln!(
                shader,
                "fn {name}(uv: vec2f) -> vec4f {{ return {expression}; }}"
            );
        }
        shader.push_str("@fragment fn fs(in: Out) -> @location(0) vec4f { let color = effect(in.uv); return vec4f(color.rgb, 1.0); }\n");
        Ok(shader)
    }

    pub(crate) fn pipeline(
        &self,
        device: &wgpu::Device,
        bind: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Option<wgpu::RenderPipeline> {
        if self.is_empty() {
            return None;
        }
        let source = self.source().ok()?;
        pipeline(device, bind, format, source)
    }
}

pub(crate) fn generator_pipeline(
    device: &wgpu::Device,
    bind: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    patch: &Patch,
) -> Option<wgpu::RenderPipeline> {
    picture_pipeline(device, bind, format, patch, "empty_image")
}

pub(crate) fn effect_pipeline(
    device: &wgpu::Device,
    bind: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    patch: &Patch,
) -> Option<wgpu::RenderPipeline> {
    picture_pipeline(device, bind, format, patch, "scene")
}

fn picture_pipeline(
    device: &wgpu::Device,
    bind: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    patch: &Patch,
    input: &str,
) -> Option<wgpu::RenderPipeline> {
    let mut shader = String::from(PRELUDE);
    let (name, _) = stage(&mut shader, patch, 0, input, "empty_image").ok()?;
    let _ = writeln!(
        shader,
        "@fragment fn fs(in: Out) -> @location(0) vec4f {{ let c = {name}(in.uv); return vec4f(clamp(c.rgb / max(c.a, 0.00001), vec3f(0.0), vec3f(1.0)), c.a); }}"
    );
    pipeline(device, bind, format, shader)
}

pub(crate) fn pipeline(
    device: &wgpu::Device,
    bind: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    source: String,
) -> Option<wgpu::RenderPipeline> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("VJ graph"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("VJ graph"),
        bind_group_layouts: &[Some(bind)],
        immediate_size: 0,
    });
    let program = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("VJ graph"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    pollster::block_on(scope.pop()).is_none().then_some(program)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Graph {
    pub programs: Programs,
    pub values: [f32; 7],
}

impl Graph {
    pub fn new(library: &Library, time: Time, bpm: f64, bands: Bands, blend: bool) -> Option<Self> {
        let mut programs = Programs::active(library);
        if blend {
            programs.generator = None;
            programs.effect = None;
            programs.blend = true;
        }
        (!programs.is_empty()).then_some(Self {
            programs,
            values: Self::signals(time, bpm, bands),
        })
    }

    /// What the signal nodes give: seconds, beats, tempo, bass, mid, treble and level.
    pub fn signals(time: Time, bpm: f64, bands: Bands) -> [f32; 7] {
        [
            time.seconds as f32,
            time.beats as f32,
            bpm as f32,
            bands.low,
            bands.mid,
            bands.high,
            bands.level,
        ]
    }
}

fn stage(
    shader: &mut String,
    patch: &Patch,
    prefix: usize,
    a: &str,
    b: &str,
) -> Result<(String, u32)> {
    let order = patch.order()?;
    let (mut names, costs) = emit(shader, patch, prefix, (a, b), &order, BTreeMap::new(), None)?;
    Ok((
        names
            .remove(patch.output.as_str())
            .ok_or_else(|| invalid("missing graph output"))?,
        costs[patch.output.as_str()],
    ))
}

/// What the nodes of a graph become in a shader: the name of the function of each node, and how
/// many samples of the image it repeats. `ready` has the nodes whose picture an earlier pass drew,
/// already as functions that read it; `filter` is the one filter node (and the step of its passes)
/// that this pass is for, which is the only filter a shader can hold.
pub(crate) type Emitted<'a> = (BTreeMap<&'a str, String>, BTreeMap<&'a str, u32>);

pub(crate) fn emit<'a>(
    shader: &mut String,
    patch: &'a Patch,
    prefix: usize,
    (a, b): (&str, &str),
    order: &[&'a xhape_project::graph::Node],
    ready: BTreeMap<&'a str, String>,
    filter: Option<(&str, u8)>,
) -> Result<Emitted<'a>> {
    let mut costs: BTreeMap<&str, u32> = ready.keys().map(|&id| (id, 1)).collect();
    let mut names = ready;
    let edges: BTreeMap<_, _> = patch
        .edges
        .iter()
        .map(|e| ((e.to.as_str(), e.input.as_str()), e.from.as_str()))
        .collect();
    for (index, &node) in order.iter().enumerate() {
        let name = format!("graph_{prefix}_{index}");
        let spec = node.kind.spec();
        // A shader's code is unknown, so it counts as a few samples.
        let mut cost = if node.kind == NodeKind::Shader { 8 } else { 1 };
        for port in spec.inputs {
            if let Some(source) = edges.get(&(node.id.as_str(), port.name)) {
                // A filter's own picture is drawn by another pass.
                cost += costs.get(source).copied().unwrap_or(0);
            }
        }
        if cost > 128 {
            return Err(invalid("the graph output uses too many repeated samples"));
        }
        let connection = |port| edges.get(&(node.id.as_str(), port)).map(|id| &names[id]);
        let scalar = |port: &'static str| {
            if let Some(source) = connection(port) {
                return format!("{source}(uv)");
            }
            if let Some(index) = patch
                .exposed
                .iter()
                .position(|field| field.node == node.id && field.input == port)
            {
                let offset = prefix * MAX_EXPOSED_INPUTS + index;
                return format!("p.controls[{}][{}]", offset / 4, offset % 4);
            }
            let default = spec
                .inputs
                .iter()
                .find(|p| p.name == port)
                .and_then(|p| p.default)
                .unwrap_or_default();
            let value = node.values.get(port).copied().unwrap_or(default);
            format!("{value:?}")
        };
        let image = |port, uv| {
            let source = connection(port).map_or("empty_image", String::as_str);
            format!("{source}({uv})")
        };
        use NodeKind::*;
        let colour = || {
            format!(
                "clamp(vec4f({}, {}, {}, {}), vec4f(0.0), vec4f(1.0))",
                scalar("red"),
                scalar("green"),
                scalar("blue"),
                scalar("alpha"),
            )
        };
        let body = match node.kind {
            Scalar => format!("return {};", scalar("value")),
            Time => "return p.a.x;".into(),
            Beat => "return p.a.y;".into(),
            Tempo => "return p.a.z;".into(),
            Bass => "return p.a.w;".into(),
            Mid => "return p.b.x;".into(),
            Treble => "return p.b.y;".into(),
            Level => "return p.b.z;".into(),
            Transition => "return p.c.y;".into(),
            Add => format!(
                "return clamp({} + {}, -1e6, 1e6);",
                scalar("a"),
                scalar("b")
            ),
            Multiply => format!(
                "return clamp({} * {}, -1e6, 1e6);",
                scalar("a"),
                scalar("b")
            ),
            Sine => format!("return sin({});", scalar("value")),
            InputA => format!("return {a}(uv);"),
            InputB => format!("return {b}(uv);"),
            Color => format!("let c = {}; return vec4f(c.rgb * c.a, c.a);", colour()),
            Gradient => format!(
                "return mix({}, {}, gradient(uv, {}, {}));",
                image("a", "uv"),
                image("b", "uv"),
                scalar("angle"),
                scalar("offset"),
            ),
            Circle => format!(
                "let d = length((uv - vec2f(0.5)) * vec2f(p.b.w, 1.0)); return {} * coverage(d - abs({}));",
                image("image", "uv"),
                scalar("radius"),
            ),
            Rectangle => format!(
                "let d = abs(uv - vec2f(0.5)) - 0.5 * abs(vec2f({}, {})); return {} * coverage(max(d.x, d.y));",
                scalar("width"),
                scalar("height"),
                image("image", "uv"),
            ),
            Transform => format!(
                "let st = inverse_transform(uv, vec2f({}, {}), {}, {}); if !inside(st) {{ return vec4f(0.0); }} return {};",
                scalar("x"),
                scalar("y"),
                scalar("scale"),
                scalar("rotation"),
                image("image", "st"),
            ),
            Tint => format!(
                "let tint = {}; return {} * vec4f(tint.rgb * tint.a, tint.a);",
                colour(),
                image("image", "uv"),
            ),
            Instances => format!(
                "let count = clamp(round(vec2f({}, {})), vec2f(1.0), vec2f(32.0)); return {};",
                scalar("columns"),
                scalar("rows"),
                image("image", "fract(uv * count)"),
            ),
            Rings | Checkerboard | Waves | Spiral | Tunnel | Noise | Simplex | Fbm | Voronoi => {
                let (pattern, extra) = match node.kind {
                    Rings => ("rings", None),
                    Checkerboard => ("checkerboard", None),
                    Waves => ("waves", Some("amplitude")),
                    Spiral => ("spiral", None),
                    Tunnel => ("tunnel", None),
                    Noise => ("noise_mask", None),
                    Simplex => ("simplex_mask", None),
                    Fbm => ("fbm_mask", Some("octaves")),
                    _ => ("voronoi_mask", Some("edges")),
                };
                let extra = extra
                    .map(|port| format!(", {}", scalar(port)))
                    .unwrap_or_default();
                format!(
                    "let mask = {pattern}(uv, {}, {}{extra}); return mix({}, {}, mask);",
                    scalar("density"),
                    scalar("phase"),
                    image("a", "uv"),
                    image("b", "uv"),
                )
            }
            Subtract => format!(
                "return clamp({} - {}, -1e6, 1e6);",
                scalar("a"),
                scalar("b")
            ),
            Divide => format!("return safe_div({}, {});", scalar("a"), scalar("b")),
            Min => format!("return min({}, {});", scalar("a"), scalar("b")),
            Max => format!("return max({}, {});", scalar("a"), scalar("b")),
            Clamp => format!(
                "let low = {}; let high = {}; return clamp({}, min(low, high), max(low, high));",
                scalar("min"),
                scalar("max"),
                scalar("value"),
            ),
            Remap => format!(
                "return remap({}, {}, {}, {}, {});",
                scalar("value"),
                scalar("inMin"),
                scalar("inMax"),
                scalar("outMin"),
                scalar("outMax"),
            ),
            Abs => format!("return abs({});", scalar("value")),
            Fract => format!("return fract({});", scalar("value")),
            Floor => format!("return floor({});", scalar("value")),
            Step => format!(
                "let edge = {}; return select(0.0, 1.0, {} >= edge);",
                scalar("edge"),
                scalar("value"),
            ),
            Smoothstep => format!(
                "return smooth_between({}, {}, {});",
                scalar("edge0"),
                scalar("edge1"),
                scalar("value"),
            ),
            Power => format!("return power({}, {});", scalar("base"), scalar("exponent")),
            Lfo => format!(
                "return lfo({}, {}, {});",
                scalar("shape"),
                scalar("beats"),
                scalar("phase"),
            ),
            Random => format!(
                "return random_steps({}, {});",
                scalar("beats"),
                scalar("seed")
            ),
            Hsv => format!(
                "return adjust_hsv({}, {}, {}, {});",
                image("image", "uv"),
                scalar("hue"),
                scalar("saturation"),
                scalar("value"),
            ),
            Levels => format!(
                "return adjust_levels({}, {}, {}, {});",
                image("image", "uv"),
                scalar("black"),
                scalar("white"),
                scalar("gamma"),
            ),
            BrightnessContrast => format!(
                "return adjust_brightness({}, {}, {});",
                image("image", "uv"),
                scalar("brightness"),
                scalar("contrast"),
            ),
            Invert => format!(
                "return invert_colour({}, {});",
                image("image", "uv"),
                scalar("amount")
            ),
            Threshold => format!(
                "return threshold_image({}, {}, {});",
                image("image", "uv"),
                scalar("level"),
                scalar("softness"),
            ),
            LumaKey => format!(
                "return luma_key({}, {}, {}, {});",
                image("image", "uv"),
                scalar("level"),
                scalar("softness"),
                scalar("invert"),
            ),
            ChromaKey => format!(
                "return chroma_key({}, clamp(vec3f({}, {}, {}), vec3f(0.0), vec3f(1.0)), {}, {});",
                image("image", "uv"),
                scalar("red"),
                scalar("green"),
                scalar("blue"),
                scalar("tolerance"),
                scalar("softness"),
            ),
            GradientMap => format!(
                "return gradient_map({}, {}, {});",
                image("image", "uv"),
                image("a", "uv"),
                image("b", "uv"),
            ),
            Blend => format!(
                "return blend_images({}, {}, {}, {});",
                image("top", "uv"),
                image("base", "uv"),
                scalar("mode"),
                scalar("amount"),
            ),
            Polar => format!(
                "return {};",
                image("image", &format!("polar_uv(uv, {})", scalar("rotation")))
            ),
            Mirror => format!(
                "return {};",
                image("image", &format!("mirror_uv(uv, {})", scalar("axis")))
            ),
            Kaleidoscope => format!(
                "return {};",
                image(
                    "image",
                    &format!(
                        "kaleidoscope_uv(uv, {}, {})",
                        scalar("segments"),
                        scalar("rotation")
                    )
                )
            ),
            Tile => format!(
                "return {};",
                image(
                    "image",
                    &format!(
                        "tile_uv(uv, {}, {}, vec2f({}, {}), {})",
                        scalar("columns"),
                        scalar("rows"),
                        scalar("offsetX"),
                        scalar("offsetY"),
                        scalar("mirror"),
                    )
                )
            ),
            Displace => format!(
                "let map = {}; return {};",
                image("map", "uv"),
                image(
                    "image",
                    &format!(
                        "uv + displace_uv(map, {}, {})",
                        scalar("amount"),
                        scalar("angle")
                    )
                ),
            ),
            Polygon => format!(
                "return {} * coverage(polygon_distance(uv, {}, {}, {}));",
                image("image", "uv"),
                scalar("sides"),
                scalar("radius"),
                scalar("rotation"),
            ),
            Star => format!(
                "return {} * coverage(star_distance(uv, {}, {}, {}, {}));",
                image("image", "uv"),
                scalar("points"),
                scalar("outer"),
                scalar("inner"),
                scalar("rotation"),
            ),
            Ring => format!(
                "return {} * coverage(ring_distance(uv, {}, {}));",
                image("image", "uv"),
                scalar("radius"),
                scalar("width"),
            ),
            RoundedRect => format!(
                "return {} * coverage(rounded_rect_distance(uv, {}, {}, {}));",
                image("image", "uv"),
                scalar("width"),
                scalar("height"),
                scalar("radius"),
            ),
            Line => format!(
                "return {} * coverage(line_distance(uv, {}, {}, {}));",
                image("image", "uv"),
                scalar("angle"),
                scalar("thickness"),
                scalar("length"),
            ),
            Over => format!(
                "return over_image({}, {});",
                image("a", "uv"),
                image("b", "uv")
            ),
            Mix => format!(
                "return mix({}, {}, clamp({}, 0.0, 1.0));",
                image("a", "uv"),
                image("b", "uv"),
                scalar("amount"),
            ),
            Shader => {
                let prefix = format!("{name}_");
                let source = connection("source").map_or("empty_image", String::as_str);
                let code = shader::rename(node.shader_code(), &prefix, source);
                let _ = writeln!(shader, "{code}");
                let numbers = ["a", "b", "c", "d", "e", "f", "g", "h"]
                    .map(scalar)
                    .join(", ");
                format!(
                    "{name}_{} = 0u; return {name}_shade(uv, graph_size(), p.a.x, {numbers});",
                    shader::GUARD
                )
            }
            // Their picture is a texture the pass holds (see `graph_passes`).
            Media | LiveInput | Text => format!(
                "return {name}_pixel(uv) * clamp({}, 0.0, 1.0);",
                scalar("opacity")
            ),
            Blur | Bloom | Edges | Sharpen | Feedback | Trails => match filter {
                Some((id, step)) if id == node.id => {
                    crate::graph_passes::filter_body(node.kind, step, &scalar)
                }
                _ => return Err(invalid("filters are not available in mixer graphs yet")),
            },
        };
        let ty = match spec.output {
            ValueType::Image => "vec4f",
            ValueType::Scalar => "f32",
        };
        let _ = writeln!(shader, "fn {name}(uv: vec2f) -> {ty} {{ {body} }}");
        names.insert(node.id.as_str(), name);
        costs.insert(node.id.as_str(), cost);
    }
    Ok((names, costs))
}

fn validate(programs: &Programs) -> Result<()> {
    check_wgsl(&programs.source()?)
}

pub(crate) fn check_wgsl(source: &str) -> Result<()> {
    let module =
        naga::front::wgsl::parse_str(source).map_err(|err| invalid(err.emit_to_string(source)))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|err| invalid(err.to_string()))?;
    Ok(())
}

/// Compiles the code of each Shader node on its own, so a mistake is reported with the node and
/// the line of its code rather than a place in the whole graph's shader.
fn check_shaders(patch: &Patch) -> Result<()> {
    const PREFIX: &str = "graph_check_";
    for node in patch.nodes.iter().filter(|n| n.kind == NodeKind::Shader) {
        let mut module =
            format!("{PRELUDE}fn {PREFIX}source(uv: vec2f) -> vec4f {{ return vec4f(0.0); }}\n");
        let first = module.matches('\n').count();
        module.push_str(&shader::rename(
            node.shader_code(),
            PREFIX,
            &format!("{PREFIX}source"),
        ));
        let last = module.matches('\n').count() + 1;
        let _ = writeln!(
            module,
            "\nfn {PREFIX}probe() -> vec4f {{ return {PREFIX}shade(vec2f(0.0), vec2f(1.0), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0); }}"
        );
        if let Err((message, at)) = compile_wgsl(&module) {
            let line = at
                .filter(|line| (first..=last).contains(&(*line as usize)))
                .map_or(String::new(), |line| {
                    format!(" (line {})", line as usize - first)
                });
            return Err(invalid(format!(
                "shader node {}{line}: {}",
                node.id,
                message.replace(PREFIX, "")
            )));
        }
    }
    Ok(())
}

/// Parses and validates `source`; on failure, the message and the line it points at.
fn compile_wgsl(source: &str) -> std::result::Result<(), (String, Option<u32>)> {
    let module = naga::front::wgsl::parse_str(source).map_err(|err| {
        (
            err.message().to_owned(),
            err.location(source).map(|at| at.line_number),
        )
    })?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|err| {
        (
            err.as_inner().to_string(),
            err.location(source).map(|at| at.line_number),
        )
    })?;
    Ok(())
}

pub fn validate_graph(patch: &Patch) -> Result<()> {
    patch.order()?;
    check_shaders(patch)?;
    let role = match patch.kind {
        PatchKind::Generator => Some(Role::Generator),
        PatchKind::Effect => Some(Role::Effect),
        PatchKind::Mixer => None,
    };
    if let Some(role) = role.filter(|_| needs_passes(patch)) {
        return passes::validate(patch, role);
    }
    let mut programs = Programs::default();
    *match patch.kind {
        PatchKind::Generator => &mut programs.generator,
        PatchKind::Effect => &mut programs.effect,
        PatchKind::Mixer => &mut programs.mixer,
    } = Some(patch.clone());
    validate(&programs)
}

/// How many copies of a graph [`time_generator`] draws in one submission.
const TIMED_DRAWS: u32 = 8;
/// How many times each submission is timed; the quickest counts.
const TIMED_RUNS: u32 = 2;

/// What `draws` draws of a graph cost beyond those of a trivial one, each: the fixed cost of a
/// submission and of reading the picture back, which both pay, is taken away.
fn net_per_draw(
    graph: std::time::Duration,
    baseline: std::time::Duration,
    draws: u32,
) -> std::time::Duration {
    graph.saturating_sub(baseline) / draws.max(1)
}

/// How long the GPU takes to draw the generator graph `patch` once at `size` pixels, beyond what
/// a plain colour costs: the shaders are compiled first, then [`TIMED_DRAWS`] copies of the graph
/// are drawn in one submission, with no read back between them, and the same of a solid colour is
/// taken away, so the fixed cost of a submission is not counted. `None` when there is no GPU or
/// the graph cannot be drawn. It uses a screen of its own, so it can run beside the outputs; it
/// is for judging a graph at a small size, never a full one.
pub fn time_generator(patch: &Patch, size: (u32, u32)) -> Option<std::time::Duration> {
    use crate::{Blend, Effects, Item, Picture, Post, Screen};
    if patch.kind != PatchKind::Generator {
        return None;
    }
    let mut screen = Screen::offscreen().ok()?;
    let mut plain = patch.clone();
    plain.nodes = vec![Node {
        id: "plain".into(),
        kind: NodeKind::Color,
        x: 0.0,
        y: 0.0,
        values: BTreeMap::new(),
        code: None,
        media: None,
    }];
    plain.edges.clear();
    plain.exposed.clear();
    plain.comments.clear();
    plain.output = "plain".into();
    let values = BTreeMap::new();
    let mut tag = 0;
    let mut run = |graph: &Patch| {
        tag += 1;
        let picture = |id| Picture {
            id,
            width: size.0,
            height: size.1,
            pixels: crate::Pixels::Rgba(&[]),
            graph: Some(GraphSource {
                patch: graph,
                values: &values,
                time: Time::default(),
                media: &[],
            }),
            graph_effects: None,
            projection: None,
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: Blend::Alpha,
            mixer: None,
            effects: Effects::default(),
            nearest: false,
        };
        let items: Vec<Item<'_>> = (0..u64::from(TIMED_DRAWS))
            .map(|id| Item::Picture(picture(id)))
            .collect();
        let start = std::time::Instant::now();
        let _ = screen.capture(&items, size, &Post::default(), tag);
        // Waits for the GPU to be done.
        let done = screen.capture_finish().into_iter().any(|f| f.tag == tag);
        done.then(|| start.elapsed())
    };
    // The first run of each compiles its shaders.
    run(patch)?;
    run(&plain)?;
    let mut quickest = |graph: &Patch| {
        (0..TIMED_RUNS)
            .map(|_| run(graph))
            .collect::<Option<Vec<_>>>()
            .and_then(|times| times.into_iter().min())
    };
    let (graph, baseline) = (quickest(patch)?, quickest(&plain)?);
    Some(net_per_draw(graph, baseline, TIMED_DRAWS))
}

pub fn validate_graph_library(library: &Library) -> Result<()> {
    library.validate()?;
    let mut programs = Programs::active(library);
    if programs.mixer.is_some() {
        programs.blend = true;
        validate(&programs)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pixels;
    use xhape_project::graph::{Control, Edge, Node};

    fn patch(kind: PatchKind, nodes: &[NodeKind], edges: &[(usize, usize, &str)]) -> Patch {
        Patch {
            id: format!("{kind:?}"),
            name: format!("{kind:?}"),
            kind,
            duration: xhape_project::vj::DEFAULT_DURATION,
            nodes: nodes
                .iter()
                .enumerate()
                .map(|(i, kind)| Node {
                    id: i.to_string(),
                    kind: *kind,
                    x: 0.0,
                    y: 0.0,
                    values: Default::default(),
                    code: None,
                    media: None,
                })
                .collect(),
            edges: edges
                .iter()
                .map(|&(from, to, input)| Edge {
                    from: from.to_string(),
                    to: to.to_string(),
                    input: input.into(),
                })
                .collect(),
            output: (nodes.len() - 1).to_string(),
            comments: Vec::new(),
            groups: Vec::new(),
            exposed: Vec::new(),
        }
    }

    #[test]
    fn a_typed_composite_graph_compiles_all_nodes_to_wgsl() {
        use NodeKind::*;
        let generator = patch(
            PatchKind::Generator,
            &[
                Time, Beat, Tempo, Bass, Mid, Treble, Level, Scalar, Add, Multiply, Sine, Color,
                Circle, Rectangle, Transform, Instances, Tint, Over, Mix,
            ],
            &[
                (0, 8, "a"),
                (1, 8, "b"),
                (8, 9, "a"),
                (7, 9, "b"),
                (9, 10, "value"),
                (10, 11, "red"),
                (3, 11, "green"),
                (4, 11, "blue"),
                (5, 11, "alpha"),
                (11, 12, "image"),
                (6, 12, "radius"),
                (11, 13, "image"),
                (12, 14, "image"),
                (2, 14, "rotation"),
                (13, 15, "image"),
                (15, 16, "image"),
                (14, 17, "a"),
                (16, 17, "b"),
                (17, 18, "a"),
                (11, 18, "b"),
            ],
        );
        let mixer = patch(
            PatchKind::Mixer,
            &[InputA, InputB, Mix],
            &[(0, 2, "a"), (1, 2, "b")],
        );
        let effect = patch(PatchKind::Effect, &[InputA, Tint], &[(0, 1, "image")]);
        validate(&Programs {
            blend: false,
            keep_alpha: false,
            generator: Some(generator),
            mixer: Some(mixer),
            effect: Some(effect),
        })
        .unwrap();
    }

    #[test]
    fn every_catalog_node_compiles_to_wgsl() {
        use NodeKind::*;
        for spec in NodeKind::catalog() {
            let kind = match spec.patch_kinds {
                [] => PatchKind::Generator,
                [first, ..] => *first,
            };
            let images: Vec<_> = spec
                .inputs
                .iter()
                .filter(|input| input.ty == ValueType::Image)
                .map(|input| input.name)
                .collect();
            // A node that makes a number feeds a solid colour; one that makes an image is fed by
            // a solid colour on each image input.
            let wired = if spec.output == ValueType::Scalar {
                patch(kind, &[spec.kind, Color], &[(0, 1, "red")])
            } else {
                let mut nodes = vec![Color; images.len()];
                nodes.push(spec.kind);
                let edges: Vec<_> = images
                    .iter()
                    .enumerate()
                    .map(|(at, name)| (at, images.len(), *name))
                    .collect();
                patch(kind, &nodes, &edges)
            };
            validate_graph(&wired).unwrap_or_else(|err| panic!("{:?}: {err}", spec.kind));
        }
    }

    #[test]
    fn a_choice_wired_from_a_number_compiles() {
        use NodeKind::*;
        let lfo = patch(
            PatchKind::Generator,
            &[Beat, Lfo, Color],
            &[(0, 1, "shape"), (0, 1, "beats"), (1, 2, "alpha")],
        );
        validate_graph(&lfo).unwrap();
    }

    #[test]
    fn validation_rejects_invalid_types_and_cycles() {
        use NodeKind::*;
        let typed = patch(PatchKind::Generator, &[Scalar, Circle], &[(0, 1, "image")]);
        assert!(validate_graph(&typed).is_err());
        let cyclic = patch(
            PatchKind::Generator,
            &[Circle, Transform],
            &[(0, 1, "image"), (1, 0, "image")],
        );
        assert!(validate_graph(&cyclic).is_err());
    }

    #[test]
    fn bundled_generator_graphs_compile() {
        for preset in xhape_project::graph::generator_presets() {
            validate_graph(preset).unwrap();
        }
    }

    #[test]
    fn exposed_values_change_uniform_data_without_changing_the_shader() {
        let mut before = patch(PatchKind::Generator, &[NodeKind::Color], &[]);
        let node = before.nodes[0].id.clone();
        before.nodes[0].values.insert("red".into(), 0.1);
        before.exposed.push(xhape_project::graph::ExposedInput {
            node: node.clone(),
            input: "red".into(),
            name: "Red".into(),
            control: Control::Number { min: 0.0, max: 1.0 },
        });
        let mut after = before.clone();
        after.set_exposed_value(&node, "red", 0.75).unwrap();

        let mut uniforms = [0.0; UNIFORM_VALUES];
        let slot = SIGNAL_VALUES + 2 * MAX_EXPOSED_INPUTS;
        fill_controls(&mut uniforms, &after, &BTreeMap::new(), 2);
        assert_eq!(uniforms[slot], 0.75);
        // A clip's own value wins over the graph's, and stays in the control.
        let key = after.exposed[0].key();
        fill_controls(&mut uniforms, &after, &[(key.clone(), 0.5)].into(), 2);
        assert_eq!(uniforms[slot], 0.5);
        fill_controls(&mut uniforms, &after, &[(key, 9.0)].into(), 2);
        assert_eq!(uniforms[slot], 1.0);
        assert!(same_program(&before, &after));
        validate_graph(&after).unwrap();
        after.nodes[0].values.insert("blue".into(), 0.2);
        assert!(!same_program(&before, &after));
    }

    #[test]
    fn gpu_draws_an_intermediate_node_when_it_is_made_the_output_without_changing_the_graph() {
        use crate::{Blend, Effects, GraphSource, Item, Picture, Post, Screen};

        let Ok(mut screen) = Screen::offscreen() else {
            return;
        };
        let mut graph = patch(
            PatchKind::Generator,
            &[NodeKind::Color, NodeKind::Invert],
            &[(0, 1, "image")],
        );
        graph.nodes[0].values = [
            ("red".into(), 1.0),
            ("green".into(), 0.0),
            ("blue".into(), 0.0),
        ]
        .into();
        // What a thumbnail does: a copy of the draft with another output.
        let mut shown = graph.clone();
        shown.output = "0".into();
        validate_graph(&shown).unwrap();
        assert_eq!(graph.output, "1");
        let mut tag = 0;
        let mut centre = |patch: &Patch| {
            tag += 1;
            let source = Picture {
                id: 0,
                width: 16,
                height: 9,
                pixels: Pixels::Rgba(&[]),
                graph: Some(GraphSource {
                    patch,
                    values: &BTreeMap::new(),
                    time: Time::default(),
                    media: &[],
                }),
                graph_effects: None,
                projection: None,
                place: [0.0, 0.0, 1.0, 1.0],
                opacity: 1.0,
                blend: Blend::Alpha,
                mixer: None,
                effects: Effects::default(),
                nearest: false,
            };
            let _ = screen.capture(&[Item::Picture(source)], (16, 9), &Post::default(), tag);
            let frame = screen.capture_finish().pop().unwrap();
            let at = ((4 * frame.width + 8) * 4) as usize;
            frame.rgba[at..at + 3].to_vec()
        };
        let [red, green, blue] = centre(&shown)[..] else {
            panic!("a pixel")
        };
        assert!(
            red > 200 && green < 50 && blue < 50,
            "the colour node: {red} {green} {blue}"
        );
        let [red, green, blue] = centre(&graph)[..] else {
            panic!("a pixel")
        };
        assert!(
            red < 50 && green > 200 && blue > 200,
            "its inversion: {red} {green} {blue}"
        );
    }

    #[test]
    fn gpu_draws_generator_clips_with_alpha_and_playback_time() {
        use crate::{Blend, Effects, GraphSource, Item, Picture, Post, Screen};

        let Ok(mut screen) = Screen::offscreen() else {
            return;
        };
        let draw = |screen: &mut Screen, patch, seconds| {
            let graph = GraphSource {
                patch,
                values: &BTreeMap::new(),
                time: Time {
                    seconds,
                    beats: 0.0,
                },
                media: &[],
            };
            let source = Picture {
                id: 0,
                width: 64,
                height: 36,
                pixels: Pixels::Rgba(&[]),
                graph: Some(graph),
                graph_effects: None,
                projection: None,
                place: [0.0, 0.0, 1.0, 1.0],
                opacity: 1.0,
                blend: Blend::Alpha,
                mixer: None,
                effects: Effects::default(),
                nearest: false,
            };
            let underlay = Picture {
                id: 1,
                width: 1,
                height: 1,
                pixels: Pixels::Rgba(&[0, 28, 45, 255]),
                graph: None,
                graph_effects: None,
                ..source
            };
            let _ = screen.capture(
                &[Item::Picture(underlay), Item::Picture(source)],
                (64, 36),
                &Post::default(),
                1,
            );
            screen.capture_finish().pop().unwrap().rgba
        };
        let presets = xhape_project::graph::generator_presets();
        let [lines, ..] = presets else {
            panic!("expected the bundled Line Weave graph");
        };
        let woven = draw(&mut screen, lines, 0.0);
        let background = [0, 28, 45, 255];
        let (pixels, _) = woven.as_chunks::<4>();
        assert!(pixels.contains(&background));
        assert!(pixels.iter().any(|pixel| *pixel != background));
        let mut starting_frames = Vec::new();
        for preset in presets {
            let first = draw(&mut screen, preset, 0.0);
            let (pixels, _) = first.as_chunks::<4>();
            assert!(
                pixels.iter().any(|pixel| *pixel != pixels[0]),
                "{} should draw a pattern",
                preset.name
            );
            assert!(
                !starting_frames.contains(&first),
                "{} should draw a distinct frame",
                preset.name
            );
            let during = draw(&mut screen, preset, f64::from(preset.duration) * 0.23);
            assert_ne!(first, during, "{} should animate", preset.name);
            let end = draw(&mut screen, preset, f64::from(preset.duration));
            // What a graph keeps from frame to frame has a start that is not the end.
            let remembers = preset.nodes.iter().any(|node| node.kind.keeps_history());
            assert!(
                remembers || first.iter().zip(&end).all(|(a, b)| a.abs_diff(*b) <= 1),
                "{} should close its loop",
                preset.name
            );
            starting_frames.push(first);
        }
    }

    #[test]
    fn gpu_effect_graphs_run_in_stack_order_on_pictures_groups_and_composition() {
        use crate::{Blend, Effects, GraphEffects, Group, Item, Picture, Post, Screen};
        use xhape_project::vj_effects::{Effect, EffectKind};

        let Ok(mut screen) = Screen::offscreen() else {
            return;
        };
        let mut tint = patch(
            PatchKind::Effect,
            &[NodeKind::InputA, NodeKind::Tint],
            &[(0, 1, "image")],
        );
        tint.nodes[1].values.insert("red".into(), 0.0);
        let effect = |id: &str, kind| Effect {
            id: id.into(),
            bypass: false,
            solo: false,
            modulation: Default::default(),
            kind,
        };
        let graph = effect(
            "graph",
            EffectKind::Graph {
                patch: tint.id.clone(),
                values: BTreeMap::new(),
            },
        );
        let invert = effect("invert", EffectKind::Invert { amount: 1.0 });
        let library = Library {
            patches: vec![tint],
            ..Library::default()
        };
        let time = Time::default();
        let picture = Picture {
            id: 1,
            width: 1,
            height: 1,
            pixels: Pixels::Rgba(&[255, 0, 0, 255]),
            graph: None,
            graph_effects: None,
            projection: None,
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: Blend::Alpha,
            mixer: None,
            effects: Effects::default(),
            nearest: false,
        };
        for scope in ["picture", "group", "composition"] {
            for (stack, expected) in [
                ([graph.clone(), invert.clone()], [255, 255, 255, 255]),
                ([invert.clone(), graph.clone()], [0, 255, 255, 255]),
            ] {
                let chain = GraphEffects::new(&stack, Some(&library), time);
                let (item, post) = match scope {
                    "picture" => (
                        Item::Picture(Picture {
                            graph_effects: chain,
                            ..picture
                        }),
                        Post::default(),
                    ),
                    "group" => (
                        Item::Group(Group {
                            pictures: vec![picture],
                            graph_effects: chain,
                            opacity: 1.0,
                            blend: Blend::Alpha,
                            mixer: None,
                            transition: None,
                            effects: Effects::default(),
                        }),
                        Post::default(),
                    ),
                    _ => (
                        Item::Picture(picture),
                        Post::new(&stack, time, 0.0).with_effect_graphs(&stack, &library, time),
                    ),
                };
                let _ = screen.capture(&[item], (4, 4), &post, 1);
                let frame = screen.capture_finish().pop().expect("GPU readback");
                assert_eq!(&frame.rgba[..4], &expected, "{scope} stack");
            }
        }

        // The layer inverts the mixed output of the clip stack. A 50% second invert
        // mixes it with its complement, so every channel is half linear light.
        let stack = [invert.clone(), effect("layer-invert", invert.kind.clone())];
        let mixed = Picture {
            graph_effects: GraphEffects::with_mix(&stack, None, time, Some((1, [0.25, 0.5]))),
            ..picture
        };
        let _ = screen.capture(&[Item::Picture(mixed)], (4, 4), &Post::default(), 1);
        let frame = screen.capture_finish().pop().expect("GPU readback");
        let cpu = crate::composite(&[mixed], 4, 4);
        assert!(cpu[..3].iter().all(|v| v.abs_diff(188) <= 1), "{cpu:?}");
        for (&gpu, &cpu) in frame.rgba[..4].iter().zip(&cpu[..4]) {
            assert!(gpu.abs_diff(cpu) <= 2, "GPU {gpu}, CPU {cpu}");
        }

        let post = Post::new(&[invert], time, 0.0).with_wet(0.5);
        let _ = screen.capture(&[Item::Picture(picture)], (4, 4), &post, 1);
        let frame = screen.capture_finish().pop().expect("GPU readback");
        assert!(
            frame.rgba[..3].iter().all(|v| v.abs_diff(188) <= 2),
            "{:?}",
            &frame.rgba[..4]
        );
    }

    #[test]
    fn every_built_in_effect_is_a_graph_the_renderer_accepts_and_draws() {
        use crate::{Blend, Effects, GraphEffects, Item, Picture, Post, Screen};
        use xhape_project::vj_effects::{Effect, EffectKind};

        for preset in xhape_project::graph::effect_presets() {
            validate_graph(preset).unwrap_or_else(|err| panic!("{}: {err}", preset.id));
        }
        let Ok(mut screen) = Screen::offscreen() else {
            return;
        };
        // A white bar on black: a split of the channels shows as coloured edges.
        let pixels: Vec<u8> = (0..16 * 4)
            .flat_map(|i| {
                if (6..10).contains(&(i % 16)) {
                    [255; 4]
                } else {
                    [0, 0, 0, 255]
                }
            })
            .collect();
        let library = Library::default();
        let mut tag = 0;
        for preset in xhape_project::graph::effect_presets() {
            let stack = [Effect {
                id: "fx".into(),
                bypass: false,
                solo: false,
                modulation: Default::default(),
                kind: EffectKind::Graph {
                    patch: preset.id.clone(),
                    values: BTreeMap::new(),
                },
            }];
            tag += 1;
            let item = Item::Picture(Picture {
                id: 1,
                width: 16,
                height: 4,
                pixels: Pixels::Rgba(&pixels),
                graph: None,
                graph_effects: GraphEffects::new(&stack, Some(&library), Time::default()),
                projection: None,
                place: [0.0, 0.0, 1.0, 1.0],
                opacity: 1.0,
                blend: Blend::Alpha,
                mixer: None,
                effects: Effects::default(),
                nearest: true,
            });
            let _ = screen.capture(&[item], (16, 4), &Post::default(), tag);
            let frame = screen.capture_finish().pop().expect("GPU readback");
            let row = &frame.rgba[..16 * 4];
            assert!(
                row.chunks(4).any(|p| p[..3].iter().any(|&c| c > 40)),
                "{} drew nothing: {row:?}",
                preset.id
            );
            if preset.id == "builtin/rgb-split" {
                assert!(
                    row.chunks(4).any(|p| p[0].abs_diff(p[2]) > 100),
                    "the channels are not apart: {row:?}"
                );
            }
        }
    }

    #[test]
    fn gpu_mixes_the_current_layer_with_the_accumulated_composition() {
        use crate::{Blend, Effects, Item, Picture};
        use NodeKind::*;
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let mut mixer = patch(
            PatchKind::Mixer,
            &[InputA, InputB, Mix],
            &[(0, 2, "a"), (1, 2, "b")],
        );
        let node = mixer.nodes[2].id.clone();
        mixer.nodes[2].values.insert("amount".into(), 0.5);
        mixer.exposed.push(xhape_project::graph::ExposedInput {
            node: node.clone(),
            input: "amount".into(),
            name: "Blend".into(),
            control: Control::Number { min: 0.0, max: 1.0 },
        });
        let mut lib = Library {
            active: [(PatchKind::Mixer, mixer.id.clone())].into_iter().collect(),
            patches: vec![mixer],
            ..Library::default()
        };
        let post = crate::Post::default().with_graph_mixer(
            &lib,
            crate::Time::default(),
            120.0,
            Bands::default(),
        );
        let colours = [[255, 0, 0, 255], [0, 0, 255, 255]];
        let layers = [0, 1].map(|i| {
            Item::Picture(Picture {
                id: i as u64 + 1,
                width: 1,
                height: 1,
                pixels: Pixels::Rgba(&colours[i]),
                place: [0.0, 0.0, 1.0, 1.0],
                opacity: 1.0,
                blend: Blend::Alpha,
                mixer: None,
                effects: Effects::default(),
                graph: None,
                graph_effects: None,
                projection: None,
                nearest: false,
            })
        });
        let _ = screen.capture(&layers, (32, 32), &post, 1);
        let frames = screen.capture_finish();
        let pixel = &frames.first().unwrap().rgba[..4];
        assert!(
            pixel[0].abs_diff(137) <= 2 && pixel[2].abs_diff(188) <= 2,
            "{pixel:?}"
        );
        lib.patches[0]
            .set_exposed_value(&node, "amount", 1.0)
            .unwrap();
        let post = crate::Post::default().with_graph_mixer(
            &lib,
            crate::Time::default(),
            120.0,
            Bands::default(),
        );
        let _ = screen.capture(&layers, (32, 32), &post, 2);
        let frames = screen.capture_finish();
        assert_eq!(&frames.first().unwrap().rgba[..4], &[0, 0, 255, 255]);
    }

    /// A mixer that shows InputA and InputB mixed by `amount`, wired from the Transition node when
    /// `transition`, else exposed as a control.
    fn mixing(transition: bool) -> (Patch, String) {
        use NodeKind::*;
        let mut mixer = if transition {
            patch(
                PatchKind::Mixer,
                &[InputA, InputB, Transition, Mix],
                &[(0, 3, "a"), (1, 3, "b"), (2, 3, "amount")],
            )
        } else {
            patch(
                PatchKind::Mixer,
                &[InputA, InputB, Mix],
                &[(0, 2, "a"), (1, 2, "b")],
            )
        };
        let last = mixer.nodes.len() - 1;
        mixer.id = if transition { "fade" } else { "amount" }.into();
        let node = mixer.nodes[last].id.clone();
        if !transition {
            mixer.nodes[last].values.insert("amount".into(), 0.5);
            mixer.exposed.push(xhape_project::graph::ExposedInput {
                node: node.clone(),
                input: "amount".into(),
                name: "Amount".into(),
                control: Control::Number { min: 0.0, max: 1.0 },
            });
        }
        (mixer, format!("{node}.amount"))
    }

    fn solid<'a>(
        id: u64,
        colour: &'a [u8; 4],
        mixer: Option<crate::MixerSource<'a>>,
    ) -> crate::Picture<'a> {
        crate::Picture {
            id,
            width: 1,
            height: 1,
            pixels: Pixels::Rgba(colour),
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: crate::Blend::Alpha,
            mixer,
            effects: crate::Effects::default(),
            graph: None,
            graph_effects: None,
            projection: None,
            nearest: false,
        }
    }

    /// The first pixel of what `screen` draws of `items` through `post`.
    fn first_pixel(
        screen: &mut crate::Screen,
        items: &[crate::Item<'_>],
        post: &crate::Post,
        tag: u64,
    ) -> [u8; 4] {
        let _ = screen.capture(items, (32, 32), post, tag);
        let frames = screen.capture_finish();
        frames.first().unwrap().rgba[..4].try_into().unwrap()
    }

    #[test]
    fn gpu_mixes_each_item_with_its_own_mixer_or_its_blend() {
        use crate::Item;
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let (mixer, key) = mixing(false);
        let values = |amount: f32| BTreeMap::from([(key.clone(), amount)]);
        let (red, blue, green) = ([255, 0, 0, 255], [0, 0, 255, 255], [0, 255, 0, 255]);
        let post = crate::Post::default().with_mixer_clock(
            crate::Time::default(),
            120.0,
            Bands::default(),
        );
        let (half, none, all) = (values(0.5), values(0.0), values(1.0));
        let mixer = &mixer;
        fn mix<'a>(patch: &'a Patch, values: &'a BTreeMap<String, f32>) -> crate::MixerSource<'a> {
            crate::MixerSource {
                patch,
                values,
                progress: 1.0,
            }
        }
        let draw = |screen: &mut crate::Screen, tag, top: crate::MixerSource<'_>| {
            let items = [
                Item::Picture(solid(1, &red, None)),
                Item::Picture(solid(2, &blue, Some(mix(mixer, &half)))),
                Item::Picture(solid(3, &green, Some(top))),
            ];
            first_pixel(screen, &items, &post, tag)
        };
        // The blue is half over the red (the red has no mixer: it covers); the green is mixed in
        // by the same graph with its own values: none of it, then all of it.
        let kept = draw(&mut screen, 1, mix(mixer, &none));
        assert!(
            kept[0].abs_diff(187) <= 2 && kept[1] == 0 && kept[2].abs_diff(187) <= 2,
            "{kept:?}"
        );
        assert_eq!(draw(&mut screen, 2, mix(mixer, &all)), [0, 255, 0, 255]);
        // One with a mixer over one with a blend: the blend of the other is the plain cover.
        let items = [
            Item::Picture(solid(1, &red, None)),
            Item::Picture(solid(2, &blue, None)),
        ];
        assert_eq!(first_pixel(&mut screen, &items, &post, 3), blue);
    }

    #[test]
    fn gpu_mixes_the_two_pictures_of_a_transition_by_how_far_it_is() {
        use crate::{Group, Item};
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let (fade, _) = mixing(true);
        let wipe = xhape_project::graph::mixer_presets()[0].clone();
        let values = BTreeMap::new();
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let post = crate::Post::default().with_mixer_clock(
            crate::Time::default(),
            120.0,
            Bands::default(),
        );
        let draw = |screen: &mut crate::Screen, tag, patch: &Patch, progress, leaving: bool| {
            let transition = Some(crate::MixerSource {
                patch,
                values: &values,
                progress,
            });
            let mut pictures = vec![solid(2, &blue, None)];
            if leaving {
                pictures.insert(0, solid(1, &red, None));
            }
            let group = Group {
                pictures,
                graph_effects: None,
                opacity: 1.0,
                blend: crate::Blend::Alpha,
                mixer: None,
                transition,
                effects: crate::Effects::default(),
            };
            first_pixel(screen, &[Item::Group(group)], &post, tag)
        };
        let (start, middle, end) = (
            draw(&mut screen, 1, &fade, 0.0, true),
            draw(&mut screen, 2, &fade, 0.5, true),
            draw(&mut screen, 3, &fade, 1.0, true),
        );
        assert_eq!(start, [255, 0, 0, 255]);
        assert!(
            middle[0].abs_diff(187) <= 2 && middle[1] == 0 && middle[2].abs_diff(187) <= 2,
            "{middle:?}"
        );
        assert_eq!(end, [0, 0, 255, 255]);
        // Coming in from nothing, the first pictures is the arriving one: nothing, then it.
        let from_nothing = draw(&mut screen, 4, &fade, 0.0, false);
        assert_eq!(from_nothing[..3], [0, 0, 0]);
        assert_eq!(draw(&mut screen, 5, &fade, 1.0, false), [0, 0, 255, 255]);
        // A built-in graph runs on the device as well: the wipe has shown none, then all.
        assert_eq!(draw(&mut screen, 6, &wipe, 0.0, true), [255, 0, 0, 255]);
        assert_eq!(draw(&mut screen, 7, &wipe, 1.0, true), [0, 0, 255, 255]);
    }

    #[test]
    fn every_built_in_mixer_is_a_graph_the_renderer_accepts() {
        for preset in xhape_project::graph::mixer_presets() {
            validate_graph(preset).unwrap_or_else(|err| panic!("{}: {err}", preset.id));
        }
    }

    #[test]
    fn gpu_mixes_a_layer_inside_a_group_with_its_own_mixer() {
        use crate::{Group, Item};
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let (mixer, key) = mixing(false);
        let values = BTreeMap::from([(key, 0.5)]);
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let own = crate::MixerSource {
            patch: &mixer,
            values: &values,
            progress: 1.0,
        };
        let group = Group {
            pictures: vec![solid(1, &red, None), solid(2, &blue, Some(own))],
            graph_effects: None,
            opacity: 1.0,
            blend: crate::Blend::Alpha,
            mixer: None,
            transition: None,
            effects: crate::Effects::default(),
        };
        let post = crate::Post::default().with_mixer_clock(
            crate::Time::default(),
            120.0,
            Bands::default(),
        );
        let pixel = first_pixel(&mut screen, &[Item::Group(group)], &post, 1);
        assert!(
            pixel[0].abs_diff(187) <= 2 && pixel[1] == 0 && pixel[2].abs_diff(187) <= 2,
            "{pixel:?}"
        );
    }

    /// What a generator graph draws, 8 by 8 pixels of RGBA.
    fn graph_frame(screen: &mut crate::Screen, patch: &Patch) -> Vec<u8> {
        use crate::{Blend, Effects, GraphSource, Item, Picture, Post};
        let picture = Picture {
            id: 0,
            width: 8,
            height: 8,
            pixels: Pixels::Rgba(&[]),
            graph: Some(GraphSource {
                patch,
                values: &BTreeMap::new(),
                time: Time::default(),
                media: &[],
            }),
            graph_effects: None,
            projection: None,
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: Blend::Alpha,
            mixer: None,
            effects: Effects::default(),
            nearest: false,
        };
        let _ = screen.capture(&[Item::Picture(picture)], (8, 8), &Post::default(), 1);
        screen.capture_finish().pop().unwrap().rgba
    }

    /// The first pixel of what a generator graph draws.
    fn graph_pixel(screen: &mut crate::Screen, patch: &Patch) -> [u8; 4] {
        graph_frame(screen, patch)[..4].try_into().unwrap()
    }

    fn at(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
        frame[(y * 8 + x) * 4..][..4].try_into().unwrap()
    }

    fn near(a: [u8; 4], b: [u8; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
    }

    fn colour_node(patch: &mut Patch, at: usize, [red, green, blue]: [f32; 3]) {
        patch.nodes[at].values = [
            ("red".into(), red),
            ("green".into(), green),
            ("blue".into(), blue),
        ]
        .into_iter()
        .collect();
    }

    #[test]
    fn gpu_blend_node_matches_the_layer_blend_of_the_same_mode() {
        use crate::{Blend, Effects, Item, Picture, Post};
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        // A graph colour is light; a picture's bytes are encoded.
        let linear = |byte: u8| {
            let v = f32::from(byte) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let top = [204, 102, 51];
        let base = [77, 128, 179];
        for mode in [3, 4, 9, 10, 12, 16, 19, 20] {
            let mut graph = patch(
                PatchKind::Generator,
                &[NodeKind::Color, NodeKind::Color, NodeKind::Blend],
                &[(0, 2, "top"), (1, 2, "base")],
            );
            colour_node(&mut graph, 0, top.map(linear));
            colour_node(&mut graph, 1, base.map(linear));
            graph.nodes[2].values.insert("mode".into(), mode as f32);
            let made = graph_pixel(&mut screen, &graph);

            let layer = |id, pixels: &'static [u8; 4], blend| {
                Item::Picture(Picture {
                    id,
                    width: 1,
                    height: 1,
                    pixels: Pixels::Rgba(pixels),
                    graph: None,
                    graph_effects: None,
                    projection: None,
                    place: [0.0, 0.0, 1.0, 1.0],
                    opacity: 1.0,
                    blend,
                    mixer: None,
                    effects: Effects::default(),
                    nearest: false,
                })
            };
            let layers = [
                layer(1, &[77, 128, 179, 255], Blend::Alpha),
                layer(2, &[204, 102, 51, 255], Blend::ALL[mode]),
            ];
            let _ = screen.capture(&layers, (8, 8), &Post::default(), 2);
            let expected = &screen.capture_finish().pop().unwrap().rgba[..4];
            assert!(
                made.iter().zip(expected).all(|(a, b)| a.abs_diff(*b) <= 3),
                "{:?}: graph {made:?}, layer {expected:?}",
                Blend::ALL[mode]
            );
            assert_ne!(made[..3], top);
            assert_ne!(made[..3], base);
        }
    }

    /// A red to blue gradient along `angle`, through `node` (Mirror or Displace) with `values`.
    fn gradient_through(node: NodeKind, angle: f32, values: &[(&str, f32)]) -> Patch {
        use NodeKind::*;
        let mut graph = patch(
            PatchKind::Generator,
            &[Color, Color, Gradient, node],
            &[(0, 2, "a"), (1, 2, "b"), (2, 3, "image")],
        );
        colour_node(&mut graph, 0, [1.0, 0.0, 0.0]);
        colour_node(&mut graph, 1, [0.0, 0.0, 1.0]);
        graph.nodes[2].values.insert("angle".into(), angle);
        for &(name, value) in values {
            graph.nodes[3].values.insert(name.into(), value);
        }
        graph
    }

    #[test]
    fn gpu_mirror_reflects_the_chosen_half_onto_the_other() {
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        // axis, gradient angle, and two pixels that face each other across the fold
        for (axis, angle, a, b) in [
            (0.0, 0.0, (1, 3), (6, 3)),
            (1.0, 90.0, (3, 1), (3, 6)),
            (2.0, 45.0, (1, 1), (6, 6)),
        ] {
            let unmirrored = graph_frame(&mut screen, &{
                let mut g = gradient_through(NodeKind::Mirror, angle, &[]);
                g.output = "2".into();
                g
            });
            let mirrored = graph_frame(
                &mut screen,
                &gradient_through(NodeKind::Mirror, angle, &[("axis", axis)]),
            );
            assert!(
                near(at(&mirrored, a.0, a.1), at(&mirrored, b.0, b.1)),
                "axis {axis}: {:?} vs {:?}",
                at(&mirrored, a.0, a.1),
                at(&mirrored, b.0, b.1)
            );
            assert!(
                !near(at(&unmirrored, a.0, a.1), at(&unmirrored, b.0, b.1)),
                "axis {axis}: the plain gradient should differ across the fold"
            );
        }
    }

    #[test]
    fn gpu_displace_shifts_by_the_map_brightness_and_leaves_mid_grey() {
        use NodeKind::*;
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let mut plain = gradient_through(Displace, 0.0, &[]);
        plain.output = "2".into();
        let plain = graph_frame(&mut screen, &plain);
        let displaced = |map: Option<f32>| {
            let mut graph = gradient_through(Displace, 0.0, &[("amount", 0.25)]);
            if let Some(level) = map {
                graph.nodes.push(Node {
                    id: "map".into(),
                    kind: Color,
                    x: 0.0,
                    y: 0.0,
                    values: [("red", level), ("green", level), ("blue", level)]
                        .map(|(name, value)| (name.into(), value))
                        .into_iter()
                        .collect(),
                    code: None,
                    media: None,
                });
                graph.edges.push(Edge {
                    from: "map".into(),
                    to: "3".into(),
                    input: "map".into(),
                });
            }
            graph
        };
        // White moves the picture by `amount` of its width: the pixel at 1 shows what lies at 3.
        let white = graph_frame(&mut screen, &displaced(Some(1.0)));
        assert!(
            near(at(&white, 1, 4), at(&plain, 3, 4)),
            "{:?}",
            at(&white, 1, 4)
        );
        assert!(!near(at(&white, 1, 4), at(&plain, 1, 4)));
        // Mid grey (encoded 0.5 is 0.214 as light) leaves it as it is. (An image input must be
        // wired on the active branch, so a missing map is not a case.)
        let frame = graph_frame(&mut screen, &displaced(Some(0.2140)));
        assert!(near(at(&frame, 1, 4), at(&plain, 1, 4)));
        assert!(near(at(&frame, 6, 4), at(&plain, 6, 4)));
    }

    #[test]
    fn gpu_invert_and_hue_shift_change_the_colour_of_a_picture() {
        use NodeKind::*;
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let mut invert = patch(PatchKind::Generator, &[Color, Invert], &[(0, 1, "image")]);
        colour_node(&mut invert, 0, [0.2, 0.4, 0.8]);
        let pixel = graph_pixel(&mut screen, &invert);
        assert!(
            pixel[0].abs_diff(231) <= 2
                && pixel[1].abs_diff(203) <= 2
                && pixel[2].abs_diff(124) <= 2,
            "{pixel:?}"
        );
        let mut hsv = patch(PatchKind::Generator, &[Color, Hsv], &[(0, 1, "image")]);
        colour_node(&mut hsv, 0, [1.0, 0.0, 0.0]);
        hsv.nodes[1].values.insert("hue".into(), 120.0);
        let pixel = graph_pixel(&mut screen, &hsv);
        assert!(
            pixel[0] <= 2 && pixel[1] >= 253 && pixel[2] <= 2,
            "red turned 120 degrees is green, not {pixel:?}"
        );
    }

    /// A solid white rectangle in the middle half of the picture, through `filter` if any.
    fn white_bar(filter: Option<NodeKind>) -> Patch {
        use NodeKind::*;
        let mut nodes = vec![Color, Rectangle];
        let mut edges = vec![(0, 1, "image")];
        if let Some(kind) = filter {
            nodes.push(kind);
            edges.push((1, 2, "image"));
        }
        let mut graph = patch(PatchKind::Generator, &nodes, &edges);
        colour_node(&mut graph, 0, [1.0, 1.0, 1.0]);
        graph.nodes[1].values = [("width".into(), 0.5), ("height".into(), 2.0)].into();
        graph
    }

    /// What picture `id` of a generator graph draws at `seconds`, 64 pixels square.
    fn filter_frame(
        screen: &mut crate::Screen,
        patch: &Patch,
        values: &BTreeMap<String, f32>,
        (id, seconds): (u64, f64),
    ) -> Vec<u8> {
        use crate::{Blend, Effects, GraphSource, Item, Picture, Post};
        let picture = Picture {
            id,
            width: 64,
            height: 64,
            pixels: Pixels::Rgba(&[]),
            graph: Some(GraphSource {
                patch,
                values,
                time: Time {
                    seconds,
                    beats: 0.0,
                },
                media: &[],
            }),
            graph_effects: None,
            projection: None,
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: Blend::Alpha,
            mixer: None,
            effects: Effects::default(),
            nearest: false,
        };
        let _ = screen.capture(&[Item::Picture(picture)], (64, 64), &Post::default(), 1);
        screen.capture_finish().pop().unwrap().rgba
    }

    fn pixel(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
        frame[(y * 64 + x) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn a_graph_without_filters_is_one_pass_with_no_textures() {
        let plain = white_bar(None);
        assert!(!needs_passes(&plain));
        let plan = passes::compile(&plain, Role::Generator).unwrap();
        assert_eq!(plan.steps.len(), 1);
        assert!(plan.textures.is_empty() && plan.histories == 0);
    }

    #[test]
    fn each_filter_adds_its_passes_and_textures_are_shared() {
        use passes::Step;
        let draws = |plan: &passes::Plan| {
            plan.steps
                .iter()
                .filter(|step| matches!(step, Step::Draw { .. }))
                .count()
        };
        // The branch before the blur, the blur, and the last pass.
        let blurred = passes::compile(&white_bar(Some(NodeKind::Blur)), Role::Generator).unwrap();
        assert_eq!(draws(&blurred), 3);
        assert_eq!(
            blurred
                .steps
                .iter()
                .filter(|step| matches!(step, Step::Mips(_)))
                .count(),
            1
        );
        // A bloom is a bright pass and a final pass; a feedback keeps its picture.
        for (kind, passes) in [
            (NodeKind::Bloom, 4),
            (NodeKind::Feedback, 3),
            (NodeKind::Edges, 3),
        ] {
            let plan = passes::compile(&white_bar(Some(kind)), Role::Generator).unwrap();
            assert_eq!(draws(&plan), passes, "{kind:?}");
            assert_eq!(plan.histories, usize::from(kind.keeps_history()));
        }
        // N filters in a row: the branch once, two passes for a bloom, one for the others, and
        // the last; a filter reads the one before it, so there is no pass to draw it again.
        let mut chain = white_bar(Some(NodeKind::Blur));
        for at in 3..8 {
            chain.nodes.push(Node {
                id: at.to_string(),
                kind: NodeKind::Sharpen,
                x: 0.0,
                y: 0.0,
                values: Default::default(),
                code: None,
                media: None,
            });
            chain.edges.push(Edge {
                from: (at - 1).to_string(),
                to: at.to_string(),
                input: "image".into(),
            });
            chain.output = at.to_string();
        }
        let plan = passes::compile(&chain, Role::Generator).unwrap();
        assert_eq!(draws(&plan), 3 + 5);
        assert!(plan.textures.len() <= 3, "{} textures", plan.textures.len());
    }

    #[test]
    fn the_shaders_of_graphs_with_filters_validate_and_mixers_refuse_filters() {
        use NodeKind::*;
        for kind in [Blur, Bloom, Edges, Sharpen, Feedback, Trails] {
            validate_graph(&white_bar(Some(kind))).unwrap_or_else(|err| panic!("{kind:?}: {err}"));
            let mut effect = patch(PatchKind::Effect, &[InputA, kind], &[(0, 1, "image")]);
            effect.id = "effect".into();
            validate_graph(&effect).unwrap_or_else(|err| panic!("{kind:?}: {err}"));
            let mixer = patch(PatchKind::Mixer, &[InputA, kind], &[(0, 1, "image")]);
            let error = validate_graph(&mixer).unwrap_err().to_string();
            assert!(
                error.contains("not available in mixer graphs yet"),
                "{error}"
            );
        }
        let mut too_many = white_bar(Some(Blur));
        for at in 3..12 {
            too_many.nodes.push(Node {
                id: at.to_string(),
                kind: Blur,
                x: 0.0,
                y: 0.0,
                values: Default::default(),
                code: None,
                media: None,
            });
            too_many.edges.push(Edge {
                from: (at - 1).to_string(),
                to: at.to_string(),
                input: "image".into(),
            });
            too_many.output = at.to_string();
        }
        assert!(validate_graph(&too_many).is_err());
    }

    #[test]
    fn gpu_blur_spreads_a_hard_edge_across_its_neighbours() {
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let none = BTreeMap::new();
        let sharp = filter_frame(&mut screen, &white_bar(None), &none, (1, 0.0));
        // The bar's left edge is at pixel 16: a pixel just outside is black, one inside white.
        assert_eq!(pixel(&sharp, 13, 32)[..3], [0, 0, 0]);
        assert_eq!(pixel(&sharp, 19, 32)[..3], [255, 255, 255]);
        let mut blur = white_bar(Some(NodeKind::Blur));
        blur.nodes[2].values.insert("radius".into(), 10.0);
        let soft = filter_frame(&mut screen, &blur, &none, (1, 0.0));
        assert!(pixel(&soft, 13, 32)[0] > 4, "{:?}", pixel(&soft, 13, 32));
        assert!(pixel(&soft, 19, 32)[0] < 250, "{:?}", pixel(&soft, 19, 32));
        assert!(pixel(&soft, 32, 32)[0] > 250, "the middle stays white");
        assert!(pixel(&soft, 2, 32)[0] < 2, "far from the bar stays black");
        assert!(
            pixel(&soft, 16, 32)[0] < pixel(&soft, 18, 32)[0],
            "a smooth ramp"
        );
    }

    #[test]
    fn gpu_filters_that_change_nothing_leave_the_picture_as_it_was() {
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let none = BTreeMap::new();
        let plain = white_bar(None);
        let mut sharpened = white_bar(Some(NodeKind::Sharpen));
        sharpened.nodes[2].values.insert("amount".into(), 0.0);
        let before = filter_frame(&mut screen, &plain, &none, (1, 0.0));
        let after = filter_frame(&mut screen, &sharpened, &none, (2, 0.0));
        assert!(
            before.iter().zip(&after).all(|(a, b)| a.abs_diff(*b) <= 2),
            "the passes between textures keep the picture"
        );
        let mut edges = white_bar(Some(NodeKind::Edges));
        edges.nodes[2].values.insert("strength".into(), 4.0);
        let lines = filter_frame(&mut screen, &edges, &none, (3, 0.0));
        assert!(pixel(&lines, 16, 32)[0] > 100 || pixel(&lines, 15, 32)[0] > 100);
        assert_eq!(
            pixel(&lines, 32, 32)[..3],
            [0, 0, 0],
            "no edge inside the bar"
        );
    }

    #[test]
    fn gpu_feedback_and_trails_keep_the_last_frame_until_the_clip_starts_again() {
        use NodeKind::*;
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        for (kind, keep) in [(Feedback, "amount"), (Trails, "decay")] {
            let mut graph = patch(PatchKind::Generator, &[Color, kind], &[(0, 1, "image")]);
            colour_node(&mut graph, 0, [1.0, 0.0, 0.0]);
            graph.nodes[0].values.insert("alpha".into(), 1.0);
            graph.exposed.push(xhape_project::graph::ExposedInput {
                node: "0".into(),
                input: "alpha".into(),
                name: "Alpha".into(),
                control: Control::Number { min: 0.0, max: 1.0 },
            });
            graph.nodes[1].values.insert(keep.into(), 0.9);
            if kind == Feedback {
                graph.nodes[1].values.insert("zoom".into(), 1.0);
            }
            let shown = |alpha: f32| BTreeMap::from([("0.alpha".to_owned(), alpha)]);
            let step = 1.0 / 60.0;
            let first = filter_frame(&mut screen, &graph, &shown(1.0), (7, 0.0));
            assert_eq!(pixel(&first, 32, 32)[..3], [255, 0, 0], "{kind:?}");
            // The input is gone: what is left is the old frame, faded by `keep` in one step.
            let trace = filter_frame(&mut screen, &graph, &shown(0.0), (7, step));
            let red = pixel(&trace, 32, 32)[0];
            assert!((200..250).contains(&red), "{kind:?}: {red}");
            // Time running backwards is the clip starting again: the history is cleared.
            let again = filter_frame(&mut screen, &graph, &shown(0.0), (7, 0.0));
            assert_eq!(pixel(&again, 32, 32)[..3], [0, 0, 0], "{kind:?}");
            // Another clip in the same place starts from nothing too.
            let _ = filter_frame(&mut screen, &graph, &shown(1.0), (7, 0.0));
            let other = filter_frame(&mut screen, &graph, &shown(0.0), (8, step));
            assert_eq!(pixel(&other, 32, 32)[..3], [0, 0, 0], "{kind:?}");
        }
    }

    #[test]
    fn gpu_an_effect_graph_with_a_filter_processes_the_picture_before_it() {
        use crate::{Blend, Effects, GraphEffects, Item, Picture, Post};
        use xhape_project::vj_effects::{Effect, EffectKind};
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let mut blur = patch(
            PatchKind::Effect,
            &[NodeKind::InputA, NodeKind::Blur],
            &[(0, 1, "image")],
        );
        blur.nodes[1].values.insert("radius".into(), 10.0);
        let effect = Effect {
            id: "blur".into(),
            bypass: false,
            solo: false,
            modulation: Default::default(),
            kind: EffectKind::Graph {
                patch: blur.id.clone(),
                values: BTreeMap::new(),
            },
        };
        let library = Library {
            patches: vec![blur],
            ..Library::default()
        };
        // White on the left half, black on the right.
        let pixels: Vec<u8> = (0..64 * 64)
            .flat_map(|at| {
                if at % 64 < 32 {
                    [255; 4]
                } else {
                    [0, 0, 0, 255]
                }
            })
            .collect();
        let stack = [effect];
        let chain = GraphEffects::new(&stack, Some(&library), Time::default());
        let picture = Picture {
            id: 1,
            width: 64,
            height: 64,
            pixels: Pixels::Rgba(&pixels),
            graph: None,
            graph_effects: chain,
            projection: None,
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: Blend::Alpha,
            mixer: None,
            effects: Effects::default(),
            nearest: true,
        };
        let _ = screen.capture(&[Item::Picture(picture)], (64, 64), &Post::default(), 1);
        let frame = screen.capture_finish().pop().unwrap().rgba;
        assert!(
            pixel(&frame, 30, 32)[0] < 250,
            "{:?}",
            pixel(&frame, 30, 32)
        );
        assert!(pixel(&frame, 33, 32)[0] > 4, "{:?}", pixel(&frame, 33, 32));
        assert!(pixel(&frame, 8, 32)[0] > 250 && pixel(&frame, 56, 32)[0] < 2);
    }

    #[test]
    fn gpu_draws_patch_without_video_or_playing_clips() {
        use NodeKind::*;
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let mut circle = patch(PatchKind::Generator, &[Color, Circle], &[(0, 1, "image")]);
        circle.nodes[0].values = [
            ("red".into(), 1.0),
            ("green".into(), 0.0),
            ("blue".into(), 0.0),
        ]
        .into_iter()
        .collect();
        let lib = Library {
            active: [(PatchKind::Generator, circle.id.clone())]
                .into_iter()
                .collect(),
            patches: vec![circle],
            ..Library::default()
        };
        let post = crate::Post::default().with_graph(
            &lib,
            crate::Time::default(),
            120.0,
            Bands::default(),
        );
        let _ = screen.capture(&[], (64, 64), &post, 1);
        let frames = screen.capture_finish();
        let frame = frames.first().unwrap();
        assert_eq!(&frame.rgba[(32 * 64 + 32) * 4..][..4], &[255, 0, 0, 255]);
        assert_eq!(&frame.rgba[..4], &[0, 0, 0, 255]);
    }

    const HELPERS: &str = "const k = 0.5;\nvar<private> n: f32;\nfn helper(x: f32) -> f32 { n = x; return x * k + n; }\n\
        fn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f { return source(uv) + vec4f(helper(a)); }";

    fn shader_patch(kind: PatchKind, nodes: &[NodeKind], edges: &[(usize, usize, &str)]) -> Patch {
        let mut graph = patch(kind, nodes, edges);
        for node in graph
            .nodes
            .iter_mut()
            .filter(|n| n.kind == NodeKind::Shader)
        {
            node.code = Some(HELPERS.into());
        }
        graph
    }

    #[test]
    fn a_shader_node_runs_its_default_code_and_shaders_do_not_share_names() {
        use NodeKind::*;
        validate_graph(&patch(PatchKind::Generator, &[Shader], &[])).unwrap();
        // The same helpers in two nodes, in a graph with a filter's passes, and in one effect.
        let chain = shader_patch(
            PatchKind::Generator,
            &[Shader, Shader, Blur, Shader],
            &[(0, 1, "source"), (1, 2, "image"), (2, 3, "source")],
        );
        validate_graph(&chain).unwrap();
        validate_graph(&shader_patch(
            PatchKind::Effect,
            &[InputA, Shader, Shader],
            &[(0, 1, "source"), (1, 2, "source")],
        ))
        .unwrap();
        // And the generator and the effect of one show, which share a module.
        let programs = Programs {
            generator: Some(shader_patch(
                PatchKind::Generator,
                &[Shader, Shader],
                &[(0, 1, "source")],
            )),
            effect: Some(shader_patch(
                PatchKind::Effect,
                &[InputA, Shader],
                &[(0, 1, "source")],
            )),
            ..Default::default()
        };
        validate(&programs).unwrap();
    }

    #[test]
    fn a_shader_node_reports_its_mistakes_with_the_node_and_line() {
        let with = |code: &str| {
            let mut graph = patch(PatchKind::Generator, &[NodeKind::Shader], &[]);
            graph.nodes[0].code = Some(code.into());
            validate_graph(&graph).unwrap_err().to_string()
        };
        assert!(with("fn other() {}").contains("shader node 0"));
        assert!(with("@fragment fn shade() {}").contains("attributes"));
        let wrong = with(
            "// first\nfn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {\n    return missing(uv);\n}",
        );
        assert!(wrong.contains("shader node 0 (line 3)"), "{wrong}");
        let signature = with("fn shade() -> vec4f { return vec4f(0.0); }");
        assert!(signature.contains("shader node 0"), "{signature}");
        let mut graph = patch(PatchKind::Generator, &[NodeKind::Color], &[]);
        graph.nodes[0].code = Some(HELPERS.into());
        assert!(validate_graph(&graph).is_err());
    }

    #[test]
    fn gpu_shader_node_draws_its_code_with_its_numbers_and_the_size() {
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let mut graph = patch(PatchKind::Generator, &[NodeKind::Shader], &[]);
        graph.nodes[0].values.insert("a".into(), 1.0);
        graph.nodes[0].code = Some(
            "fn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {\n\
             return vec4f(a, step(7.5, size.x) * step(size.y, 8.5), 0.0, 1.0);\n}"
                .into(),
        );
        let frame = graph_frame(&mut screen, &graph);
        assert!(
            near(at(&frame, 3, 3), [255, 255, 0, 255]),
            "{:?}",
            at(&frame, 3, 3)
        );
    }

    /// What a generator graph draws, 8 pixels square, with the pictures of its media nodes.
    fn media_frame(
        screen: &mut crate::Screen,
        patch: &Patch,
        media: &[crate::GraphMedia<'_>],
    ) -> Vec<u8> {
        use crate::{Blend, Effects, GraphSource, Item, Picture, Post};
        let picture = Picture {
            id: 0,
            width: 8,
            height: 8,
            pixels: Pixels::Rgba(&[]),
            graph: Some(GraphSource {
                patch,
                values: &BTreeMap::new(),
                time: Time::default(),
                media,
            }),
            graph_effects: None,
            projection: None,
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: Blend::Alpha,
            mixer: None,
            effects: Effects::default(),
            nearest: false,
        };
        let _ = screen.capture(&[Item::Picture(picture)], (8, 8), &Post::default(), 1);
        screen.capture_finish().pop().unwrap().rgba
    }

    #[test]
    fn a_graph_with_media_nodes_compiles_and_a_mixer_refuses_them() {
        use NodeKind::*;
        let mut graph = patch(
            PatchKind::Generator,
            &[Media, LiveInput, Text, Over],
            &[(0, 3, "a"), (1, 3, "b")],
        );
        validate_graph(&graph).unwrap();
        assert!(needs_passes(&graph));
        // A media node with a text block of its own, and an opacity wired from a signal.
        graph.nodes[2].media = Some(xhape_project::graph::NodeMedia::Text {
            text: "Hi".into(),
            font: "Inter".into(),
            size: 0.2,
            colour: "#ff0000".into(),
            align: Default::default(),
        });
        validate_graph(&graph).unwrap();
        let mut mixer = patch(PatchKind::Mixer, &[Media], &[]);
        assert!(validate_graph(&mixer).is_err());
        mixer.kind = PatchKind::Effect;
        assert!(validate_graph(&mixer).is_err());
    }

    #[test]
    fn gpu_a_media_node_shows_its_picture_fitted_and_nothing_without_one() {
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let mut graph = patch(PatchKind::Generator, &[NodeKind::Media], &[]);
        graph.nodes[0].media = Some(xhape_project::graph::NodeMedia::Asset {
            asset: "clip".into(),
        });
        let red: Vec<u8> = [255, 0, 0, 255].repeat(4 * 2);
        let picture = |id| crate::GraphMedia {
            node: "0",
            id,
            width: 4,
            height: 2,
            pixels: Pixels::Rgba(&red),
        };
        // A wide picture in a square output keeps its shape: bars of nothing above and below.
        let frame = media_frame(&mut screen, &graph, &[picture(1)]);
        assert!(
            near(at(&frame, 3, 3), [255, 0, 0, 255]),
            "{:?}",
            at(&frame, 3, 3)
        );
        assert!(
            !near(at(&frame, 3, 0), [255, 0, 0, 255]),
            "{:?}",
            at(&frame, 3, 0)
        );
        // Half its opacity.
        graph.nodes[0].values.insert("opacity".into(), 0.5);
        let half = at(&media_frame(&mut screen, &graph, &[picture(2)]), 3, 3);
        assert!((120..=136).contains(&half[0]), "{half:?}");
        // No picture, or one for another node: nothing.
        let none = media_frame(&mut screen, &graph, &[]);
        assert!(
            !near(at(&none, 3, 3), [255, 0, 0, 255]),
            "{:?}",
            at(&none, 3, 3)
        );
    }

    const SHADE: &str = "fn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {\n";

    fn shader_frame(screen: &mut crate::Screen, body: &str) -> [u8; 4] {
        let mut graph = patch(PatchKind::Generator, &[NodeKind::Shader], &[]);
        graph.nodes[0].code = Some(format!("{SHADE}{body}\n}}"));
        validate_graph(&graph).unwrap();
        at(&graph_frame(screen, &graph), 3, 3)
    }

    #[test]
    fn gpu_loops_that_never_end_are_cut_short_and_the_others_run_as_written() {
        let Ok(mut screen) = crate::Screen::offscreen() else {
            return;
        };
        let red = [255, 0, 0, 255];
        let green = [0, 255, 0, 255];
        for endless in [
            "loop {}",
            "while true {}",
            "for (var i = 0u; true; i += 0u) {}",
        ] {
            let body = format!("{endless}\nreturn vec4f(1.0, 0.0, 0.0, 1.0);");
            assert!(near(shader_frame(&mut screen, &body), red), "{endless}");
        }
        // Nested loops share one count: about the guard's worth of passes, not 100000 squared.
        let nested = "var n = 0.0;\n\
            for (var i = 0; i < 100000; i++) { for (var j = 0; j < 100000; j++) { n += 1.0; } }\n\
            return vec4f(step(1000.0, n) * step(n, 1024.0), 0.0, 0.0, 1.0);";
        assert!(near(shader_frame(&mut screen, nested), red));
        // A loop under the guard, `continue` and a `continuing` block behave as written.
        let ordinary = "var n = 0.0; var k = 0;\n\
            for (var i = 0; i < 10; i++) { if i % 2 == 0 { continue; } n += 1.0; }\n\
            loop { if k >= 3 { break; } n += 10.0; continuing { k += 1; } }\n\
            return vec4f(0.0, step(34.5, n) * step(n, 35.5), 0.0, 1.0);";
        assert!(near(shader_frame(&mut screen, ordinary), green));
    }

    #[test]
    fn recursion_is_refused_so_loops_are_the_only_way_to_run_long() {
        let mut graph = patch(PatchKind::Generator, &[NodeKind::Shader], &[]);
        graph.nodes[0].code = Some(format!(
            "fn ping(x: f32) -> f32 {{ return pong(x); }}\nfn pong(x: f32) -> f32 {{ return ping(x); }}\n{SHADE}return vec4f(ping(a));\n}}"
        ));
        assert!(validate_graph(&graph).is_err());
    }

    #[test]
    fn the_fixed_cost_of_a_submission_is_taken_away_before_dividing() {
        use std::time::Duration;
        let ms = Duration::from_millis;
        // 8 draws and a baseline of 10 ms (submission, readback, compositing): 50 ms is 5 ms a draw.
        assert_eq!(net_per_draw(ms(50), ms(10), 8), ms(5));
        assert_eq!(
            net_per_draw(ms(10), ms(14), 8),
            Duration::ZERO,
            "never below nothing"
        );
    }

    /// Prints the time, to compare a graph with a known one; run with `--nocapture`.
    #[test]
    fn gpu_a_loop_that_never_ends_is_timed_and_returns() {
        // Only that timing an endless loop finishes: how much slower it is depends on the GPU
        // (a fast or folding driver can time both near zero), so the ratio is not asserted here.
        let plasma = xhape_project::graph::generator_presets().last().unwrap();
        if time_generator(plasma, (384, 216)).is_none() {
            return;
        }
        let mut endless = patch(PatchKind::Generator, &[NodeKind::Shader], &[]);
        endless.nodes[0].code = Some(format!(
            "{SHADE}var x = uv.x;\nloop {{ x = fract(sin(x * 12.9898 + time) * 43758.5453); }}\nreturn vec4f(x);\n}}"
        ));
        assert!(time_generator(&endless, (384, 216)).is_some());
    }
}
