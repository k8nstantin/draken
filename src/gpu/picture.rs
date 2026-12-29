//! Pictures that the graphics chip keeps, and passes over them.

/// Makes an empty picture.
pub(super) fn picture(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The whole of a picture.
pub(super) fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A picture to paint on, which is clear at first.
pub(super) fn canvas(
    device: &wgpu::Device,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    view(&picture(device, size, format, usage))
}

/// Starts to paint on a picture, and on that of its light when there is one; what was on them is gone.
pub(super) fn painting<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    onto: &wgpu::TextureView,
    light: Option<&wgpu::TextureView>,
) -> wgpu::RenderPass<'a> {
    let clear = |view| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })
    };
    let all: Vec<_> = [Some(onto), light]
        .into_iter()
        .flatten()
        .map(clear)
        .collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &all,
        ..Default::default()
    })
}
