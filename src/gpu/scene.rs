//! Paints the scene: the halos of each layer small, then the layers over each other.

use bytemuck::{Pod, Zeroable};
use wgpu::util::{DeviceExt, StagingBelt};

use super::picture::{canvas, painting, picture, view};
use super::pipelines::{HALOS, Held, Kit, sampler, sheet, uniform};
use crate::frame::{Frame, Layer, Quad, Tool};
use crate::store::{COLOURED_SIDE, PLAIN_SIDE, Upload};

/// The halos are painted at this part of the size. constant: half is enough for something so soft.
const HALO_PART: u32 = 2;

/// `Layer` in shaders/scene.wgsl.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct LayerData {
    window: [f32; 2],
    at: [f32; 2],
    cell: [f32; 2],
    scale: f32,
    background: f32,
    letters: f32,
    presence: f32,
    cursor_floor: f32,
    melt: f32,
    tilt: [f32; 4],
    middle: [f32; 2],
    /// The chip takes four numbers at a time.
    rest: [f32; 2],
}

/// How much the belt that carries quads to the chip holds at once. It is used again and again: a new buffer for each
/// frame took 1.7 ms of it. constant: both kinds of quads of three terminals of 298 x 82 cells fit.
const BELT_BYTES: u64 = 8 << 20;

/// The two sheets of letters.
struct Sheets {
    plain: wgpu::Texture,
    coloured: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// Quads on the graphics chip.
struct Quads(wgpu::Buffer);

/// The halos of one layer.
struct Halos {
    onto: wgpu::TextureView,
    group: wgpu::BindGroup,
}

/// Everything the scene is painted with.
pub(super) struct Scene {
    size: [u32; 2],
    kit: Kit,
    layer_layout: wgpu::BindGroupLayout,
    halos_layout: wgpu::BindGroupLayout,
    sheets: Sheets,
    belt: StagingBelt,
    quads: Quads,
    halo_quads: Quads,
    /// One for each layer so far.
    halos: Vec<Halos>,
}

impl Sheets {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, smooth: &wgpu::Sampler) -> Self {
        let made =
            |side, format| picture(device, [side, side], format, wgpu::TextureUsages::COPY_DST);
        let plain = made(PLAIN_SIDE, wgpu::TextureFormat::R8Unorm);
        let coloured = made(COLOURED_SIDE, wgpu::TextureFormat::Rgba8Unorm);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sheets"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view(&plain)),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(&coloured)),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(smooth),
                },
            ],
        });
        Self {
            plain,
            coloured,
            group,
        }
    }
}

impl Quads {
    fn new(device: &wgpu::Device, size: u64) -> Self {
        Self(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quads"),
            size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }))
    }

    fn take(
        &mut self,
        device: &wgpu::Device,
        belt: &mut StagingBelt,
        encoder: &mut wgpu::CommandEncoder,
        quads: &[Quad],
    ) {
        let bytes: &[u8] = bytemuck::cast_slice(quads);
        let size = bytes.len() as u64;
        if size > self.0.size() {
            *self = Self::new(device, size.next_power_of_two());
        }
        if let Some(size) = wgpu::BufferSize::new(size) {
            belt.write_buffer(encoder, &self.0, 0, size)
                .copy_from_slice(bytes);
        }
    }
}

/// The numbers of every layer on the graphics chip, and where each one's begin.
struct Layers {
    group: wgpu::BindGroup,
    step: u32,
}

impl Layers {
    /// Lets a pass draw the quads of this layer.
    fn use_for(&self, pass: &mut wgpu::RenderPass<'_>, index: u32) {
        pass.set_bind_group(0, &self.group, &[index * self.step]);
    }
}

impl Scene {
    pub(super) fn new(device: &wgpu::Device, smooth: &wgpu::Sampler) -> Self {
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries,
            })
        };
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layer_layout = layout(&[uniform(0, both, Held::OneForEachLayer)]);
        let sheets_layout = layout(&[sheet(0, both), sheet(1, both), sampler(2)]);
        let halos_layout = layout(&[sheet(0, wgpu::ShaderStages::FRAGMENT)]);
        let few = 65_536; // constant: it grows with the first frame that needs more
        Self {
            size: [1, 1],
            kit: Kit::new(device, &layer_layout, &sheets_layout, &halos_layout),
            sheets: Sheets::new(device, &sheets_layout, smooth),
            layer_layout,
            halos_layout,
            belt: StagingBelt::new(device.clone(), BELT_BYTES),
            quads: Quads::new(device, few),
            halo_quads: Quads::new(device, few),
            halos: Vec::new(),
        }
    }

    /// Takes the size of the picture in pixels.
    pub(super) fn resize(&mut self, size: [u32; 2]) {
        self.size = size;
        self.halos.clear();
    }

    /// Lays letters that were drawn since the last frame on their sheets.
    pub(super) fn keep(&self, queue: &wgpu::Queue, uploads: &[Upload]) {
        for upload in uploads {
            let [x, y, width, height] = upload.piece.map(u32::from);
            let (sheet, bytes) = if upload.coloured {
                (&self.sheets.coloured, 4)
            } else {
                (&self.sheets.plain, 1)
            };
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: sheet,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &upload.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * bytes),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// Paints the layers of a frame over each other, and their light when a picture for it is given.
    pub(super) fn paint(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
        (onto, light): (&wgpu::TextureView, Option<&wgpu::TextureView>),
    ) {
        if frame.layers.is_empty() {
            drop(painting(encoder, onto, light));
            return;
        }
        let belt = &mut self.belt;
        self.quads.take(device, belt, encoder, &frame.quads);
        self.halo_quads.take(device, belt, encoder, &frame.halos);
        belt.finish_and_recall_on_submit(encoder);
        while self.halos.len() < frame.layers.len() {
            self.halos.push(self.halos_of_a_layer(device));
        }
        let layers = self.layers(device, &frame.layers);
        for ((index, layer), halos) in (0_u32..).zip(&frame.layers).zip(&self.halos) {
            if has_shade(layer) {
                let mut pass = painting(encoder, &halos.onto, None);
                layers.use_for(&mut pass, index);
                pass.set_bind_group(1, &self.sheets.group, &[]);
                pass.set_vertex_buffer(0, self.halo_quads.0.slice(..));
                pass.set_pipeline(&self.kit.halo);
                pass.draw(0..4, layer.halos.clone());
            }
        }
        let tools = match light {
            Some(_) => &self.kit.lit,
            None => &self.kit.seen,
        };
        let mut pass = painting(encoder, onto, light);
        pass.set_bind_group(1, &self.sheets.group, &[]);
        pass.set_vertex_buffer(0, self.quads.0.slice(..));
        for ((index, layer), halos) in (0_u32..).zip(&frame.layers).zip(&self.halos) {
            layers.use_for(&mut pass, index);
            for (tool, quads) in frame.batches(layer) {
                match tool {
                    Tool::Plain => pass.set_pipeline(&tools.plain),
                    Tool::Letter => pass.set_pipeline(&tools.letter),
                    Tool::Picture => pass.set_pipeline(&tools.picture),
                    Tool::Shade if has_shade(layer) => {
                        pass.set_pipeline(&tools.shade);
                        pass.set_bind_group(2, &halos.group, &[]);
                    }
                    Tool::Shade => continue,
                }
                pass.draw(0..4, quads);
            }
        }
    }

    fn halos_of_a_layer(&self, device: &wgpu::Device) -> Halos {
        let onto = canvas(
            device,
            self.size.map(|side| side.div_ceil(HALO_PART)),
            HALOS,
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("halos"),
            layout: &self.halos_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&onto),
            }],
        });
        Halos { onto, group }
    }

    fn layers(&self, device: &wgpu::Device, layers: &[Layer]) -> Layers {
        let step = device.limits().min_uniform_buffer_offset_alignment;
        let window = self.size.map(|side| side as f32);
        let mut bytes = Vec::with_capacity(step as usize * layers.len());
        for layer in layers {
            let (tilt, middle) = layer.tilt.map_or(([0.0, 1.0, 0.0, 0.0], [0.0; 2]), |tilt| {
                let (sin, cos) = tilt.angle.sin_cos();
                ([sin, cos, tilt.deep, tilt.eye], tilt.middle)
            });
            let data = LayerData {
                window,
                at: layer.at,
                cell: layer.cell,
                scale: layer.scale,
                background: layer.background,
                letters: layer.letters,
                presence: layer.presence,
                cursor_floor: layer.cursor_floor,
                melt: layer.melt,
                tilt,
                middle,
                rest: [0.0; 2],
            };
            bytes.extend_from_slice(bytemuck::bytes_of(&data));
            bytes.resize(bytes.len().next_multiple_of(step as usize), 0);
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("layers"),
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("layers"),
            layout: &self.layer_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(size_of::<LayerData>() as u64),
                }),
            }],
        });
        Layers { group, step }
    }
}

/// Whether the halos of a layer can be seen: not on a solid background, and not behind letters that are gone.
fn has_shade(layer: &Layer) -> bool {
    !layer.halos.is_empty() && layer.letters > 0.0 && layer.background < 1.0
}
