//! What the graphics chip is told once: the shaders, and how their inputs are laid out.

use std::panic::resume_unwind;
use std::thread::{self, ScopedJoinHandle};

use crate::frame::Quad;

/// What the pictures in between are made of.
pub(super) const INNER: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// What the picture of the halos is made of: how dark it is, and nothing else.
pub(super) const HALOS: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// The pipelines that draw quads: one for each `Tool`, and one for the halos on their way into their picture.
pub(super) struct Tools {
    pub(super) plain: wgpu::RenderPipeline,
    pub(super) letter: wgpu::RenderPipeline,
    pub(super) picture: wgpu::RenderPipeline,
    pub(super) shade: wgpu::RenderPipeline,
    pub(super) halo: wgpu::RenderPipeline,
}

/// The pipelines that work on the picture as a whole.
pub(super) struct Whole {
    pub(super) bright: wgpu::RenderPipeline,
    pub(super) across: wgpu::RenderPipeline,
    pub(super) down: wgpu::RenderPipeline,
    pub(super) last: wgpu::RenderPipeline,
}

/// How many sets of numbers a buffer holds.
#[derive(Debug, Clone, Copy)]
pub(super) enum Held {
    One,
    OneForEachLayer,
}

pub(super) const fn uniform(
    binding: u32,
    visibility: wgpu::ShaderStages,
    held: Held,
) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: matches!(held, Held::OneForEachLayer),
        min_binding_size: None,
    };
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

pub(super) const fn sheet(
    binding: u32,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

pub(super) const fn sampler(binding: u32) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

/// Everything a pipeline here differs in from the next.
struct Kind<'a> {
    module: &'a wgpu::ShaderModule,
    vertex: &'a str,
    fragment: &'a str,
    layouts: &'a [Option<&'a wgpu::BindGroupLayout>],
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    topology: wgpu::PrimitiveTopology,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
}

fn pipeline(device: &wgpu::Device, kind: &Kind<'_>) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(kind.fragment),
        bind_group_layouts: kind.layouts,
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(kind.fragment),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: kind.module,
            entry_point: Some(kind.vertex),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: kind.buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: kind.topology,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: kind.module,
            entry_point: Some(kind.fragment),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: kind.format,
                blend: kind.blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// What a thread made. The pipelines are made side by side: the Mac compiles each at the first start of a new build,
/// which took 1.0 to 1.7 s until the first picture one after the other, and takes 0.2 to 0.6 s together.
fn joined<T>(made: ScopedJoinHandle<'_, T>) -> T {
    made.join().unwrap_or_else(|panic| resume_unwind(panic))
}

fn shader(device: &wgpu::Device, text: &'static str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(text.into()),
    })
}

impl Tools {
    pub(super) fn new(
        device: &wgpu::Device,
        layer: &wgpu::BindGroupLayout,
        sheets: &wgpu::BindGroupLayout,
        halos: &wgpu::BindGroupLayout,
    ) -> Self {
        let module = shader(device, include_str!("../shaders/scene.wgsl"));
        let quad = wgpu::VertexBufferLayout {
            array_stride: size_of::<Quad>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Uint16x4, 2 => Unorm8x4, 3 => Uint32],
        };
        let made = |fragment, layouts, format| {
            pipeline(
                device,
                &Kind {
                    module: &module,
                    vertex: "corner",
                    fragment,
                    layouts,
                    buffers: &[Some(quad.clone())],
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                },
            )
        };
        let two = [Some(layer), Some(sheets)];
        let three = [Some(layer), Some(sheets), Some(halos)];
        thread::scope(|scope| {
            let plain = scope.spawn(|| made("plain_ink", &two, INNER));
            let letter = scope.spawn(|| made("letter", &two, INNER));
            let picture = scope.spawn(|| made("picture", &two, INNER));
            let shade = scope.spawn(|| made("shade", &three, INNER));
            Self {
                halo: made("halo", &two, HALOS),
                plain: joined(plain),
                letter: joined(letter),
                picture: joined(picture),
                shade: joined(shade),
            }
        })
    }
}

pub(super) fn whole_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> Whole {
    let module = shader(device, include_str!("../shaders/finish.wgsl"));
    let made = |fragment, format| {
        pipeline(
            device,
            &Kind {
                module: &module,
                vertex: "whole",
                fragment,
                layouts: &[Some(layout)],
                buffers: &[],
                topology: wgpu::PrimitiveTopology::TriangleList,
                format,
                blend: None,
            },
        )
    };
    thread::scope(|scope| {
        let bright = scope.spawn(|| made("bright", INNER));
        let across = scope.spawn(|| made("blur_across", INNER));
        let down = scope.spawn(|| made("blur_down", INNER));
        Whole {
            last: made("last", format),
            bright: joined(bright),
            across: joined(across),
            down: joined(down),
        }
    })
}
