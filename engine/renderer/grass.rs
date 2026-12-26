use super::*;

// Small meshes retain index-only scattering. Oversized surfaces use a
// camera-local, world-anchored lattice so the root budget never dilutes them.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Field {
    transform: EngineTransform,
    density: f32,
    reach: f32,
    center: Option<[f32; 2]>,
}
impl Field {
    pub fn new(
        mesh: &GpuMesh,
        t: EngineTransform,
        density: f32,
        distance: f32,
        eye: [f32; 3],
    ) -> Self {
        let mut size: [f32; 3] =
            std::array::from_fn(|i| (mesh.bounds.hi[i] - mesh.bounds.lo[i]) * t.scale[i].abs());
        size.sort_by(f32::total_cmp);
        let large = size[2] * size[1] * density > 240_000.;
        let center = large.then(|| [eye[0], eye[2]].map(|v| (v / 4.).round() * 4.));
        Self {
            transform: if large {
                t
            } else {
                EngineTransform {
                    scale: t.scale,
                    ..Default::default()
                }
            },
            density,
            reach: 41. * distance.clamp(0.1, 8.),
            center,
        }
    }
}
pub(super) struct Meadow {
    mesh: wgpu::Buffer,
    field: Field,
    pub group: wgpu::BindGroup,
    pub vertices: u32,
    coverage: wgpu::Buffer,
    last: Option<Arc<Vec<u8>>>,
}

impl Meadow {
    pub fn paint(&mut self, queue: &wgpu::Queue, layer: Option<&overlay::Layer>) {
        if let Some(layer) = layer
            && let Some(map) = &layer.grass
            && self.last.as_ref().is_none_or(|old| !Arc::ptr_eq(old, map))
        {
            queue.write_buffer(&self.coverage, 0, bytemuck::bytes_of(&layer.params[0][3]));
            queue.write_buffer(&self.coverage, 4, map);
            self.last = Some(map.clone());
        }
    }
    pub fn matches(&self, mesh: &GpuMesh, field: Field) -> bool {
        self.mesh == mesh.vertex_buffer && self.field == field
    }
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        floor: &wgpu::TextureView,
        mesh: &GpuMesh,
        field: Field,
    ) -> Self {
        let triangles = if let Some(center) = field.center {
            nearby(
                &mesh.source,
                field.transform,
                field.density,
                center,
                field.reach,
            )
        } else {
            scatter(&mesh.source, field.transform.scale, field.density)
                .into_iter()
                .map(|[a, b, c]| [a, b, c, 0, 0, u32::MAX])
                .collect()
        };
        let vertices = triangles.len() as u32 * 9;
        let roots = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("meadow triangles"),
            usage: wgpu::BufferUsages::STORAGE,
            contents: if vertices == 0 {
                &[0; 12]
            } else {
                bytemuck::cast_slice(&triangles)
            },
        });
        // Zero-initialized span selects full coverage for ordinary mesh materials.
        let coverage = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Grass paint"),
            size: 4 + crate::terrain_weights::COUNT as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("meadow geometry"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: roots.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: mesh.vertex_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: coverage.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(floor),
                },
            ],
        });
        Self {
            coverage,
            last: None,
            mesh: mesh.vertex_buffer.clone(),
            field,
            group,
            vertices,
        }
    }
}

fn nearby(
    mesh: &MeshData,
    t: EngineTransform,
    density: f32,
    center: [f32; 2],
    reach: f32,
) -> Vec<[u32; 6]> {
    // Concentric, world-anchored grids. Each coarser octave extends
    // twice as far with a quarter of the roots per square unit.
    let mut roots = Vec::new();
    let base = (42000. / (std::f32::consts::PI * density)).sqrt();
    let padding = 2. * std::f32::consts::SQRT_2;
    for level in 0..8 {
        let factor = (1u32 << level) as f32;
        let step = factor / density.sqrt();
        let outer = base * factor;
        let inner = if level == 0 {
            0.
        } else {
            (outer * 0.36 - padding).max(0.)
        };
        let radius = outer.min(reach) + padding;
        if inner >= radius {
            break;
        }
        let project = |v: &MeshVertexData| {
            let p = crate::ui::rotate_euler(
                std::array::from_fn(|i| v.position[i] * t.scale[i]),
                t.rotation,
            );
            [p[0] + t.position[0], p[2] + t.position[2]]
        };
        let hash = |mut v: u32| {
            v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
            v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
            v ^ (v >> 16)
        };
        for &tri in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|k| project(&mesh.vertices[k as usize]));
            let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if det.abs() < 1e-10 {
                continue;
            }
            let range = |i: usize| {
                let lo = a[i].min(b[i]).min(c[i]).max(center[i] - radius);
                let hi = a[i].max(b[i]).max(c[i]).min(center[i] + radius);
                (lo / step).floor() as i32..(hi / step).ceil() as i32
            };
            for j in range(1) {
                for i in range(0) {
                    let seed = hash(hash(i as u32) ^ j as u32 ^ hash(level));
                    let x = (i as f32 + (seed & 65535) as f32 / 65536.) * step;
                    let z = (j as f32 + (seed >> 16) as f32 / 65536.) * step;
                    let r2 = (x - center[0]).powi(2) + (z - center[1]).powi(2);
                    if r2 > radius * radius || r2 < inner * inner {
                        continue;
                    }
                    let u = ((x - a[0]) * (c[1] - a[1]) - (z - a[1]) * (c[0] - a[0])) / det;
                    let v = ((z - a[1]) * (b[0] - a[0]) - (x - a[0]) * (b[1] - a[1])) / det;
                    if u >= 0. && v >= 0. && u + v <= 1. {
                        roots.push([
                            tri[0],
                            tri[1],
                            tri[2],
                            u.to_bits(),
                            v.to_bits(),
                            (seed >> 4) | (level << 28),
                        ]);
                        if roots.len() >= 720000 {
                            return roots;
                        }
                    }
                }
            }
        }
        if outer >= reach / 0.72 {
            break;
        }
    }
    roots
}

fn scatter(mesh: &MeshData, scale: [f32; 3], density: f32) -> Vec<[u32; 3]> {
    // Stratify on cumulative world area, so coarse and finely tessellated
    // parts meet without either holes or extra-dense seams.
    let mut total = 0.0_f64;
    let areas = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|tri| {
            let p = |i: usize| mesh.vertices[tri[i] as usize].position;
            let edge = |i| -> [f32; 3] { std::array::from_fn(|k| (p(i)[k] - p(0)[k]) * scale[k]) };
            let [a, b, c] = edge(1);
            let [x, y, z] = edge(2);
            total += 0.5 * f64::from((b * z - c * y).hypot(c * x - a * z).hypot(a * y - b * x));
            total
        })
        .collect::<Vec<_>>();
    if !total.is_finite() || total <= 0. {
        return Vec::new();
    }
    let count = (total * f64::from(density)).round().clamp(0., 260_000.) as usize;
    let mut result = Vec::with_capacity(count);
    for (tri, area) in mesh.indices.as_chunks::<3>().0.iter().zip(areas) {
        let end = (area / total * count as f64).round() as usize;
        result.resize(end, [tri[0], tri[1], tri[2]]);
    }
    result
}

#[test]
fn scatter_scales_by_surface_area_and_limits_large_meshes() {
    let mesh = crate::geometry::primitive_geometry("plane").unwrap();
    assert_eq!(scatter(&mesh, [2., 1., 3.], 100.).len(), 2400);
    assert_eq!(scatter(&mesh, [0.; 3], 100.).len(), 0);
    assert_eq!(scatter(&mesh, [100.; 3], 100.).len(), 260_000);
}

#[test]
fn large_planes_keep_nearby_density() {
    let mesh = crate::geometry::primitive_geometry("plane").unwrap();
    for span in [64., 1024.] {
        let t = EngineTransform {
            scale: [span, 1., span],
            ..Default::default()
        };
        let small = nearby(&mesh, t, 100., [0., 0.], 20.);
        let large = nearby(&mesh, t, 100., [0., 0.], 58.);
        assert!(small.len() < large.len() && large.len() < 720000);
        assert!(large.iter().any(|r| r[5] >> 28 >= 2));
    }
}
