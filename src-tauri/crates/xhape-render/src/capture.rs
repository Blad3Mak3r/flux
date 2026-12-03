//! Drawing the composition with no window and reading it back, for the recorder. [`Screen::capture`]
//! draws a frame exactly as a window shows the composition (the same passes, through the same
//! shader, into an 8-bit sRGB texture of the composition's size) and starts copying it to the CPU;
//! the copy is finished by a later call, so a render loop never waits for the GPU to hand a frame
//! over.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::{Item, Post, Screen, compose};

/// What a frame is read back in: what the window's sRGB surface holds.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Frames in flight at once; a capture that finds them all busy draws nothing.
const SLOTS: usize = 3;

const PENDING: u8 = 0;
const MAPPED: u8 = 1;
const FAILED: u8 = 2;

/// A frame read back from the GPU: `rgba` is `width * height` pixels of 8-bit sRGB, rows top to
/// bottom, and `tag` is what the caller gave [`Screen::capture`] when it asked for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    pub tag: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The bytes of a row of `width` pixels once padded to what a texture copy needs.
pub fn padded_row(width: u32) -> u32 {
    (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT
}

/// `padded` (rows of [`padded_row`] bytes) as `width * height` pixels with no padding.
pub fn unpad(padded: &[u8], width: u32, height: u32) -> Vec<u8> {
    let (row, stride) = (width as usize * 4, padded_row(width) as usize);
    let mut out = Vec::with_capacity(row * height as usize);
    for line in padded.chunks(stride).take(height as usize) {
        out.extend_from_slice(&line[..row]);
    }
    out
}

struct Slot {
    buffer: wgpu::Buffer,
    /// Whether the buffer has mapped yet (it is set by the GPU's callback).
    state: Arc<AtomicU8>,
    /// The tag of the frame being copied into it; `None` when it is free.
    tag: Option<u64>,
}

/// The target a frame is drawn on and the buffers it is copied into.
pub(crate) struct Capture {
    size: (u32, u32),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    slots: Vec<Slot>,
}

impl Capture {
    fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let slots = (0..SLOTS)
            .map(|_| Slot {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("capture"),
                    size: u64::from(padded_row(size.0)) * u64::from(size.1),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(PENDING)),
                tag: None,
            })
            .collect();
        Self {
            size,
            texture,
            view,
            slots,
        }
    }

    /// The frames whose copies have finished, oldest first; their slots are free again.
    fn harvest(&mut self) -> Vec<Captured> {
        let (width, height) = self.size;
        let mut done = Vec::new();
        for slot in &mut self.slots {
            let Some(tag) = slot.tag else { continue };
            match slot.state.load(Ordering::Acquire) {
                MAPPED => {
                    if let Ok(view) = slot.buffer.slice(..).get_mapped_range() {
                        done.push(Captured {
                            tag,
                            width,
                            height,
                            rgba: unpad(&view, width, height),
                        });
                    }
                    slot.buffer.unmap();
                }
                FAILED => {}
                _ => continue,
            }
            slot.tag = None;
        }
        done.sort_by_key(|frame| frame.tag);
        done
    }
}

impl Screen {
    /// Draws `items` as the composition of `composition` pixels, through `post`, as a window shows
    /// it, and starts reading the picture back under `tag`. The answer is the frames that were
    /// started by earlier calls and have arrived by now, oldest first; none when nothing has. When
    /// every buffer is still being read, this frame is not drawn at all (the caller sees its tag
    /// never come back). Only for a screen made with [`Screen::offscreen`].
    pub fn capture(
        &mut self,
        items: &[Item<'_>],
        composition: (u32, u32),
        post: &Post,
        tag: u64,
    ) -> Vec<Captured> {
        if self.surface.is_some() {
            return Vec::new();
        }
        let size = compose::work_size(composition, self.device.limits().max_texture_dimension_2d);
        let mut done = Vec::new();
        let mut capture = match self.capture.take() {
            Some(capture) if capture.size == size => capture,
            Some(mut old) => {
                done = finish(&self.device, &mut old);
                Capture::new(&self.device, size)
            }
            None => Capture::new(&self.device, size),
        };
        // Mapping finishes inside a poll, which is not allowed to wait here.
        let _ = self.device.poll(wgpu::PollType::Poll);
        done.extend(capture.harvest());
        if capture.slots.iter().any(|slot| slot.tag.is_none()) {
            self.draw_into(&mut capture, items, composition, post, tag);
        }
        self.capture = Some(capture);
        done
    }

    /// Draws a frame into `capture` and starts copying it into a free slot.
    fn draw_into(
        &mut self,
        capture: &mut Capture,
        items: &[Item<'_>],
        composition: (u32, u32),
        post: &Post,
        tag: u64,
    ) {
        let size = capture.size;
        (self.config.width, self.config.height) = size;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let staged = self.stage(items, composition, &[], &[], post, &mut encoder);
        self.draw_composition(
            &mut encoder,
            &staged.steps,
            staged.program.clone(),
            post,
            composition,
        );
        self.present_pass(&mut encoder, &capture.view, items, staged.result);
        let Some(slot) = capture.slots.iter_mut().find(|slot| slot.tag.is_none()) else {
            return;
        };
        encoder.copy_texture_to_buffer(
            capture.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &slot.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row(size.0)),
                    rows_per_image: Some(size.1),
                },
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        slot.state.store(PENDING, Ordering::Release);
        slot.tag = Some(tag);
        let state = Arc::clone(&slot.state);
        slot.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                state.store(
                    if result.is_ok() { MAPPED } else { FAILED },
                    Ordering::Release,
                );
            });
    }

    /// Waits for the frames still being read and answers them, oldest first. It blocks until the
    /// GPU is done, so call it once, when the capture ends.
    pub fn capture_finish(&mut self) -> Vec<Captured> {
        match self.capture.as_mut() {
            Some(capture) => finish(&self.device, capture),
            None => Vec::new(),
        }
    }

    /// Whether this tag is still in a readback slot.
    pub fn capture_pending(&self, tag: u64) -> bool {
        self.capture
            .as_ref()
            .is_some_and(|capture| capture.slots.iter().any(|slot| slot.tag == Some(tag)))
    }

    /// Starts a new sequence without carrying feedback from the previous composition.
    pub fn forget_capture_history(&mut self) {
        if let Some(compose) = &mut self.compose {
            compose.forget();
        }
    }
}

fn finish(device: &wgpu::Device, capture: &mut Capture) -> Vec<Captured> {
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    capture.harvest()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_should_pad_to_256_bytes() {
        assert_eq!(padded_row(64), 256);
        assert_eq!(padded_row(65), 512);
        assert_eq!(padded_row(1920), 7680);
        assert_eq!(padded_row(1), 256);
    }

    #[test]
    fn unpad_should_drop_the_padding_of_each_row() {
        // 3 pixels wide: 12 bytes of picture in rows of 256.
        let mut padded = vec![0u8; 256 * 2];
        padded[..12].copy_from_slice(&[1; 12]);
        padded[256..268].copy_from_slice(&[2; 12]);
        let out = unpad(&padded, 3, 2);
        assert_eq!(out.len(), 24);
        assert_eq!(&out[..12], &[1; 12]);
        assert_eq!(&out[12..], &[2; 12]);
    }

    /// BC1 pictures (as the GPU takes them, or decoded when it cannot) are opaque: a block whose
    /// every texel is the "transparent black" of the three-colour form draws black over white,
    /// and a red block draws red.
    #[test]
    fn a_bc1_picture_should_draw_opaque() {
        let Ok(mut screen) = Screen::offscreen() else {
            eprintln!("no graphics adapter: capture test skipped");
            return;
        };
        let white = [255u8; 16 * 4];
        // colour0 <= colour1, every texel index 3.
        let clear: [u8; 8] = [0, 0, 1, 0, 255, 255, 255, 255];
        // colour0 = pure red > colour1, every texel index 0.
        let red: [u8; 8] = [0x00, 0xF8, 0, 0, 0, 0, 0, 0];
        let picture = |id, pixels, place| crate::Picture {
            id,
            width: 4,
            height: 4,
            pixels,
            place,
            opacity: 1.0,
            blend: crate::Blend::Alpha,
            mixer: None,
            effects: Default::default(),
            graph: None,
            graph_effects: None,
            projection: None,
            nearest: false,
        };
        let items = [
            Item::Picture(picture(
                1,
                crate::Pixels::Rgba(&white),
                [0.0, 0.0, 1.0, 1.0],
            )),
            Item::Picture(picture(2, crate::Pixels::Bc1(&clear), [0.0, 0.0, 0.5, 1.0])),
            Item::Picture(picture(3, crate::Pixels::Bc1(&red), [0.5, 0.0, 0.5, 1.0])),
        ];
        let mut frames = screen.capture(&items, (60, 34), &Post::default(), 1);
        frames.extend(screen.capture_finish());
        let frame = frames.first().expect("the frame arrives");
        let at = |x: usize| &frame.rgba[(17 * 60 + x) * 4..][..4];
        assert_eq!(at(15), [0, 0, 0, 255], "clear block is opaque black");
        assert_eq!(at(45), [255, 0, 0, 255], "red block");
    }

    #[test]
    fn a_rotated_and_cropped_clip_should_follow_its_layer_on_cpu_and_gpu() {
        use xhape_project::vj::Transform;
        let size = (8, 4);
        let full = [0.0, 0.0, 1.0, 1.0];
        let clip = Transform {
            rotation: 90.0,
            ..Default::default()
        };
        let layer = Transform {
            scale_x: 0.5,
            position: [0.25, 0.0],
            ..Default::default()
        };
        let projection = crate::Projection::new(full, clip, layer, [0.0, 0.0, 0.5, 0.0], size);
        assert!(projection.is_some());
        let picture = crate::Picture {
            id: 1,
            width: 1,
            height: 1,
            pixels: crate::Pixels::Rgba(&[255, 0, 0, 255]),
            place: full,
            projection,
            opacity: 1.0,
            blend: crate::Blend::Alpha,
            mixer: None,
            effects: Default::default(),
            graph: None,
            graph_effects: None,
            nearest: false,
        };
        let cpu = crate::composite(&[picture], size.0, size.1);
        let red_pixels = |rgba: &[u8]| {
            rgba.as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter_map(|(at, pixel)| (pixel[0] == 255).then_some(at))
                .collect::<Vec<_>>()
        };
        assert_eq!(red_pixels(&cpu), [5, 6, 13, 14]);
        let Ok(mut screen) = Screen::offscreen() else {
            eprintln!("no graphics adapter: GPU part skipped");
            return;
        };
        let mut frames = screen.capture(&[Item::Picture(picture)], size, &Post::default(), 1);
        frames.extend(screen.capture_finish());
        assert_eq!(red_pixels(&frames[0].rgba), red_pixels(&cpu));
    }

    /// BC3 pictures keep their alpha: a red block with alpha 0 leaves the white below, and one with
    /// alpha 128 lets it through, half way.
    #[test]
    fn a_bc3_picture_should_keep_its_alpha() {
        let Ok(mut screen) = Screen::offscreen() else {
            eprintln!("no graphics adapter: capture test skipped");
            return;
        };
        let white = [255u8; 16 * 4];
        // Both alpha end points the same, every texel index 0; colour0 = pure red, index 0.
        let block = |alpha: u8| -> [u8; 16] {
            [alpha, alpha, 0, 0, 0, 0, 0, 0, 0x00, 0xF8, 0, 0, 0, 0, 0, 0]
        };
        let (clear, half) = (block(0), block(128));
        let picture = |id, pixels, place| crate::Picture {
            id,
            width: 4,
            height: 4,
            pixels,
            place,
            opacity: 1.0,
            blend: crate::Blend::Alpha,
            mixer: None,
            effects: Default::default(),
            graph: None,
            graph_effects: None,
            projection: None,
            nearest: false,
        };
        let items = [
            Item::Picture(picture(
                1,
                crate::Pixels::Rgba(&white),
                [0.0, 0.0, 1.0, 1.0],
            )),
            Item::Picture(picture(2, crate::Pixels::Bc3(&clear), [0.0, 0.0, 0.5, 1.0])),
            Item::Picture(picture(3, crate::Pixels::Bc3(&half), [0.5, 0.0, 0.5, 1.0])),
        ];
        let mut frames = screen.capture(&items, (60, 34), &Post::default(), 1);
        frames.extend(screen.capture_finish());
        let frame = frames.first().expect("the frame arrives");
        let at = |x: usize| &frame.rgba[(17 * 60 + x) * 4..][..4];
        assert_eq!(at(15), [255, 255, 255, 255], "alpha 0 shows what is below");
        let mixed = at(45);
        assert_eq!(mixed[0], 255, "red over white stays full red");
        assert!(
            (60..200).contains(&mixed[1]) && mixed[1] == mixed[2],
            "alpha 128 is a mix: {mixed:?}"
        );
    }

    /// NV12 and P010 pictures are converted on the GPU (P010 only where it takes 16-bit textures):
    /// what it draws matches the CPU's conversion of the same planes.
    #[test]
    fn a_yuv_picture_should_draw_as_the_cpu_converts_it() {
        let Ok(mut screen) = Screen::offscreen() else {
            eprintln!("no graphics adapter: capture test skipped");
            return;
        };
        use xhape_core::{Yuv420, YuvMatrix, YuvRange};
        let (width, height) = (6u32, 4u32);
        for (id, (wide, matrix, range)) in [
            (false, YuvMatrix::Bt709, YuvRange::Limited),
            (false, YuvMatrix::Bt601, YuvRange::Full),
            (true, YuvMatrix::Bt2020, YuvRange::Limited),
        ]
        .into_iter()
        .enumerate()
        {
            let format = Yuv420 {
                wide,
                matrix,
                range,
            };
            // A gradient of luma and of chroma, so interpolation shows, and a flat block of it.
            let len = xhape_core::yuv420_len(
                width,
                height,
                Yuv420 {
                    wide: false,
                    ..format
                },
            );
            let values: Vec<u8> = (0..len)
                .map(|i| {
                    if i < (width * height) as usize {
                        (40 + i * 37 % 200) as u8
                    } else if i < len - 4 {
                        (60 + (i - (width * height) as usize) * 17) as u8
                    } else {
                        128
                    }
                })
                .collect();
            let data: Vec<u8> = if wide {
                values.iter().flat_map(|v| [0, *v]).collect()
            } else {
                values
            };
            let pixels = crate::Pixels::Yuv(&data, format);
            let items = [Item::Picture(crate::Picture {
                id: id as u64 + 1,
                width,
                height,
                pixels,
                place: [0.0, 0.0, 1.0, 1.0],
                opacity: 1.0,
                blend: crate::Blend::Alpha,
                mixer: None,
                effects: Default::default(),
                graph: None,
                graph_effects: None,
                projection: None,
                nearest: true,
            })];
            let mut frames = screen.capture(&items, (width, height), &Post::default(), 1);
            frames.extend(screen.capture_finish());
            assert!(screen.errors().lock().unwrap().is_none());
            assert!(screen.yuv.is_some(), "the GPU converted it");
            let frame = frames.first().expect("the frame arrives");
            let cpu = pixels.rgba(width, height);
            assert_eq!(frame.rgba.len(), cpu.len());
            for (i, (gpu, cpu)) in frame.rgba.iter().zip(cpu.iter()).enumerate() {
                assert!(
                    gpu.abs_diff(*cpu) <= 2,
                    "{format:?} byte {i}: GPU {gpu}, CPU {cpu}"
                );
            }
        }
    }

    /// A solid red picture drawn offscreen comes back red, with the size asked for; skipped when
    /// the machine has no graphics adapter.
    #[test]
    fn a_captured_frame_should_hold_what_was_drawn() {
        let Ok(mut screen) = Screen::offscreen() else {
            eprintln!("no graphics adapter: capture test skipped");
            return;
        };
        let rgba = [255u8, 0, 0, 255].repeat(16);
        let picture = crate::Picture {
            id: 1,
            width: 4,
            height: 4,
            pixels: crate::Pixels::Rgba(&rgba),
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: crate::Blend::Alpha,
            mixer: None,
            effects: Default::default(),
            graph: None,
            graph_effects: None,
            projection: None,
            nearest: false,
        };
        let items = [Item::Picture(picture)];
        let mut frames = screen.capture(&items, (60, 34), &Post::default(), 7);
        frames.extend(screen.capture_finish());
        let frame = frames.first().expect("the frame arrives");
        assert_eq!((frame.tag, frame.width, frame.height), (7, 60, 34));
        assert!(!screen.capture_pending(7));
        assert_eq!(frame.rgba.len(), 60 * 34 * 4);
        let middle = &frame.rgba[(17 * 60 + 30) * 4..][..4];
        assert!(
            middle[0] > 250 && middle[1] < 5 && middle[2] < 5,
            "{middle:?}"
        );

        let picture = crate::Picture {
            place: [0.5, 0.0, 0.5, 1.0],
            ..picture
        };
        let items = [Item::Group(crate::Group {
            graph_effects: None,
            pictures: vec![picture],
            opacity: 1.0,
            blend: crate::Blend::Alpha,
            mixer: None,
            transition: None,
            effects: Default::default(),
        })];
        let mut frames = screen.capture(&items, (60, 34), &Post::default(), 8);
        frames.extend(screen.capture_finish());
        let frame = frames.first().expect("the group frame arrives");
        assert_eq!(frame.tag, 8);
        let cpu = crate::composite_items(
            &items,
            60,
            34,
            &Post::default(),
            &mut crate::History::default(),
        );
        for x in [15, 45] {
            let at = (17 * 60 + x) * 4;
            assert!(
                cpu[at..at + 4]
                    .iter()
                    .zip(&frame.rgba[at..at + 4])
                    .all(|(cpu, gpu)| cpu.abs_diff(*gpu) <= 2),
                "GPU and CPU disagree inside a group at x={x}"
            );
        }
    }

    #[test]
    fn a_routed_layer_uses_source_pixels_and_masks_them_before_compositing() {
        let red = [255, 0, 0, 255].repeat(4);
        let white = [255, 255, 255, 128].repeat(4);
        let source = crate::Picture {
            id: 1,
            width: 2,
            height: 2,
            pixels: crate::Pixels::Rgba(&red),
            place: [0.0, 0.0, 1.0, 1.0],
            opacity: 1.0,
            blend: crate::Blend::Alpha,
            mixer: None,
            effects: Default::default(),
            graph: None,
            graph_effects: None,
            projection: None,
            nearest: false,
        };
        let route = |index, pictures, mask| Item::Route {
            index,
            pictures,
            mask,
            opacity: 1.0,
            transition: None,
        };
        let input = |index| crate::Picture {
            pixels: crate::Pixels::Routed(index),
            ..source
        };
        let mut items = vec![route(0, vec![source], None)];
        // Fill the first uniform bank before staging the mask to exercise both banks.
        items.extend((1..crate::EFFECTS_BANK_LEN).map(|id| {
            Item::Picture(crate::Picture {
                id: id as u64 + 2,
                opacity: 0.0,
                ..source
            })
        }));
        let mask_index = xhape_project::vj::MAX_LAYERS - 1;
        items.extend([
            route(
                mask_index,
                vec![crate::Picture {
                    id: 2,
                    place: [0.0, 0.0, 0.5, 1.0],
                    pixels: crate::Pixels::Rgba(&white),
                    ..source
                }],
                None,
            ),
            route(2, vec![input(0)], Some(mask_index)),
            Item::Picture(input(2)),
        ]);
        let size = (8, 4);
        let post = Post::default();
        let cpu = crate::composite_items(
            &items,
            size.0,
            size.1,
            &post,
            &mut crate::History::default(),
        );
        assert_eq!(&cpu[..4], &[128, 0, 0, 255]);
        assert_eq!(&cpu[28..32], &[0, 0, 0, 255]);
        let Ok(mut screen) = Screen::offscreen() else {
            eprintln!("no graphics adapter: GPU routing test skipped");
            return;
        };
        let mut frames = screen.capture(&items, size, &post, 1);
        assert_eq!(screen.routes.iter().flatten().count(), 3);
        frames.extend(screen.capture_finish());
        assert!(screen.errors().lock().unwrap().is_none());
        let frame = frames.first().expect("the routed frame arrives");
        for at in [0, 28] {
            assert!(
                cpu[at..at + 4]
                    .iter()
                    .zip(&frame.rgba[at..at + 4])
                    .all(|(cpu, gpu)| cpu.abs_diff(*gpu) <= 2),
                "GPU and CPU disagree on routed pixel {at}: {:?} vs {:?}",
                &frame.rgba[at..at + 4],
                &cpu[at..at + 4]
            );
        }
    }
}
