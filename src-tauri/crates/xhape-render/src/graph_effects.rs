use std::collections::{BTreeMap, HashMap};

use wgpu::util::DeviceExt;
use xhape_project::graph::{Library, Patch};
use xhape_project::vj_effects::{Effect, EffectKind};
use xhape_project::vj_modulation::Bands;

use crate::{Effects, Time};

/// A picture's stack and the project patches it can use.
#[derive(Clone, Copy, Debug)]
pub struct GraphEffects<'a> {
    stack: &'a [Effect],
    library: &'a Library,
    time: Time,
}

impl<'a> GraphEffects<'a> {
    pub fn new(stack: &'a [Effect], library: Option<&'a Library>, time: Time) -> Option<Self> {
        let chain = Self {
            stack,
            library: library?,
            time,
        };
        stack
            .iter()
            .any(|effect| chain.patch(effect).is_some())
            .then_some(chain)
    }

    fn patch(&self, effect: &'a Effect) -> Option<(&'a Patch, &'a BTreeMap<String, f32>)> {
        if !effect.bypass
            && let EffectKind::Graph { patch, values } = &effect.kind
        {
            return Some((self.library.effect(patch)?, values));
        }
        None
    }
}

pub(crate) struct Source {
    pub view: wgpu::TextureView,
    pub picture: wgpu::BindGroup,
}

struct Scratch {
    size: (u32, u32),
    images: [Source; 2],
}

struct Cached {
    patch: Patch,
    pipeline: Option<wgpu::RenderPipeline>,
}

pub(crate) struct Renderer {
    device: wgpu::Device,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    picture: wgpu::BindGroupLayout,
    native_layout: wgpu::BindGroupLayout,
    graph_layout: wgpu::BindGroupLayout,
    native: wgpu::RenderPipeline,
    graphs: HashMap<String, Cached>,
    scratch: HashMap<usize, Scratch>,
}

impl Renderer {
    pub fn new(
        device: &wgpu::Device,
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
            entries: &[entry(1, uniform)],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("built-in effects"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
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
            sampler: sampler.clone(),
            format,
            picture: picture.clone(),
            native_layout,
            graph_layout,
            native,
            graphs: HashMap::new(),
            scratch: HashMap::new(),
        }
    }

    pub fn forget_inactive(&mut self, used: &[bool]) {
        self.scratch
            .retain(|&slot, _| used.get(slot).copied().unwrap_or(true));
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
        (bpm, bands): (f32, Bands),
    ) -> Option<&Source> {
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
        for (at, effect) in chain.stack.iter().enumerate() {
            let Some((patch, values)) = chain.patch(effect) else {
                continue;
            };
            let cached = self
                .graphs
                .entry(patch.id.clone())
                .or_insert_with(|| Cached {
                    patch: patch.clone(),
                    pipeline: crate::graph::effect_pipeline(
                        &self.device,
                        &self.graph_layout,
                        self.format,
                        patch,
                    ),
                });
            if !crate::graph::same_program(&cached.patch, patch) {
                let pipeline = crate::graph::effect_pipeline(
                    &self.device,
                    &self.graph_layout,
                    self.format,
                    patch,
                );
                if pipeline.is_some() || !crate::graph::same_controls(&cached.patch, patch) {
                    cached.pipeline = pipeline;
                }
                cached.patch = patch.clone();
            }
            let Some(pipeline) = &cached.pipeline else {
                continue;
            };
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
            crate::graph::fill_controls(&mut settings, patch, values, 0);
            let signals = uniform(&self.device, settings.map(f32::to_le_bytes).as_flattened());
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
            last = Some(to);
            begin = at + 1;
        }
        // If a device rejected every graph, apply the full built-in program.
        Self::draw_native(
            (&self.device, &self.native, &self.native_layout),
            encoder,
            scratch,
            input,
            &mut last,
            Effects::new(&chain.stack[begin..], chain.time),
        );
        last.map(|i| &scratch.images[i])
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
        let mut packed = [Effects::default().pack(); crate::MAX_LAYERS];
        packed[0] = effects.pack();
        let buffer = uniform(device, &crate::effect_bytes(&packed));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("built-in effects"),
            layout,
            entries: &[binding(1, buffer.as_entire_binding())],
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
        let images = std::array::from_fn(|_| {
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
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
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
        });
        Self { size, images }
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
