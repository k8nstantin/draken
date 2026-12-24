//! The window as something frames are shown on: it is set up again whenever the system takes it away.

use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use tracing::{info, warn};

use super::painter::Painter;
use crate::error::Error;
use crate::frame::{Canvas, Frame};
use crate::store::Upload;

/// Makes the surface of the window: again when the old one was lost.
pub type MakeSurface =
    Box<dyn Fn(&wgpu::Instance) -> Result<wgpu::Surface<'static>, wgpu::CreateSurfaceError>>;

/// The window as a canvas.
pub struct WindowCanvas {
    make: MakeSurface,
    size: [u32; 2],
    ready: Option<Ready>,
}

struct Ready {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    painter: Painter,
    /// What went wrong on the chip since it was last asked.
    faults: Receiver<Fault>,
}

/// Something the graphics chip reported on its own.
#[derive(Debug)]
struct Fault(String);

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Fault {}

/// Remembers the first faults; what comes while the queue is full says nothing new.
fn tell(faults: &SyncSender<Fault>, what: String) {
    if faults.try_send(Fault(what)).is_err() {
        warn!(
            next = "the picture is set up again",
            "graphics fault while an earlier one waits"
        );
    }
}

impl WindowCanvas {
    /// A canvas for a window of this size in pixels. The chip is asked for at the first frame.
    #[must_use]
    pub const fn new(make: MakeSurface, size: [u32; 2]) -> Self {
        Self {
            make,
            size,
            ready: None,
        }
    }

    fn set_up(&self) -> Result<Ready, Error> {
        let failed = |doing| move |cause| Error::Picture { doing, cause };
        let mut wanted = wgpu::InstanceDescriptor::new_without_display_handle();
        wanted.backends = wgpu::Backends::METAL;
        // A check for a kind of drawing that is not used here; its programs would be compiled at every start.
        wanted
            .flags
            .remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
        let instance = wgpu::Instance::new(wanted);
        let surface =
            (self.make)(&instance).map_err(|cause| failed("making the surface")(cause.into()))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|cause| failed("finding the graphics chip")(cause.into()))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .map_err(|cause| failed("opening the graphics chip")(cause.into()))?;
        let (sender, faults) = sync_channel(4); // constant: the first fault is enough to set up again
        let lost = sender.clone();
        device.on_uncaptured_error(std::sync::Arc::new(move |error| {
            tell(&sender, error.to_string())
        }));
        device.set_device_lost_callback(move |_, why| tell(&lost, why));
        let config = configuration(&surface, &adapter, self.size);
        surface.configure(&device, &config);
        let mut painter = Painter::new(device.clone(), queue.clone(), config.format);
        painter.resize(config.width, config.height);
        info!(chip = %adapter.get_info().name, alpha = ?config.alpha_mode, format = ?config.format, "graphics ready");
        Ok(Ready {
            surface,
            config,
            device,
            queue,
            painter,
            faults,
        })
    }
}

fn configuration(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
    [width, height]: [u32; 2],
) -> wgpu::SurfaceConfiguration {
    let can = surface.get_capabilities(adapter);
    // Letters are mixed with their background as the Mac does it: on the values as they are, not on light.
    let wanted = wgpu::TextureFormat::Bgra8Unorm;
    let first = can.formats.first().copied().unwrap_or(wanted);
    let format = if can.formats.contains(&wanted) {
        wanted
    } else {
        first
    };
    let clear = can
        .alpha_modes
        .contains(&wgpu::CompositeAlphaMode::PreMultiplied);
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: width.max(1),
        height: height.max(1),
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 2, // constant: what Metal needs to neither wait nor lag
        alpha_mode: if clear {
            wgpu::CompositeAlphaMode::PreMultiplied
        } else {
            wgpu::CompositeAlphaMode::Auto
        },
        view_formats: Vec::new(),
    }
}

impl Ready {
    fn show(&mut self, frame: &Frame) -> Result<(), Error> {
        let not_ready = |said| Err(Error::PictureNotReady { said });
        let mut picture = self.surface.get_current_texture();
        if matches!(
            picture,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Suboptimal(_)
        ) {
            drop(picture);
            self.surface.configure(&self.device, &self.config);
            picture = self.surface.get_current_texture();
        }
        let picture = match picture {
            wgpu::CurrentSurfaceTexture::Success(picture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(picture) => picture,
            wgpu::CurrentSurfaceTexture::Timeout => return not_ready("it took too long"),
            wgpu::CurrentSurfaceTexture::Occluded => return not_ready("it is covered"),
            wgpu::CurrentSurfaceTexture::Outdated => return not_ready("it changed"),
            wgpu::CurrentSurfaceTexture::Lost => {
                return Err(Error::Picture {
                    doing: "asking for a picture",
                    cause: Box::new(Fault("it was lost".to_owned())),
                });
            }
            wgpu::CurrentSurfaceTexture::Validation => return not_ready("it was refused"),
        };
        self.painter.paint(
            frame,
            &picture
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default()),
        );
        self.queue.present(picture);
        match self.faults.try_recv() {
            Ok(fault) => Err(Error::Picture {
                doing: "painting",
                cause: Box::new(fault),
            }),
            Err(_) => Ok(()),
        }
    }
}

impl Canvas for WindowCanvas {
    fn resize(&mut self, width: u32, height: u32) {
        self.size = [width.max(1), height.max(1)];
        if let Some(ready) = &mut self.ready {
            [ready.config.width, ready.config.height] = self.size;
            ready.surface.configure(&ready.device, &ready.config);
            ready
                .painter
                .resize(ready.config.width, ready.config.height);
        }
    }

    fn begin(&mut self) -> Result<(), Error> {
        if self.ready.is_none() {
            self.ready = Some(self.set_up()?);
        }
        Ok(())
    }

    fn keep(&mut self, uploads: &[Upload]) {
        if let Some(ready) = &self.ready {
            ready.painter.keep(uploads);
        }
    }

    fn show(&mut self, frame: &Frame) -> Result<(), Error> {
        let Some(ready) = &mut self.ready else {
            return Err(Error::PictureNotReady {
                said: "it is not set up",
            });
        };
        let shown = ready.show(frame);
        if matches!(shown, Err(Error::Picture { .. })) {
            // The chip or the surface is gone: the next frame sets everything up again.
            self.ready = None;
        }
        shown
    }
}
