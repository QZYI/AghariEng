use super::passes::group;
use super::*;
use crate::script::SceneEntity;
use wgpu::BindingResource as Resource;

#[derive(Clone, PartialEq)]
pub struct Layer {
    pub slot: u8,
    pub grass: Option<Arc<Vec<u8>>>,
    pub weights: Option<Arc<Vec<u8>>>,
    pub params: [[f32; 4]; 5],
}
impl Layer {
    pub fn paint(slot: u8, weights: Arc<Vec<u8>>, span: f32, grass: Option<Arc<Vec<u8>>>) -> Self {
        let mut params = [[0.; 4]; 5];
        params[0][3] = span * 0.25;
        Self {
            slot,
            grass,
            weights: Some(weights),
            params,
        }
    }
    fn projector(entity: &SceneEntity) -> Self {
        let t = entity.transform;
        let p = &entity.components.projection;
        let mut params = [[0.; 4]; 5];
        params[0][..3].copy_from_slice(&t.position);
        for i in 0..3 {
            let mut axis = [0.; 3];
            axis[i] = 1.;
            let v = crate::ui::rotate_euler(axis, t.rotation);
            params[1 + i][..3].copy_from_slice(&v);
            params[1 + i][3] = t.scale[i].abs().max(0.0001);
        }
        params[4] = [p.depth, p.distance, p.angle_fade, p.opacity];
        Self {
            slot: 255,
            grass: None,
            weights: None,
            params,
        }
    }
}
pub fn project(entities: &[SceneEntity], items: &mut Vec<EngineRenderItem>) {
    if !entities.iter().any(|e| e.components.decal) {
        return;
    }
    let count = items.len();
    let layers: HashMap<_, _> = entities
        .iter()
        .map(|e| (e.id, e.components.layer))
        .collect();
    for e in entities.iter().filter(|e| {
        e.components.decal && e.appearance.visible && crate::project::visible(entities, e)
    }) {
        let layer = Layer::projector(e);
        for i in 0..count {
            let r = &items[i];
            if r.layer.is_some()
                || r.decal
                || r.appearance
                    .material
                    .as_deref()
                    .is_some_and(|s| s.starts_with("terrain:"))
                || (e.components.projection.mask & (1u32 << layers[&r.id])) == 0
            {
                continue;
            }
            items.push(EngineRenderItem {
                id: e.id,
                decal: true,
                layer: Some(layer.clone()),
                mesh_kind: r.mesh_kind.clone(),
                mesh_data: r.mesh_data.clone(),
                transform: r.transform,
                appearance: e.appearance.clone(),
            });
        }
    }
}

#[derive(Default)]
pub(super) struct Cache(HashMap<(u32, u8), Entry>);
struct Entry {
    layer: Layer,
    group: wgpu::BindGroup,
    texture: wgpu::Texture,
    params: wgpu::Buffer,
}
impl Cache {
    pub fn sync(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        items: &[EngineRenderItem],
    ) {
        let mut active = HashSet::new();
        for item in items {
            let Some(layer) = &item.layer else { continue };
            let key = (item.id, layer.slot);
            if !active.insert(key) {
                continue;
            }
            if let Some(old) = self.0.get_mut(&key)
                && old.layer.weights.is_some() == layer.weights.is_some()
            {
                if old.layer.params != layer.params {
                    queue.write_buffer(&old.params, 0, bytemuck::cast_slice(&layer.params));
                }
                if let (Some(a), Some(b)) = (&old.layer.weights, &layer.weights)
                    && !Arc::ptr_eq(a, b)
                    && let Some(span) = changed_span(a, b)
                {
                    let width = crate::terrain_weights::EDGE;
                    let first = span.start / width;
                    let last = span.end.div_ceil(width);
                    let mut dest = old.texture.as_image_copy();
                    dest.origin.y = first as u32;
                    queue.write_texture(
                        dest,
                        &b[first * width..last * width],
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(width as u32),
                            rows_per_image: None,
                        },
                        wgpu::Extent3d {
                            width: width as u32,
                            height: (last - first) as u32,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                old.layer = layer.clone();
                continue;
            }
            let edge = if layer.weights.is_some() {
                crate::terrain_weights::EDGE as u32
            } else {
                1
            };
            let texture = device.create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("terrain weight"),
                    size: wgpu::Extent3d {
                        width: edge,
                        height: edge,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                Default::default(),
                layer.weights.as_ref().map_or(&[255][..], |v| v.as_slice()),
            );
            let view = texture.create_view(&Default::default());
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                min_filter: wgpu::FilterMode::Linear,
                mag_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("projection"),
                contents: bytemuck::cast_slice(&layer.params),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let bind = group(
                device,
                layout,
                vec![
                    buffer.as_entire_binding(),
                    Resource::TextureView(&view),
                    Resource::Sampler(&sampler),
                ],
            );
            self.0.insert(
                key,
                Entry {
                    layer: layer.clone(),
                    group: bind,
                    texture,
                    params: buffer,
                },
            );
        }
        self.0.retain(|k, _| active.contains(k));
    }
    pub fn get(&self, id: u32, slot: u8) -> &wgpu::BindGroup {
        &self.0[&(id, slot)].group
    }
}
