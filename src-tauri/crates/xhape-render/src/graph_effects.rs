use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};

use wgpu::util::DeviceExt;
use xhape_project::graph::{Library, Patch};
use xhape_project::vj_effects::{Effect, EffectKind};
use xhape_project::vj_modulation::Bands;

use crate::graph_passes::{Frame, Program, Role, State, Upload, needs_passes};
use crate::{Effects, GraphSource, Time};

/// A picture's stack and the project patches it can use.
#[derive(Clone, Copy, Debug)]
pub struct GraphEffects<'a> {
    stack: &'a [Effect],
    library: Option<&'a Library>,
    time: Time,
    mix: Option<(usize, [f32; 2])>,
}

impl<'a> GraphEffects<'a> {
    pub fn new(stack: &'a [Effect], library: Option<&'a Library>, time: Time) -> Option<Self> {
        let chain = Self {
            stack,
            library: Some(library?),
            time,
            mix: None,
        };
        stack
            .iter()
            .any(|effect| chain.patch(effect).is_some())
            .then_some(chain)
    }

    pub fn with_mix(
        stack: &'a [Effect],
        library: Option<&'a Library>,
        time: Time,
        mix: Option<(usize, [f32; 2])>,
    ) -> Option<Self> {
        if stack.is_empty() || mix.is_none() {
            return Self::new(stack, library, time);
        }
        Some(Self {
            stack,
            library,
            time,
            mix,
        })
    }

    pub(crate) fn native_mix(self) -> Option<[(Effects, f32); 2]> {
        let (split, wet) = self.mix?;
        let (clip, layer) = self.stack.split_at(split);
        Some([
            (Effects::new(clip, self.time), wet[0]),
            (Effects::new(layer, self.time), wet[1]),
        ])
    }

    fn patch(&self, effect: &'a Effect) -> Option<(&'a Patch, &'a BTreeMap<String, f32>)> {
        if !effect.bypass
            && let EffectKind::Graph { patch, values } = &effect.kind
        {
            return Some((self.library?.effect(patch)?, values));
        }
        None
    }
}

#[derive(Clone)]
pub(crate) struct Source {
    pub view: wgpu::TextureView,
    pub picture: wgpu::BindGroup,
}

struct Scratch {
    size: (u32, u32),
    images: [Source; 2],
    mixed: Option<Source>,
    /// What each graph with filters keeps between frames, by the effect's ID.
    states: HashMap<String, State>,
}

/// A graph as the device runs it: one pipeline, or the passes of a graph with filters.
enum Compiled {
    Single(Option<wgpu::RenderPipeline>),
    Filters(Option<Program>),
}

impl Compiled {
    fn new(
        device: &wgpu::Device,
        bind: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
        patch: &Patch,
    ) -> Self {
        if needs_passes(patch) {
            Self::Filters(Program::new(device, format, patch, Role::Effect))
        } else {
            Self::Single(crate::graph::effect_pipeline(device, bind, format, patch))
        }
    }

    fn is_usable(&self) -> bool {
        match self {
            Self::Single(pipeline) => pipeline.is_some(),
            Self::Filters(program) => program.is_some(),
        }
    }
}

struct Cached {
    patch: Patch,
    compiled: Compiled,
}

pub(crate) struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    picture: wgpu::BindGroupLayout,
    native_layout: wgpu::BindGroupLayout,
    graph_layout: wgpu::BindGroupLayout,
    native: wgpu::RenderPipeline,
    mix: Mixer,
    graphs: HashMap<String, Cached>,
    scratch: HashMap<usize, Scratch>,
}

impl Renderer {
    pub fn new(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        sampler: &wgpu::Sampler,
        picture: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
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
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let graph_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effect graph bindings"),
            entries: &[
                entry(0, texture),
                entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(3, uniform),
            ],
        });
        let native_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("built-in effect bindings"),
            entries: &[entry(1, uniform), entry(2, uniform)],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("built-in effects"),
            source: wgpu::ShaderSource::Wgsl(crate::SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("built-in effect passes"),
            bind_group_layouts: &[Some(picture), Some(&native_layout)],
            immediate_size: 0,
        });
        let native = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("built-in effect pass"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_effect_pass"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_effect_pass"),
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
        Self {
            device: device.clone(),
            queue: queue.clone(),
            sampler: sampler.clone(),
            format,
            picture: picture.clone(),
            native_layout,
            graph_layout,
            native,
            mix: Mixer::new(device, format),
            graphs: HashMap::new(),
            scratch: HashMap::new(),
        }
    }

    pub fn forget_inactive(&mut self, used: &[bool]) {
        self.scratch.retain(|&slot, _| {
            used.get(slot % (crate::MAX_DRAW_SLOTS + 2))
                .copied()
                .unwrap_or(true)
        });
        if self.graphs.len() > 64 {
            self.graphs.clear();
        }
    }

    pub fn run(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (slot, size): (usize, (u32, u32)),
        input: &Source,
        chain: GraphEffects<'_>,
        signals: (f32, Bands),
    ) -> Option<&Source> {
        let Some((split, wet)) = chain.mix else {
            let result = self.run_stack(encoder, (slot, size), input, chain, signals)?;
            return self.result(slot, result);
        };
        let (clip, layer) = chain.stack.split_at(split);
        let mut current = None;
        for (index, (stack, wet)) in [(clip, wet[0]), (layer, wet[1])].into_iter().enumerate() {
            if stack.is_empty() || wet == 0.0 {
                continue;
            }
            let slot = slot + index * (crate::MAX_DRAW_SLOTS + 2);
            let dry = current
                .and_then(|(previous, result)| self.result(previous, result))
                .unwrap_or(input)
                .clone();
            let chain = GraphEffects {
                stack,
                mix: None,
                ..chain
            };
            if let Some(result) = self.run_stack(encoder, (slot, size), &dry, chain, signals) {
                let scratch = self.scratch.get_mut(&slot)?;
                let result = if wet < 1.0 {
                    let output = scratch.mixed.get_or_insert_with(|| {
                        Scratch::image(
                            &self.device,
                            size,
                            self.format,
                            &self.picture,
                            &self.sampler,
                        )
                    });
                    self.mix.draw(
                        &self.device,
                        encoder,
                        &dry.view,
                        &scratch.images[result].view,
                        &output.view,
                        wet,
                    );
                    2
                } else {
                    result
                };
                current = Some((slot, result));
            }
        }
        let (slot, result) = current?;
        self.result(slot, result)
    }

    fn result(&self, slot: usize, result: usize) -> Option<&Source> {
        let scratch = self.scratch.get(&slot)?;
        scratch.images.get(result).or(scratch.mixed.as_ref())
    }

    fn run_stack(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (slot, size): (usize, (u32, u32)),
        input: &Source,
        chain: GraphEffects<'_>,
        (bpm, bands): (f32, Bands),
    ) -> Option<usize> {
        let scratch = self.scratch.entry(slot).or_insert_with(|| {
            Scratch::new(
                &self.device,
                size,
                self.format,
                &self.picture,
                &self.sampler,
            )
        });
        if scratch.size != size {
            *scratch = Scratch::new(
                &self.device,
                size,
                self.format,
                &self.picture,
                &self.sampler,
            );
        }

        let mut settings = [0.0; crate::graph::UNIFORM_VALUES];
        settings[..9].copy_from_slice(&[
            chain.time.seconds as f32,
            chain.time.beats as f32,
            bpm,
            bands.low,
            bands.mid,
            bands.high,
            bands.level,
            size.0 as f32 / size.1 as f32,
            1.0 / size.1 as f32,
        ]);
        let mut last = None;
        let mut begin = 0;
        let mut used = Vec::new();
        for (at, effect) in chain.stack.iter().enumerate() {
            let Some((patch, values)) = chain.patch(effect) else {
                continue;
            };
            let cached = self
                .graphs
                .entry(patch.id.clone())
                .or_insert_with(|| Cached {
                    patch: patch.clone(),
                    compiled: Compiled::new(&self.device, &self.graph_layout, self.format, patch),
                });
            if !crate::graph::same_program(&cached.patch, patch) {
                let compiled = Compiled::new(&self.device, &self.graph_layout, self.format, patch);
                if compiled.is_usable() || !crate::graph::same_controls(&cached.patch, patch) {
                    cached.compiled = compiled;
                }
                cached.patch = patch.clone();
            }
            if !cached.compiled.is_usable() {
                continue;
            }
            Self::draw_native(
                (&self.device, &self.native, &self.native_layout),
                encoder,
                scratch,
                input,
                &mut last,
                Effects::new(&chain.stack[begin..at], chain.time),
            );
            let input = last.map_or(input, |i: usize| &scratch.images[i]);
            let to = last.map_or(0, |i| 1 - i);
            match &cached.compiled {
                Compiled::Single(Some(pipeline)) => {
                    crate::graph::fill_controls(&mut settings, patch, values, 0);
                    let signals =
                        uniform(&self.device, settings.map(f32::to_le_bytes).as_flattened());
                    let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("effect graph"),
                        layout: &self.graph_layout,
                        entries: &[
                            binding(0, wgpu::BindingResource::TextureView(&input.view)),
                            binding(2, wgpu::BindingResource::Sampler(&self.sampler)),
                            binding(3, signals.as_entire_binding()),
                        ],
                    });
                    draw(encoder, &scratch.images[to].view, pipeline, &[&bindings]);
                }
                Compiled::Filters(Some(program)) => {
                    let state = scratch.states.entry(effect.id.clone());
                    let state = match state {
                        Entry::Occupied(entry) if entry.get().fits(program, size) => {
                            entry.into_mut()
                        }
                        Entry::Occupied(mut entry) => {
                            entry.insert(State::new((&self.device, &self.queue), program, size, 0));
                            entry.into_mut()
                        }
                        Entry::Vacant(entry) => {
                            entry.insert(State::new((&self.device, &self.queue), program, size, 0))
                        }
                    };
                    used.push(effect.id.as_str());
                    state.draw(
                        program,
                        encoder,
                        (&scratch.images[to].view, Some(&input.view)),
                        Frame {
                            source: GraphSource {
                                patch,
                                values,
                                time: chain.time,
                                media: &[],
                            },
                            size,
                            signals: (bpm, bands),
                            clip: 0,
                        },
                        &mut Upload::cpu(),
                    );
                }
                _ => continue,
            }
            last = Some(to);
            begin = at + 1;
        }
        // An effect that is not run lets go of what it kept.
        scratch.states.retain(|id, _| used.contains(&id.as_str()));
        // If a device rejected every graph, apply the full built-in program.
        Self::draw_native(
            (&self.device, &self.native, &self.native_layout),
            encoder,
            scratch,
            input,
            &mut last,
            Effects::new(&chain.stack[begin..], chain.time),
        );
        last
    }

    fn draw_native(
        (device, native, layout): (&wgpu::Device, &wgpu::RenderPipeline, &wgpu::BindGroupLayout),
        encoder: &mut wgpu::CommandEncoder,
        scratch: &Scratch,
        input: &Source,
        last: &mut Option<usize>,
        effects: Effects,
    ) {
        if effects.is_identity() {
            return;
        }
        let input = last.map_or(input, |i| &scratch.images[i]);
        let to = last.map_or(0, |i| 1 - i);
        // The existing shader declares the whole array, even when the pass only uses slot zero.
        let mut packed = [Effects::default().pack(); crate::EFFECTS_BANK_LEN];
        packed[0] = effects.pack();
        let buffer = uniform(device, &crate::effect_bytes(&packed));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("built-in effects"),
            layout,
            entries: &[
                binding(1, buffer.as_entire_binding()),
                binding(2, buffer.as_entire_binding()),
            ],
        });
        draw(
            encoder,
            &scratch.images[to].view,
            native,
            &[&input.picture, &group],
        );
        *last = Some(to);
    }
}

impl Scratch {
    fn new(
        device: &wgpu::Device,
        size: (u32, u32),
        format: wgpu::TextureFormat,
        picture: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> Self {
        Self {
            size,
            images: std::array::from_fn(|_| Self::image(device, size, format, picture, sampler)),
            mixed: None,
            states: HashMap::new(),
        }
    }

    fn image(
        device: &wgpu::Device,
        size: (u32, u32),
        format: wgpu::TextureFormat,
        picture: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> Source {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ordered effects"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ordered effects"),
            layout: picture,
            entries: &[
                binding(0, wgpu::BindingResource::TextureView(&view)),
                binding(1, wgpu::BindingResource::Sampler(sampler)),
            ],
        });
        Source {
            view,
            picture: group,
        }
    }
}

fn binding(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn uniform(device: &wgpu::Device, contents: &[u8]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("ordered effect uniforms"),
        contents,
        usage: wgpu::BufferUsages::UNIFORM,
    })
}

fn draw(
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    groups: &[&wgpu::BindGroup],
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ordered effects"),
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
    for (at, group) in groups.iter().enumerate() {
        pass.set_bind_group(at as u32, *group, &[]);
    }
    pass.draw(0..3, 0..1);
}

pub(crate) struct Mixer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl Mixer {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effect stack mix"),
            source: wgpu::ShaderSource::Wgsl(include_str!("effect_mix.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("effect stack mix"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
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
        Self {
            layout: pipeline.get_bind_group_layout(0),
            pipeline,
        }
    }

    pub(crate) fn draw(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        dry: &wgpu::TextureView,
        wet: &wgpu::TextureView,
        to: &wgpu::TextureView,
        amount: f32,
    ) {
        let amount = uniform(device, &amount.to_le_bytes());
        let inputs = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effect stack mix"),
            layout: &self.layout,
            entries: &[
                binding(0, wgpu::BindingResource::TextureView(dry)),
                binding(1, wgpu::BindingResource::TextureView(wet)),
                binding(2, amount.as_entire_binding()),
            ],
        });
        draw(encoder, to, &self.pipeline, &[&inputs]);
    }
}
