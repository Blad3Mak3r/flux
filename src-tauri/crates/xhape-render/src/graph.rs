use std::collections::BTreeMap;
use std::fmt::Write as _;

use xhape_project::Result;
use xhape_project::graph::{
    Library, MAX_EXPOSED_INPUTS, NodeKind, Patch, PatchKind, ValueType, invalid,
};
use xhape_project::vj_modulation::Bands;

use crate::{GraphSource, Time};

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
        Self {
            patch: patch.clone(),
            pipeline: generator_pipeline(device, &layout, format, patch),
            uniform,
            bindings,
        }
    }

    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
        GraphSource {
            patch,
            values,
            time,
        }: GraphSource<'_>,
        (bpm, bands): (f32, Bands),
    ) -> bool {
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
    generator: Option<Patch>,
    mixer: Option<Patch>,
    effect: Option<Patch>,
}

impl Programs {
    pub(crate) fn same_control_layout(&self, other: &Self) -> bool {
        self.blend == other.blend && Self::same_patches(self, other, same_controls)
    }

    pub(crate) fn same_program(&self, other: &Self) -> bool {
        self.blend == other.blend && Self::same_patches(self, other, same_program)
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

    fn active(library: &Library) -> Self {
        let find = |kind| {
            let id = library.active.get(&kind)?;
            library.patches.iter().find(|p| p.id == *id).cloned()
        };
        Self {
            blend: false,
            generator: find(PatchKind::Generator),
            mixer: find(PatchKind::Mixer),
            effect: find(PatchKind::Effect),
        }
    }

    fn is_empty(&self) -> bool {
        self.generator.is_none() && self.mixer.is_none() && self.effect.is_none()
    }

    fn source(&self) -> Result<String> {
        let mut shader = String::from(include_str!("graph.wgsl"));
        if self.blend {
            let patch = self
                .mixer
                .as_ref()
                .ok_or_else(|| invalid("missing mixer"))?;
            let (output, _) = stage(&mut shader, patch, 0, "scene", "layer_image")?;
            let _ = writeln!(
                shader,
                "@fragment fn fs(in: Out) -> @location(0) vec4f {{ let color = {output}(in.uv); return vec4f(clamp(color.rgb, vec3f(0.0), vec3f(1.0)), 1.0); }}"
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
    let mut shader = String::from(include_str!("graph.wgsl"));
    let (name, _) = stage(&mut shader, patch, 0, input, "empty_image").ok()?;
    let _ = writeln!(
        shader,
        "@fragment fn fs(in: Out) -> @location(0) vec4f {{ let c = {name}(in.uv); return vec4f(clamp(c.rgb / max(c.a, 0.00001), vec3f(0.0), vec3f(1.0)), c.a); }}"
    );
    pipeline(device, bind, format, shader)
}

fn pipeline(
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
            values: [
                time.seconds as f32,
                time.beats as f32,
                bpm as f32,
                bands.low,
                bands.mid,
                bands.high,
                bands.level,
            ],
        })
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
    let mut names = BTreeMap::new();
    let mut costs = BTreeMap::new();
    let edges: BTreeMap<_, _> = patch
        .edges
        .iter()
        .map(|e| ((e.to.as_str(), e.input.as_str()), e.from.as_str()))
        .collect();
    for (index, node) in order.into_iter().enumerate() {
        let name = format!("graph_{prefix}_{index}");
        let spec = node.kind.spec();
        let mut cost = 1;
        for port in spec.inputs {
            if let Some(source) = edges.get(&(node.id.as_str(), port.name)) {
                cost += costs[source];
            }
        }
        if cost > 128 {
            return Err(invalid("the graph output uses too many repeated samples"));
        }
        let connection = |port| edges.get(&(node.id.as_str(), port)).map(|id| &names[id]);
        let scalar = |port| {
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
            Rings | Checkerboard | Waves | Spiral | Tunnel => {
                let pattern = match node.kind {
                    Rings => "rings",
                    Checkerboard => "checkerboard",
                    Waves => "waves",
                    Spiral => "spiral",
                    _ => "tunnel",
                };
                let amplitude = if node.kind == Waves {
                    format!(", {}", scalar("amplitude"))
                } else {
                    String::new()
                };
                format!(
                    "let mask = {pattern}(uv, {}, {}{amplitude}); return mix({}, {}, mask);",
                    scalar("density"),
                    scalar("phase"),
                    image("a", "uv"),
                    image("b", "uv"),
                )
            }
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
        };
        let ty = match spec.output {
            ValueType::Image => "vec4f",
            ValueType::Scalar => "f32",
        };
        let _ = writeln!(shader, "fn {name}(uv: vec2f) -> {ty} {{ {body} }}");
        names.insert(node.id.as_str(), name);
        costs.insert(node.id.as_str(), cost);
    }
    Ok((
        names
            .remove(patch.output.as_str())
            .ok_or_else(|| invalid("missing graph output"))?,
        costs[patch.output.as_str()],
    ))
}

fn validate(programs: &Programs) -> Result<()> {
    let source = programs.source()?;
    let module = naga::front::wgsl::parse_str(&source)
        .map_err(|err| invalid(err.emit_to_string(&source)))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|err| invalid(err.to_string()))?;
    Ok(())
}

pub fn validate_graph(patch: &Patch) -> Result<()> {
    let mut programs = Programs::default();
    *match patch.kind {
        PatchKind::Generator => &mut programs.generator,
        PatchKind::Effect => &mut programs.effect,
        PatchKind::Mixer => &mut programs.mixer,
    } = Some(patch.clone());
    validate(&programs)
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
            generator: Some(generator),
            mixer: Some(mixer),
            effect: Some(effect),
        })
        .unwrap();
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
            };
            let source = Picture {
                id: 0,
                width: 64,
                height: 36,
                pixels: Pixels::Rgba(&[]),
                graph: Some(graph),
                graph_effects: None,
                place: [0.0, 0.0, 1.0, 1.0],
                opacity: 1.0,
                blend: Blend::Alpha,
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
            assert!(
                first.iter().zip(&end).all(|(a, b)| a.abs_diff(*b) <= 1),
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
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: Blend::Alpha,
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
                effects: Effects::default(),
                graph: None,
                graph_effects: None,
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
}
