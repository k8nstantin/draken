//! A canvas on the real graphics chip whose picture can be read back.

use std::time::Duration;

use draken::error::Error;
use draken::frame::{Canvas, Frame};
use draken::gpu::painter::Painter;
use draken::store::Upload;

/// The picture of the last frame: four bytes a pixel, colours already times alpha.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub bytes: Vec<u8>,
}

impl Picture {
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let start = (y * self.width + x) * 4;
        self.bytes[start..start + 4].try_into().unwrap()
    }
}

/// The real graphics chip, painting into a picture instead of a window.
pub struct Chip {
    device: wgpu::Device,
    queue: wgpu::Queue,
    painter: Painter,
    target: wgpu::Texture,
    size: [u32; 2],
}

impl Chip {
    pub fn new(size: [u32; 2]) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let mut painter = Painter::new(
            device.clone(),
            queue.clone(),
            wgpu::TextureFormat::Rgba8Unorm,
        );
        painter.resize(size[0], size[1]);
        let target = Self::target(&device, size);
        Self {
            device,
            queue,
            painter,
            target,
            size,
        }
    }

    fn target(device: &wgpu::Device, [width, height]: [u32; 2]) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Waits until the chip has done everything it was given.
    pub fn wait(&self) {
        let limit = Some(Duration::from_secs(20)); // constant: far above any frame
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: limit,
            })
            .unwrap();
    }

    pub fn read(&self) -> Picture {
        let [width, height] = self.size;
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, Result::unwrap);
        self.wait();
        let mapped = buffer.get_mapped_range(..).unwrap();
        let bytes = mapped
            .chunks(row as usize)
            .flat_map(|line| &line[..width as usize * 4])
            .copied()
            .collect();
        Picture {
            width: width as usize,
            height: height as usize,
            bytes,
        }
    }
}

impl Canvas for Chip {
    fn resize(&mut self, width: u32, height: u32) {
        self.size = [width, height];
        self.target = Self::target(&self.device, self.size);
        self.painter.resize(width, height);
    }

    fn begin(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn keep(&mut self, uploads: &[Upload]) {
        self.painter.keep(uploads);
    }

    fn show(&mut self, frame: &Frame) -> Result<(), Error> {
        self.painter.paint(
            frame,
            &self
                .target
                .create_view(&wgpu::TextureViewDescriptor::default()),
        );
        Ok(())
    }
}
