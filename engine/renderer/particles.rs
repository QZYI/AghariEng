use super::*;
use crate::{
    particles::{BLENDS, MODES, SHAPES, System},
    script::SceneEntity,
};
use wgpu::{BlendComponent as Part, BlendFactor as F, BlendOperation as Op};
type Row = [f32; 4];
const ROWS: usize = 272;
const SAMPLES: usize = 2048;
#[cfg(test)]
const SOURCE: &str = concat!(
    include_str!("../shaders/common.wgsl"),
    "\n",
    include_str!("../shaders/particles.wgsl")
);
struct Batch {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    mesh: String,
    key: String,
    blend: usize,
    count: u32,
    clock: f32,
    seek: f32,
}
pub(super) struct Particles {
    source: String,
    batches: HashMap<u32, Batch>,
    layout: wgpu::BindGroupLayout,
    pipelines: HashMap<(usize, bool), wgpu::RenderPipeline>,
    pipeline_layout: wgpu::PipelineLayout,
}
impl Particles {
    pub fn new(
        device: &wgpu::Device,
        scene: &wgpu::BindGroupLayout,
        maps: &wgpu::BindGroupLayout,
        core: &Core,
    ) -> Result<Self> {
        let source = format!("{}\n{}", core.get("common"), core.get("particles"));
        passes::validate_shader(&source).context("Particle override")?;
        let layout = passes::layout(
            device,
            "Particle parameters",
            &[wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            }],
        );
        let pipeline_layout =
            passes::pipeline_layout(device, &[Some(scene), Some(maps), Some(&layout)]);
        Ok(Self {
            source,
            batches: Default::default(),
            layout,
            pipeline_layout,
            pipelines: Default::default(),
        })
    }
    fn pipeline(&self, device: &wgpu::Device, mode: usize, ms: bool) -> wgpu::RenderPipeline {
        let shader = passes::module(device, &self.source);
        let blend = wgpu::BlendState {
            color: match mode {
                1 => Part {
                    src_factor: F::SrcAlpha,
                    dst_factor: F::One,
                    operation: Op::Add,
                },
                2 => Part {
                    src_factor: F::Dst,
                    dst_factor: F::Zero,
                    operation: Op::Add,
                },
                _ => wgpu::BlendState::ALPHA_BLENDING.color,
            },
            alpha: Part::OVER,
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Particle billboards"),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_particle"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: if ms { 4 } else { 1 },
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_particle"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: passes::HDR,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
    pub fn active(&self) -> bool {
        !self.batches.is_empty()
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, materials: &passes::Passes, ms: bool) {
        let mut batches = self.batches.iter().collect::<Vec<_>>();
        batches.sort_unstable_by_key(|(id, b)| (b.blend, **id));
        for (_, b) in batches {
            let Some(mat) = materials.materials.get(&b.key) else {
                continue;
            };
            pass.set_pipeline(&self.pipelines[&(b.blend, ms)]);
            pass.set_bind_group(1, &mat.group, &[]);
            pass.set_bind_group(2, &b.group, &[]);
            pass.draw(0..6, 0..b.count);
        }
    }
}
impl Renderer {
    pub fn particle_slots(&self) -> u64 {
        self.particles
            .batches
            .values()
            .map(|b| u64::from(b.count))
            .sum()
    }
    pub fn particle_time(&self, id: u32) -> Option<f32> {
        self.particles.batches.get(&id).map(|b| b.clock)
    }
    pub fn sync_particles(
        &mut self,
        scene: &[SceneEntity],
        library: &HashMap<String, MeshData>,
        editor_dt: Option<f32>,
        ms: bool,
    ) {
        let mut live = HashSet::new();
        let sys = &mut self.particles;
        for e in scene {
            let Some(s) = &e.components.particles else {
                continue;
            };
            if s.cleared || !crate::project::visible(scene, e) {
                continue;
            }
            let mode = BLENDS
                .iter()
                .position(|v| *v == s.blend_mode)
                .unwrap_or_default();
            if !sys.pipelines.contains_key(&(mode, ms)) {
                let p = sys.pipeline(&self.device, mode, ms);
                sys.pipelines.insert((mode, ms), p);
            }
            live.insert(e.id);
            let d = &self.device;
            let b = sys.batches.entry(e.id).or_insert_with(|| {
                let buffer = d.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Particle parameter table"),
                    size: ((ROWS + 2 * SAMPLES) * 16) as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let group = passes::group(d, &sys.layout, vec![buffer.as_entire_binding()]);
                Batch {
                    buffer,
                    group,
                    mesh: String::new(),
                    key: format!("runtime:particles:{}.mat", e.id),
                    blend: mode,
                    count: 0,
                    clock: s.time,
                    seek: s.time,
                }
            });
            if let Some(dt) = editor_dt {
                if b.seek != s.time || !s.playing {
                    b.clock = s.time;
                    b.seek = s.time;
                }
                if s.playing {
                    b.clock += dt;
                }
            } else {
                b.clock = s.time;
                b.seek = f32::NAN;
            }
            b.blend = mode;
            let (mut params, count) = parameters(e.transform, s, b.clock);
            b.count = count;
            if s.emission_shape == "Mesh" {
                let key = &s.emission_mesh;
                let Some(mesh) = library
                    .get(key)
                    .or_else(|| library.get(&format!("asset:{key}")))
                else {
                    b.count = 0;
                    continue;
                };
                if b.mesh != *key {
                    let samples = sample_mesh(mesh);
                    self.queue.write_buffer(
                        &b.buffer,
                        (ROWS * 16) as u64,
                        bytemuck::cast_slice(&samples),
                    );
                    b.mesh = key.clone();
                }
                params[15][0] = SAMPLES as f32;
            }
            self.queue
                .write_buffer(&b.buffer, 0, bytemuck::cast_slice(&params));
        }
        sys.batches.retain(|id, _| live.contains(id));
    }
}
fn parameters(t: EngineTransform, s: &System, clock: f32) -> ([Row; ROWS], u32) {
    let pack = |v: [f32; 3], w| [v[0], v[1], v[2], w];
    let mut p = [[0.; 4]; ROWS];
    let life = s.lifetime.max();
    let warm = if s.prewarm { life } else { 0. };
    let mut limit = s.stop_time.unwrap_or(f32::MAX);
    if s.duration > 0. {
        limit = limit.min(s.duration);
    }
    let mut count = 0;
    for (i, b) in s.bursts.iter().enumerate() {
        let n = b
            .count
            .saturating_mul(b.cycles)
            .min(s.max_particles - count);
        p[20 + i] = [b.time, b.count as f32, b.interval, n as f32];
        count += n;
    }
    let initial = s.burst_count.min(s.max_particles - count);
    count += initial;
    let steady = ((life * s.rate).ceil() as u32).min(s.max_particles - count);
    p[0] = [clock, warm, limit, s.rate];
    p[1] = [
        initial as f32,
        s.bursts.len() as f32,
        steady as f32,
        (s.seed & 65535) as f32,
    ];
    p[2] = pack(
        t.position,
        MODES
            .iter()
            .position(|v| *v == s.emission_mode)
            .unwrap_or_default() as f32,
    );
    p[3] = pack(
        t.rotation,
        SHAPES
            .iter()
            .position(|v| *v == s.emission_shape)
            .unwrap_or_default() as f32,
    );
    p[4] = pack(t.scale, s.shape_radius);
    p[5] = pack(s.shape_size, s.shape_angle.to_radians());
    p[6] = pack(s.gravity, s.drag);
    p[7] = pack(s.acceleration, s.turbulence);
    p[8] = pack(s.orbital_velocity, s.swirling);
    p[9] = pack(s.velocity, s.randomness);
    p[10] = [
        s.erosion_strength,
        s.erosion_edge_width,
        s.erosion_softness,
        s.erosion_map.is_some() as u8 as f32,
    ];
    p[11] = s.erosion_edge_color;
    p[12] = [
        s.erosion_scroll[0],
        s.erosion_scroll[1],
        s.texture.is_some() as u8 as f32,
        s.warping_map.is_some() as u8 as f32,
    ];
    p[13] = [
        s.warping_amount,
        s.warping_scale,
        s.warping_speed,
        BLENDS
            .iter()
            .position(|v| *v == s.blend_mode)
            .unwrap_or_default() as f32,
    ];
    p[14] = [
        s.warping_axis[0],
        s.warping_axis[1],
        (s.attractors.len() + s.repulsors.len()) as f32,
        s.color_over_lifetime.len() as f32,
    ];
    p[15][2] = (s.seed >> 16) as f32;
    p[15][1] = if s.duration > 0. { s.duration } else { life };
    for (j, f) in s.attractors.iter().chain(&s.repulsors).enumerate() {
        p[40 + j] = pack(
            f.position,
            if j < s.attractors.len() {
                f.strength
            } else {
                -f.strength
            },
        );
        p[56 + j / 4][j % 4] = f.falloff;
    }
    p[64..64 + s.color_over_lifetime.len()].copy_from_slice(&s.color_over_lifetime);
    for (j, c) in s.curves().iter().enumerate() {
        for i in 0..32 {
            let r = c.sample(i as f32 / 31.);
            p[96 + j * 16 + i / 2][(i % 2) * 2..(i % 2) * 2 + 2].copy_from_slice(&r);
        }
    }
    (p, count + steady)
}
// Stratify samples by triangle area, then use a uniform barycentric sample.
fn sample_mesh(m: &MeshData) -> Vec<Row> {
    let mut area = 0.;
    let faces = m
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|ids| {
            let [a, b, c] = std::array::from_fn(|i| m.vertices[ids[i] as usize].position);
            let u: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let v: [f32; 3] = std::array::from_fn(|i| c[i] - a[i]);
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let d = n.iter().map(|x| x * x).sum::<f32>().sqrt();
            area += d;
            (area, a, u, v, n.map(|x| x / d.max(1e-8)))
        })
        .collect::<Vec<_>>();
    let mut out = Vec::with_capacity(SAMPLES * 2);
    for i in 0..SAMPLES {
        let limit = (i as f32 + 0.5) / SAMPLES as f32 * area;
        let (_, a, u, v, n) = faces[faces.partition_point(|f| f.0 < limit).min(faces.len() - 1)];
        let r = ((i as f32 + 0.5) * 0.7548777).fract().sqrt();
        let s = (i as f32 * 0.5698403).fract();
        let mut pos = [0.; 4];
        for k in 0..3 {
            pos[k] = a[k] + r * (s * u[k] + (1. - s) * v[k]);
        }
        out.push(pos);
        out.push([n[0], n[1], n[2], 0.]);
    }
    out
}
#[test]
fn validate_particles() {
    passes::validate_shader(SOURCE).unwrap();
    for name in crate::particles::PRESETS {
        let s = System::preset(name);
        s.validate().unwrap();
        let (_, n) = parameters(Default::default(), &s, 2.);
        assert!(n > 0 && n <= s.max_particles);
    }
}
