//! Graphs with filters. A graph without them is one shader, where each node is a function of the
//! pixel and a node that reads its input at several points repeats the whole branch before it for
//! each. A **filter** (blur, bloom, edges, sharpen, feedback, trails) needs its neighbours, or the
//! frames before, so the graph is cut at each one: the branch that feeds it is drawn into a texture
//! by a shader of its own, the filter reads that texture in its passes, and what comes after reads
//! the filter's picture as one sample.
//!
//! [`compile`] turns a patch into a [`Plan`], a list of steps (draw a shader, build the mip levels
//! of a texture, keep a picture as the history) over textures the size of the output, which are
//! shared where their lives do not overlap. It needs no device, so [`validate`] can check the
//! shaders. A [`Program`] makes the pipelines of a plan once; a [`State`] holds the textures, bind
//! groups and history of one clip or effect, and [`Program::draw`] records a frame.
//!
//! The pictures between passes are premultiplied light in the composition's format and the size
//! of the output; only the last pass makes the straight colour the compositor reads. A blur
//! reads a texture with mip levels (built by [`Step::Mips`]), so even a wide one is a few
//! prefiltered taps. Feedback and trails keep their last picture in a texture of their own,
//! copied from the pass that made it; it is cleared when the clip starts again (its time runs
//! backwards), is another clip, or the output changes size (a new state).
//!
//! A **media node** (a video or image, a live input, a text block) shows a picture that is made
//! outside the graph. The state keeps a texture for each, which [`State::draw`] fills with the
//! picture of the frame (nothing is a transparent one), and the passes that hold the node read it
//! like any other picture, fitted into the output with its shape kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};

use xhape_project::Result;
use xhape_project::graph::{Node, NodeKind, Patch, ValueType, invalid};
use xhape_project::vj_modulation::Bands;

use crate::graph::{PRELUDE, UNIFORM_BYTES, UNIFORM_VALUES, check_wgsl, emit, fill_controls};
use crate::yuv;
use crate::{GraphMedia, GraphSource, Pixels};

const FILTERS: &str = include_str!("graph_filters.wgsl");
/// Mip levels a picture has below its own: a blur of a tenth of the height reads the one about as
/// wide as the gap between its taps.
const MAX_MIPS: u32 = 6;
/// The longest step of time the history takes into account: a stall does not throw it.
const MAX_DT: f32 = 0.25;
/// Where the bind group of a pass has its first picture: before it the input, sampler and uniform.
const FIRST_PICTURE: u32 = 4;
/// What a media node's picture is kept as: the format of every picture the screen uploads.
const MEDIA_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DOWN: &str = "
struct Out { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y, 0.0, 1.0), uv);
}
@fragment fn fs(in: Out) -> @location(0) vec4f { return textureSampleLevel(src, smp, in.uv, 0.0); }
";

/// What a graph is for: a generator has nothing coming in, an effect has the picture to process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Generator,
    Effect,
}

impl Role {
    fn input(self) -> &'static str {
        match self {
            Self::Generator => "empty_image",
            Self::Effect => "scene",
        }
    }
}

/// What a pass reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Read {
    Texture(usize),
    History(usize),
    /// The picture of a media node, by its place in [`Plan::media`].
    Media(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Texture(usize),
    /// The picture the graph makes.
    Output,
}

#[derive(Clone, Debug)]
pub(crate) enum Step {
    /// A shader over the whole picture: its pictures bound in order from [`FIRST_PICTURE`] and, when
    /// `input` is set, the picture an effect processes.
    Draw {
        source: String,
        reads: Vec<Read>,
        to: Target,
        input: bool,
    },
    /// The mip levels below the first of a texture.
    Mips(usize),
    /// A texture copied into a history, which the next frame reads.
    Keep { from: usize, history: usize },
}

#[derive(Debug)]
pub(crate) struct Plan {
    pub steps: Vec<Step>,
    /// The textures the steps use, each with whether it has mip levels.
    pub textures: Vec<bool>,
    pub histories: usize,
    /// The id of each media node whose picture the passes read.
    pub media: Vec<String>,
}

#[derive(Clone, Copy)]
enum Ending {
    /// The value of the node as it is: premultiplied light for the next pass.
    Light,
    /// What the compositor reads: a straight colour.
    Picture,
}

struct Builder<'a> {
    patch: &'a Patch,
    role: Role,
    order: Vec<&'a Node>,
    edges: BTreeMap<(&'a str, &'a str), &'a str>,
    steps: Vec<Step>,
    /// Whether each texture has mip levels.
    mips: Vec<bool>,
    mipped: BTreeSet<usize>,
    /// The texture holding the picture of each filter drawn so far.
    ready: BTreeMap<&'a str, usize>,
    histories: usize,
    /// The place in [`Plan::media`] of each media node.
    media: BTreeMap<&'a str, usize>,
}

/// Whether the part of `patch` that makes its picture needs passes: it has a filter or a media node.
pub(crate) fn needs_passes(patch: &Patch) -> bool {
    patch.order().is_ok_and(|order| {
        order
            .iter()
            .any(|node| node.kind.is_filter() || node.kind.is_media())
    })
}

/// The passes of `patch`, which has filters or media, as the steps over textures a frame is made of.
pub(crate) fn compile(patch: &Patch, role: Role) -> Result<Plan> {
    let mut builder = Builder {
        patch,
        role,
        order: patch.order()?,
        edges: patch
            .edges
            .iter()
            .map(|e| ((e.to.as_str(), e.input.as_str()), e.from.as_str()))
            .collect(),
        steps: Vec::new(),
        mips: Vec::new(),
        mipped: BTreeSet::new(),
        ready: BTreeMap::new(),
        histories: 0,
        media: BTreeMap::new(),
    };
    for node in builder.order.clone() {
        if node.kind.is_media() {
            let at = builder.media.len();
            builder.media.insert(node.id.as_str(), at);
        }
        if node.kind.is_filter() {
            builder.filter(node)?;
        }
    }
    let output = patch.output.as_str();
    builder.pass(&[output], None, output, Ending::Picture, Target::Output)?;
    let textures = allocate(&mut builder.steps, &builder.mips);
    let mut media = vec![String::new(); builder.media.len()];
    for (id, at) in &builder.media {
        media[*at] = (*id).to_owned();
    }
    Ok(Plan {
        steps: builder.steps,
        textures,
        histories: builder.histories,
        media,
    })
}

impl<'a> Builder<'a> {
    fn texture(&mut self, mips: bool) -> usize {
        self.mips.push(mips);
        self.mips.len() - 1
    }

    fn mip(&mut self, texture: usize) {
        self.mips[texture] = true;
        if self.mipped.insert(texture) {
            self.steps.push(Step::Mips(texture));
        }
    }

    /// The nodes that `roots` need, and the filters whose pictures they read.
    fn needs(&self, roots: &[&'a str]) -> (BTreeSet<&'a str>, Vec<&'a str>) {
        let nodes: BTreeMap<_, _> = self
            .order
            .iter()
            .map(|node| (node.id.as_str(), *node))
            .collect();
        let (mut included, mut seen) = (BTreeSet::new(), Vec::new());
        let mut pending = roots.to_vec();
        while let Some(id) = pending.pop() {
            if self.ready.contains_key(id) {
                if !seen.contains(&id) {
                    seen.push(id);
                }
            } else if let Some(node) = nodes.get(id)
                && included.insert(id)
            {
                for port in node.kind.spec().inputs {
                    pending.extend(self.edges.get(&(id, port.name)));
                }
            }
        }
        (included, seen)
    }

    /// Adds the passes of one filter and notes the texture its picture is in.
    fn filter(&mut self, node: &'a Node) -> Result<()> {
        let source = *self
            .edges
            .get(&(node.id.as_str(), "image"))
            .ok_or_else(|| invalid(format!("connect {}.image", node.id)))?;
        // The picture the filter reads: the one of a filter before it, or drawn by a pass.
        let image = if let Some(&texture) = self.ready.get(source) {
            texture
        } else {
            let texture = self.texture(false);
            self.pass(
                &[source],
                None,
                source,
                Ending::Light,
                Target::Texture(texture),
            )?;
            texture
        };
        let numbers: Vec<&str> = node
            .kind
            .spec()
            .inputs
            .iter()
            .filter(|port| port.ty == ValueType::Scalar)
            .filter_map(|port| self.edges.get(&(node.id.as_str(), port.name)).copied())
            .collect();
        let id = node.id.as_str();
        let out = self.texture(false);
        let draw = |this: &mut Self, step, reads, to| {
            this.pass(&numbers, Some((node, step, reads)), id, Ending::Light, to)
        };
        match node.kind {
            NodeKind::Blur => {
                self.mip(image);
                draw(self, 0, vec![Read::Texture(image)], Target::Texture(out))?;
            }
            NodeKind::Bloom => {
                let bright = self.texture(true);
                draw(self, 0, vec![Read::Texture(image)], Target::Texture(bright))?;
                self.mip(bright);
                let reads = vec![Read::Texture(image), Read::Texture(bright)];
                draw(self, 1, reads, Target::Texture(out))?;
            }
            NodeKind::Feedback | NodeKind::Trails => {
                let history = self.histories;
                self.histories += 1;
                let reads = vec![Read::Texture(image), Read::History(history)];
                draw(self, 0, reads, Target::Texture(out))?;
                self.steps.push(Step::Keep { from: out, history });
            }
            _ => draw(self, 0, vec![Read::Texture(image)], Target::Texture(out))?,
        }
        self.ready.insert(id, out);
        Ok(())
    }

    /// Adds a pass whose shader holds what `roots` need, then reads `result`. `filter` is the node
    /// whose own body is drawn, its step, and the pictures it reads.
    fn pass(
        &mut self,
        roots: &[&'a str],
        filter: Option<(&'a Node, u8, Vec<Read>)>,
        result: &str,
        ending: Ending,
        to: Target,
    ) -> Result<()> {
        let (mut included, seen) = self.needs(roots);
        let mut reads: Vec<Read> = seen
            .iter()
            .map(|id| Read::Texture(self.ready[id]))
            .collect();
        let seeded: BTreeMap<&str, String> = seen
            .iter()
            .enumerate()
            .map(|(at, id)| (*id, format!("graph_t{at}")))
            .collect();
        let target = filter
            .as_ref()
            .map(|(node, step, _)| (node.id.as_str(), *step));
        if let Some((node, _, own)) = filter {
            included.insert(node.id.as_str());
            reads.extend(own);
        }
        let nodes: Vec<&Node> = self
            .order
            .iter()
            .copied()
            .filter(|node| included.contains(node.id.as_str()))
            .collect();
        // The media nodes' pictures come after the others, each read by a function of its node.
        let mut pixels = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            if let Some(&media) = self.media.get(node.id.as_str()) {
                pixels.push((index, reads.len()));
                reads.push(Read::Media(media));
            }
        }
        let mut shader = String::from(PRELUDE);
        shader.push_str(FILTERS);
        for (at, _) in reads.iter().enumerate() {
            let _ = writeln!(
                shader,
                "@group(0) @binding({}) var pass_{at}: texture_2d<f32>;",
                FIRST_PICTURE as usize + at
            );
        }
        for at in 0..seeded.len() {
            let _ = writeln!(
                shader,
                "fn graph_t{at}(uv: vec2f) -> vec4f {{ if !inside(uv) {{ return vec4f(0.0); }} return textureSampleLevel(pass_{at}, linear_sampler, uv, 0.0); }}"
            );
        }
        for (index, at) in pixels {
            let _ = writeln!(
                shader,
                "fn graph_0_{index}_pixel(uv: vec2f) -> vec4f {{ let st = fit_uv(uv, vec2f(textureDimensions(pass_{at}))); if !inside(st) {{ return vec4f(0.0); }} let c = textureSampleLevel(pass_{at}, linear_sampler, st, 0.0); return vec4f(c.rgb * c.a, c.a); }}"
            );
        }
        let start = shader.len();
        let (names, _) = emit(
            &mut shader,
            self.patch,
            0,
            (self.role.input(), "empty_image"),
            &nodes,
            seeded,
            target,
        )?;
        let input = self.role == Role::Effect && shader[start..].contains("scene(");
        let value = names
            .get(result)
            .ok_or_else(|| invalid("missing graph output"))?;
        let _ = match ending {
            Ending::Light => writeln!(
                shader,
                "@fragment fn fs(in: Out) -> @location(0) vec4f {{ return {value}(in.uv); }}"
            ),
            Ending::Picture => writeln!(
                shader,
                "@fragment fn fs(in: Out) -> @location(0) vec4f {{ let c = {value}(in.uv); return vec4f(clamp(c.rgb / max(c.a, 0.00001), vec3f(0.0), vec3f(1.0)), c.a); }}"
            ),
        };
        self.steps.push(Step::Draw {
            source: shader,
            reads,
            to,
            input,
        });
        Ok(())
    }
}

/// The body of a filter's function, for its `step` (a bloom has two passes), of which `scalar`
/// writes each number input; the pictures it reads are `pass_0` and `pass_1`.
pub(crate) fn filter_body(
    kind: NodeKind,
    step: u8,
    scalar: &dyn Fn(&'static str) -> String,
) -> String {
    match kind {
        NodeKind::Blur => format!("return blur_image(pass_0, uv, {});", scalar("radius")),
        NodeKind::Bloom if step == 0 => {
            format!("return bright_image(pass_0, uv, {});", scalar("threshold"))
        }
        NodeKind::Bloom => format!(
            "return bloom_image(pass_0, pass_1, uv, {}, {});",
            scalar("radius"),
            scalar("intensity")
        ),
        NodeKind::Edges => format!("return edges_image(pass_0, uv, {});", scalar("strength")),
        NodeKind::Sharpen => format!("return sharpen_image(pass_0, uv, {});", scalar("amount")),
        NodeKind::Feedback => format!(
            "return feedback_image(pass_0, pass_1, uv, {}, {}, {}, vec2f({}, {}));",
            scalar("amount"),
            scalar("zoom"),
            scalar("rotation"),
            scalar("offsetX"),
            scalar("offsetY"),
        ),
        NodeKind::Trails => format!(
            "return trails_image(pass_0, pass_1, uv, {});",
            scalar("decay")
        ),
        _ => "return empty_image(uv);".into(),
    }
}

/// Gives each texture of `steps` a place among as few as possible: one is free for another once
/// its last step has run, and a pass never writes where it reads. Returns whether each place has
/// mip levels.
fn allocate(steps: &mut [Step], mips: &[bool]) -> Vec<bool> {
    let mut last = vec![0; mips.len()];
    for (at, step) in steps.iter().enumerate() {
        match step {
            Step::Draw { reads, to, .. } => {
                for read in reads {
                    if let Read::Texture(texture) = read {
                        last[*texture] = at;
                    }
                }
                if let Target::Texture(texture) = to {
                    last[*texture] = last[*texture].max(at);
                }
            }
            Step::Mips(texture) => last[*texture] = at,
            Step::Keep { from, .. } => last[*from] = at,
        }
    }
    let mut place = vec![usize::MAX; mips.len()];
    // Each place: whether it has mip levels, and whether it is free.
    let mut places: Vec<(bool, bool)> = Vec::new();
    for (at, step) in steps.iter_mut().enumerate() {
        if let Step::Draw {
            to: Target::Texture(texture),
            ..
        } = step
        {
            let free = places
                .iter()
                .position(|&(has_mips, free)| free && has_mips == mips[*texture]);
            let found = free.unwrap_or_else(|| {
                places.push((mips[*texture], true));
                places.len() - 1
            });
            places[found].1 = false;
            place[*texture] = found;
        }
        match step {
            Step::Draw { reads, to, .. } => {
                for read in reads {
                    if let Read::Texture(texture) = read {
                        *texture = place[*texture];
                    }
                }
                if let Target::Texture(texture) = to {
                    *texture = place[*texture];
                }
            }
            Step::Mips(texture) => *texture = place[*texture],
            Step::Keep { from, .. } => *from = place[*from],
        }
        for (texture, &until) in last.iter().enumerate() {
            if until == at && place[texture] != usize::MAX {
                places[place[texture]].1 = true;
            }
        }
    }
    places.into_iter().map(|(has_mips, _)| has_mips).collect()
}

/// Checks the shaders of the passes of a graph with filters.
pub(crate) fn validate(patch: &Patch, role: Role) -> Result<()> {
    for step in compile(patch, role)?.steps {
        if let Step::Draw { source, .. } = step {
            check_wgsl(&source)?;
        }
    }
    Ok(())
}

struct Pipe {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// The pipelines of the passes of a patch, made once and shared by every clip or effect that
/// draws it.
pub(crate) struct Program {
    id: u64,
    plan: Plan,
    format: wgpu::TextureFormat,
    sampler: wgpu::Sampler,
    /// One for each step that draws.
    pipes: Vec<Option<Pipe>>,
    down: Option<Pipe>,
}

impl Program {
    /// `None` when the patch cannot be compiled or the device rejects a shader.
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        patch: &Patch,
        role: Role,
    ) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let plan = compile(patch, role).ok()?;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let make = |source: &str, entries: &[wgpu::BindGroupLayoutEntry]| {
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("graph pass"),
                entries,
            });
            crate::graph::pipeline(device, &layout, format, source.to_owned())
                .map(|pipeline| Pipe { pipeline, layout })
        };
        let mut pipes = Vec::new();
        for step in &plan.steps {
            pipes.push(match step {
                Step::Draw {
                    source,
                    reads,
                    input,
                    ..
                } => {
                    let mut entries = vec![
                        entry(2, sampler),
                        entry(
                            3,
                            wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                            },
                        ),
                    ];
                    entries.extend(input.then(|| entry(0, texture)));
                    entries.extend(
                        (0..reads.len()).map(|at| entry(FIRST_PICTURE + at as u32, texture)),
                    );
                    Some(make(source, &entries)?)
                }
                _ => None,
            });
        }
        let down = if plan.steps.iter().any(|step| matches!(step, Step::Mips(_))) {
            Some(make(DOWN, &[entry(0, texture), entry(2, sampler)])?)
        } else {
            None
        };
        Some(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            plan,
            format,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("graph passes"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            pipes,
            down,
        })
    }
}

/// A picture between passes.
struct Picture {
    texture: wgpu::Texture,
    /// All its levels, to read.
    view: wgpu::TextureView,
    /// Each level alone, to draw (the first is the picture) and to read the one above.
    levels: Vec<wgpu::TextureView>,
}

enum Prepared {
    None,
    /// The bind group of a pass that reads no input picture.
    Draw(Option<wgpu::BindGroup>),
    /// What reads each level to draw the one below.
    Mips(Vec<wgpu::BindGroup>),
}

/// What fills the texture of a media node: the GPU converts YUV pictures when `yuv` is given.
pub(crate) struct Upload<'a> {
    pub yuv: Option<&'a mut Option<yuv::Converter>>,
    /// Whether the GPU takes 16-bit textures, which P010 pictures need.
    pub wide: bool,
    /// The first of the converter's places for this graph's media nodes.
    pub slot: usize,
}

impl Upload<'_> {
    /// Nothing converts on the GPU: the pictures are decoded on the CPU.
    pub fn cpu() -> Upload<'static> {
        Upload {
            yuv: None,
            wide: false,
            slot: 0,
        }
    }
}

/// The picture of a media node, kept while it does not change.
struct MediaTexture {
    id: u64,
    size: (u32, u32),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// What one clip or effect keeps between frames: the textures its passes use at one size, their bind
/// groups and the history of its feedback and trails.
pub(crate) struct State {
    device: wgpu::Device,
    queue: wgpu::Queue,
    program: u64,
    size: (u32, u32),
    clip: u64,
    seconds: Option<f64>,
    uniform: wgpu::Buffer,
    pictures: Vec<Picture>,
    histories: Vec<Picture>,
    prepared: Vec<Prepared>,
    /// The picture of each media node of the plan, `None` while it has none.
    media: Vec<Option<MediaTexture>>,
    /// A transparent texel, what a media node without a picture reads.
    blank: wgpu::TextureView,
    /// The levels of a picture with mips, 1 for one without.
    levels: u32,
}

/// What is drawn in a frame.
#[derive(Clone, Copy)]
pub(crate) struct Frame<'a> {
    pub source: GraphSource<'a>,
    pub size: (u32, u32),
    pub signals: (f32, Bands),
    /// What the history belongs to: another clip starts it again.
    pub clip: u64,
}

impl State {
    pub fn new(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        program: &Program,
        size: (u32, u32),
        clip: u64,
    ) -> Self {
        let levels = size.0.min(size.1).max(1).ilog2().min(MAX_MIPS) + 1;
        let picture = |mips: bool, usage: wgpu::TextureUsages| {
            let count = if mips { levels } else { 1 };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("graph pass"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: program.format,
                usage: usage
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let levels = (0..count)
                .map(|level| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect();
            Picture {
                texture,
                view,
                levels,
            }
        };
        let mut state = Self {
            device: device.clone(),
            queue: queue.clone(),
            program: program.id,
            size,
            clip,
            seconds: None,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("graph passes"),
                size: UNIFORM_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            pictures: program
                .plan
                .textures
                .iter()
                .map(|&mips| picture(mips, wgpu::TextureUsages::COPY_SRC))
                .collect(),
            histories: (0..program.plan.histories)
                .map(|_| picture(false, wgpu::TextureUsages::COPY_DST))
                .collect(),
            prepared: Vec::new(),
            media: program.plan.media.iter().map(|_| None).collect(),
            blank: device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("graph blank"),
                    size: wgpu::Extent3d::default(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: MEDIA_FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default()),
            levels,
        };
        state.prepared = program
            .plan
            .steps
            .iter()
            .enumerate()
            .map(|(at, step)| match step {
                // A media picture can change between frames, so its pass makes its group then.
                Step::Draw {
                    input: false,
                    reads,
                    ..
                } if !reads.iter().any(|read| matches!(read, Read::Media(_))) => {
                    Prepared::Draw(Some(state.group(program, at, None)))
                }
                Step::Draw { .. } => Prepared::Draw(None),
                Step::Mips(texture) => Prepared::Mips(
                    state.pictures[*texture]
                        .levels
                        .iter()
                        .take(state.levels as usize - 1)
                        .map(|level| {
                            let down = program.down.as_ref().expect("a pipeline for the mips");
                            device.create_bind_group(&wgpu::BindGroupDescriptor {
                                label: Some("graph mips"),
                                layout: &down.layout,
                                entries: &[
                                    binding(0, wgpu::BindingResource::TextureView(level)),
                                    binding(2, wgpu::BindingResource::Sampler(&program.sampler)),
                                ],
                            })
                        })
                        .collect(),
                ),
                Step::Keep { .. } => Prepared::None,
            })
            .collect();
        state
    }

    /// Whether this state was made for `program` at `size`.
    pub fn fits(&self, program: &Program, size: (u32, u32)) -> bool {
        self.program == program.id && self.size == size
    }

    /// The bind group of the pass of step `at`, reading `input` when it has one.
    fn group(
        &self,
        program: &Program,
        at: usize,
        input: Option<&wgpu::TextureView>,
    ) -> wgpu::BindGroup {
        let (Step::Draw { reads, .. }, Some(pipe)) = (&program.plan.steps[at], &program.pipes[at])
        else {
            unreachable!("only a pass that draws has a bind group");
        };
        let mut entries = vec![
            binding(2, wgpu::BindingResource::Sampler(&program.sampler)),
            binding(3, self.uniform.as_entire_binding()),
        ];
        entries.extend(input.map(|view| binding(0, wgpu::BindingResource::TextureView(view))));
        entries.extend(reads.iter().enumerate().map(|(n, read)| {
            let picture = match *read {
                Read::Texture(texture) => &self.pictures[texture],
                Read::History(history) => &self.histories[history],
                Read::Media(media) => {
                    let view = self.media[media].as_ref().map_or(&self.blank, |m| &m.view);
                    return binding(
                        FIRST_PICTURE + n as u32,
                        wgpu::BindingResource::TextureView(view),
                    );
                }
            };
            binding(
                FIRST_PICTURE + n as u32,
                wgpu::BindingResource::TextureView(&picture.view),
            )
        }));
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("graph pass"),
            layout: &pipe.layout,
            entries: &entries,
        })
    }

    /// Puts the picture of each media node `names` in its texture, when it is not already there;
    /// a node with no picture, or one the GPU cannot take, reads nothing.
    fn fill_media(&mut self, names: &[String], media: &[GraphMedia<'_>], upload: &mut Upload<'_>) {
        let limit = self.device.limits().max_texture_dimension_2d;
        for (at, name) in names.iter().enumerate() {
            let Some(picture) = media.iter().find(|m| m.node == name).filter(|m| {
                (1..=limit).contains(&m.width)
                    && (1..=limit).contains(&m.height)
                    && m.pixels.fits(m.width, m.height)
            }) else {
                self.media[at] = None;
                continue;
            };
            let size = (picture.width, picture.height);
            let mut kept = self.media[at].take().filter(|kept| kept.size == size);
            if kept.as_ref().is_some_and(|kept| kept.id == picture.id) {
                self.media[at] = kept;
                continue;
            }
            let media = kept.get_or_insert_with(|| {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("graph media"),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: MEDIA_FORMAT,
                    // Also drawn into, when its picture is YUV (see [`crate::yuv`]).
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_DST
                        | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                MediaTexture {
                    id: 0,
                    size,
                    view: texture.create_view(&Default::default()),
                    texture,
                }
            });
            media.id = picture.id;
            let converter = upload.yuv.as_deref_mut();
            match (picture.pixels, converter) {
                (Pixels::Yuv(planes, format), Some(converter)) if upload.wide || !format.wide => {
                    converter
                        .get_or_insert_with(|| yuv::Converter::new(&self.device))
                        .convert(
                            (&self.device, &self.queue),
                            upload.slot + at,
                            &media.view,
                            size,
                            planes,
                            format,
                        );
                }
                (pixels, _) => {
                    self.queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &media.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &pixels.rgba(size.0, size.1),
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(size.0 * 4),
                            rows_per_image: Some(size.1),
                        },
                        wgpu::Extent3d {
                            width: size.0,
                            height: size.1,
                            depth_or_array_layers: 1,
                        },
                    );
                }
            }
            self.media[at] = kept;
        }
    }

    /// Draws a frame of `program` into `target`; `false` when it cannot be drawn. `input` is the
    /// picture an effect processes.
    pub fn draw(
        &mut self,
        program: &Program,
        encoder: &mut wgpu::CommandEncoder,
        (target, input): (&wgpu::TextureView, Option<&wgpu::TextureView>),
        frame: Frame<'_>,
        upload: &mut Upload<'_>,
    ) -> bool {
        let Frame {
            source:
                GraphSource {
                    patch,
                    values,
                    time,
                    media,
                },
            size,
            signals: (bpm, bands),
            clip,
        } = frame;
        // The history starts again when the clip does (its time runs backwards) or another takes
        // the place; a step of time is how much it fades and moves.
        let mut start = std::mem::replace(&mut self.clip, clip) != clip;
        let mut dt = 0.0;
        match self.seconds.replace(time.seconds) {
            Some(last) if time.seconds >= last => dt = ((time.seconds - last) as f32).min(MAX_DT),
            Some(_) => start = true,
            None => {}
        }
        let (width, height) = (size.0 as f32, size.1 as f32);
        let mut settings = [0.0; UNIFORM_VALUES];
        settings[..12].copy_from_slice(&[
            time.seconds as f32,
            time.beats as f32,
            bpm,
            bands.low,
            bands.mid,
            bands.high,
            bands.level,
            width / height,
            1.0 / height,
            height,
            (self.levels - 1) as f32,
            dt,
        ]);
        fill_controls(&mut settings, patch, values, 0);
        self.fill_media(&program.plan.media, media, upload);
        self.queue.write_buffer(
            &self.uniform,
            0,
            settings.map(f32::to_le_bytes).as_flattened(),
        );
        if start {
            for history in &self.histories {
                render(encoder, &history.levels[0], None);
            }
        }
        for (at, step) in program.plan.steps.iter().enumerate() {
            match step {
                Step::Draw {
                    to,
                    input: reads_input,
                    ..
                } => {
                    let Some(pipe) = &program.pipes[at] else {
                        return false;
                    };
                    let made;
                    let group = match &self.prepared[at] {
                        Prepared::Draw(Some(group)) => group,
                        _ => {
                            let view = input.filter(|_| *reads_input);
                            if *reads_input && view.is_none() {
                                return false;
                            }
                            made = self.group(program, at, view);
                            &made
                        }
                    };
                    let view = match to {
                        Target::Texture(texture) => &self.pictures[*texture].levels[0],
                        Target::Output => target,
                    };
                    render(encoder, view, Some((&pipe.pipeline, group)));
                }
                Step::Mips(texture) => {
                    let (Some(down), Prepared::Mips(groups)) = (&program.down, &self.prepared[at])
                    else {
                        return false;
                    };
                    let levels = &self.pictures[*texture].levels;
                    for (level, group) in groups.iter().enumerate() {
                        render(encoder, &levels[level + 1], Some((&down.pipeline, group)));
                    }
                }
                Step::Keep { from, history } => {
                    encoder.copy_texture_to_texture(
                        self.pictures[*from].texture.as_image_copy(),
                        self.histories[*history].texture.as_image_copy(),
                        wgpu::Extent3d {
                            width: size.0,
                            height: size.1,
                            depth_or_array_layers: 1,
                        },
                    );
                }
            }
        }
        true
    }
}

fn binding(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

/// One pass over the whole of `view`: what `pass` draws, or a clear.
fn render(
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    pass: Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)>,
) {
    let mut render = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("graph pass"),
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
    if let Some((pipeline, group)) = pass {
        render.set_pipeline(pipeline);
        render.set_bind_group(0, group, &[]);
        render.draw(0..3, 0..1);
    }
}
