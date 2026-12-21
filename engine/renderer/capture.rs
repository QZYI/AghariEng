use super::*;

pub(super) struct Capture {
    buffer: wgpu::Buffer,
    width: u32,
    height: u32,
    stride: u32,
    bgra: bool,
}

impl Capture {
    pub fn record(
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        v: &RenderViewport,
    ) -> Result<Self> {
        if !texture.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            bail!("surface does not support capture");
        }
        let bgra = match texture.format() {
            wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Bgra8Unorm => true,
            wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Rgba8Unorm => false,
            _ => bail!("unsupported capture format"),
        };
        let stride = (v.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("agent capture"),
            size: u64::from(stride) * u64::from(v.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut source = texture.as_image_copy();
        source.origin = wgpu::Origin3d {
            x: v.x,
            y: v.y,
            z: 0,
        };
        encoder.copy_texture_to_buffer(
            source,
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: v.width,
                height: v.height,
                depth_or_array_layers: 1,
            },
        );
        Ok(Self {
            buffer,
            width: v.width,
            height: v.height,
            stride,
            bgra,
        })
    }

    pub fn save(self, device: &wgpu::Device, name: &str) -> Result<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        device.poll(wgpu::PollType::wait_indefinitely())?;
        rx.recv()??;
        let view = self.buffer.slice(..).get_mapped_range()?;
        let mut bytes = Vec::new();
        for row in view.chunks_exact(self.stride as usize) {
            bytes.extend_from_slice(&row[..self.width as usize * 4]);
        }
        if self.bgra {
            for p in bytes.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/captures");
        std::fs::create_dir_all(&dir)?;
        image::save_buffer(
            dir.join(format!("{name}.png")),
            &bytes,
            self.width,
            self.height,
            image::ColorType::Rgba8,
        )?;
        Ok(())
    }
}
