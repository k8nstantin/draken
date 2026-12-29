//! Turns a frame into a picture: first the scene, then its glow, then what is done to the whole.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use super::picture::{canvas, painting};
use super::pipelines::{Held, INNER, Whole, sampler, sheet, uniform, whole_pipelines};
use super::scene::Scene;
use crate::frame::{Finish, Frame};
use crate::store::Upload;

/// The glow is worked out at this part of the size. constant: a glow has no detail to lose.
const GLOW_PART: u32 = 4;
/// How often the glow is spread. constant: the look of the glow.
const GLOW_ROUNDS: usize = 2;

/// `Finish` in shaders/finish.wgsl.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct FinishData {
    window: [f32; 2],
    glow: f32,
    tube: f32,
    bulge: f32,
    glitch: f32,
    glitch_seed: f32,
    scale: f32,
    gaps: f32,
    /// The chip takes four numbers at a time.
    rest: [f32; 3],
}

/// The pictures in between, as large as the window needs them.
struct Inner {
    size: [u32; 2],
    scene: wgpu::TextureView,
    /// The light of the scene, from which the glow is made: as large, and there only while there is a glow.
    light: Option<wgpu::TextureView>,
    glow: [wgpu::TextureView; 2],
}

/// Paints frames onto a picture.
pub struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    scene: Scene,
    whole: Whole,
    whole_layout: wgpu::BindGroupLayout,
    smooth: wgpu::Sampler,
    inner: Inner,
}

impl Inner {
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let small = size.map(|side| side.div_ceil(GLOW_PART));
        Self {
            size,
            scene: canvas(device, size, INNER),
            light: None,
            glow: [canvas(device, small, INNER), canvas(device, small, INNER)],
        }
    }
}

impl Painter {
    /// Makes the pipelines. They are compiled here, so it is done once at the start.
    #[must_use]
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let pixels = wgpu::ShaderStages::FRAGMENT;
        let whole_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("whole"),
            entries: &[
                uniform(0, pixels, Held::One),
                sheet(1, pixels),
                sheet(2, pixels),
                sampler(3),
            ],
        });
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            scene: Scene::new(&device, &smooth),
            whole: whole_pipelines(&device, &whole_layout, format),
            inner: Inner::new(&device, [1, 1]),
            whole_layout,
            smooth,
            device,
            queue,
        }
    }

    /// Takes the size of the picture in pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        if self.inner.size != [width, height] {
            self.inner = Inner::new(&self.device, [width, height]);
            self.scene.resize([width, height]);
        }
    }

    /// Lays letters that were drawn since the last frame on their sheets.
    pub fn keep(&self, uploads: &[Upload]) {
        self.scene.keep(&self.queue, uploads);
    }

    /// Paints a frame onto a picture of the size that was last given.
    pub fn paint(&mut self, frame: &Frame, onto: &wgpu::TextureView) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let has_light = self.inner.light.is_some();
        if has_light != (frame.finish.glow > 0.0) {
            let canvas = || canvas(&self.device, self.inner.size, INNER);
            self.inner.light = (!has_light).then(canvas);
        }
        let light = self.inner.light.as_ref();
        let onto_both = (&self.inner.scene, light);
        self.scene
            .paint(&self.device, &mut encoder, frame, onto_both);
        let finish = self.finish_group(frame.finish, &self.inner.scene, &self.inner.glow[0]);
        if let Some(light) = light {
            self.glow_passes(&mut encoder, frame.finish, light);
        }
        pass(&mut encoder, onto, &self.whole.last, &finish);
        self.queue.submit([encoder.finish()]);
    }

    fn glow_passes(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        finish: Finish,
        light: &wgpu::TextureView,
    ) {
        let [one, other] = &self.inner.glow;
        // What is not read still has to be bound, and may not be what is painted on: the scene stands in.
        let scene = &self.inner.scene;
        pass(
            encoder,
            one,
            &self.whole.bright,
            &self.finish_group(finish, light, scene),
        );
        for _ in 0..GLOW_ROUNDS {
            pass(
                encoder,
                other,
                &self.whole.across,
                &self.finish_group(finish, one, scene),
            );
            pass(
                encoder,
                one,
                &self.whole.down,
                &self.finish_group(finish, other, scene),
            );
        }
    }

    fn finish_group(
        &self,
        finish: Finish,
        from: &wgpu::TextureView,
        glow: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let data = FinishData {
            window: self.inner.size.map(|side| side as f32),
            glow: finish.glow,
            tube: finish.tube,
            bulge: finish.bulge,
            glitch: finish.glitch,
            glitch_seed: finish.glitch_seed,
            scale: finish.scale.max(0.5),
            gaps: finish.gaps,
            rest: [0.0; 3],
        };
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("finish"),
                contents: bytemuck::bytes_of(&data),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("finish"),
            layout: &self.whole_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(from),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(glow),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.smooth),
                },
            ],
        })
    }
}

/// One pass over the whole of a picture.
fn pass(
    encoder: &mut wgpu::CommandEncoder,
    onto: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
) {
    let mut pass = painting(encoder, onto, None);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}
