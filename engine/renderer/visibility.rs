use super::*;

// Test a convex bound against the shadow volume of a solid, unmodified cube.
// Rays stop at the bound. A near-plane crossing can never serve as an occluder.
#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub(super) lo: [f32; 3],
    pub(super) hi: [f32; 3],
}
impl Bounds {
    pub fn new(mesh: &MeshData) -> Self {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for v in &mesh.vertices {
            for i in 0..3 {
                lo[i] = lo[i].min(v.position[i]);
                hi[i] = hi[i].max(v.position[i]);
            }
        }
        Self { lo, hi }
    }
    fn corners(self, t: EngineTransform) -> [[f32; 3]; 8] {
        std::array::from_fn(|bits| {
            let p = crate::ui::rotate_euler(
                std::array::from_fn(|i| {
                    t.scale[i]
                        * if bits & (1 << i) == 0 {
                            self.lo[i]
                        } else {
                            self.hi[i]
                        }
                }),
                t.rotation,
            );
            std::array::from_fn(|i| t.position[i] + p[i])
        })
    }
}
fn diff(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
struct Occluder {
    eye: [f32; 3],
    axes: [[f32; 3]; 3],
    half: [f32; 3],
    score: f32,
}
impl Occluder {
    fn blocks(&self, ray: [f32; 3]) -> bool {
        let (mut lo, mut hi) = (0f32, 0.99999f32);
        for i in 0..3 {
            let d = dot(self.axes[i], ray);
            if d.abs() < 1e-8 {
                if self.eye[i].abs() >= self.half[i] {
                    return false;
                }
                continue;
            }
            let a = (-self.half[i] - self.eye[i]) / d;
            let b = (self.half[i] - self.eye[i]) / d;
            lo = lo.max(a.min(b));
            hi = hi.min(a.max(b));
            if lo >= hi {
                return false;
            }
        }
        true
    }
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(v: [f32; 3]) -> [f32; 3] {
    let n = dot(v, v).sqrt().max(1e-8);
    v.map(|x| x / n)
}
struct Frustum {
    camera: EngineCamera,
    axes: [[f32; 3]; 3],
    slope: [f32; 2],
    spread: [f32; 2],
}
impl Frustum {
    fn new(camera: EngineCamera, aspect: f32) -> Self {
        let (sy, cy) = camera.yaw.sin_cos();
        let (sp, cp) = camera.pitch.sin_cos();
        let (sr, cr) = camera.roll.sin_cos();
        let z = [sy * cp, sp, cy * cp];
        let right = [cy, 0., -sy];
        let up = cross(z, right);
        let x = std::array::from_fn(|i| right[i] * cr + up[i] * sr);
        let y = std::array::from_fn(|i| up[i] * cr - right[i] * sr);
        let tan = (camera.vertical_fov_radians * 0.5).tan();
        let slope = [aspect * tan, tan];
        Self {
            camera,
            axes: [x, y, z],
            slope,
            spread: slope.map(|v| {
                if camera.ortho {
                    1.
                } else {
                    (1. + v * v).sqrt()
                }
            }),
        }
    }
    fn outside(&self, p: [f32; 3], r: f32) -> bool {
        let v = diff(p, self.camera.position);
        let z = dot(v, self.axes[2]);
        if z + r < self.camera.near || z - r > self.camera.far {
            return true;
        }
        let d = if self.camera.ortho {
            self.camera.ortho_factor()
        } else {
            z
        };
        (0..2).any(|i| dot(v, self.axes[i]).abs() > self.slope[i] * d + self.spread[i] * r)
    }
}
#[derive(Clone, Copy, Default)]
pub(super) struct Cull {
    pub view: bool,
    pub shadow: bool,
    pub grass: bool,
}
impl Cull {
    // Shadow-only, both, view-only, neither. Each pass gets one contiguous run.
    pub fn order(self) -> u8 {
        match (self.view, self.shadow) {
            (true, false) => 0,
            (false, false) => 1,
            (false, true) => 2,
            (true, true) => 3,
        }
    }
}
impl Bounds {
    fn radius(self, scale: [f32; 3]) -> f32 {
        // About the transform origin, so off-centre imported geometry remains enclosed.
        let half = std::array::from_fn(|i| self.lo[i].abs().max(self.hi[i].abs()) * scale[i]);
        dot(half, half).sqrt() + 0.001
    }
}
pub(super) fn hidden(
    camera: EngineCamera,
    items: &[&EngineRenderItem],
    meshes: &HashMap<String, GpuMesh>,
    aspect: f32,
    lighting: Lighting,
) -> Vec<Cull> {
    let mut walls = Vec::new();
    let view = Frustum::new(camera, aspect);
    let forward = view.axes[2];
    let mut sun = lighting.sun;
    sun[1] += 0.00001;
    let d = unit(sun);
    let x = unit(cross(
        if d[1].abs() > 0.98 {
            [0., 0., 1.]
        } else {
            [0., 1., 0.]
        },
        d,
    ));
    let y = cross(d, x);
    let reach = lighting.shadow_range.max(1.);
    let center = std::array::from_fn(|i| camera.position[i] + forward[i] * reach * 0.4);
    if lighting.occlusion && !camera.ortho {
        for item in items {
            if item.mesh_kind != "cube"
                || item.appearance.section.is_some()
                || item.appearance.opacity < 1.
                || item.decal
                || item.appearance.material.is_some()
            {
                continue;
            }
            let t = item.transform;
            if view.outside(t.position, dot(t.scale, t.scale).sqrt()) {
                continue;
            }
            let offset = diff(camera.position, t.position);
            let axes = std::array::from_fn(|i| {
                let mut v = [0.; 3];
                v[i] = 1.;
                crate::ui::rotate_euler(v, t.rotation)
            });
            let half = t.scale.map(|x| x.abs() * 0.9999);
            let z = -dot(offset, forward);
            let extent = (0..3)
                .map(|i| dot(axes[i], forward).abs() * t.scale[i].abs())
                .sum::<f32>();
            if z - extent <= camera.near + 0.001 || z + extent >= camera.far - 0.1 {
                continue;
            }
            walls.push(Occluder {
                eye: axes.map(|v| dot(v, offset)),
                axes,
                half,
                score: dot(half, half) / (z * z),
            });
        }
    }
    walls.sort_unstable_by(|a, b| b.score.total_cmp(&a.score));
    walls.truncate(32);
    items
        .iter()
        .map(|item| {
            // Custom vertex programs can move vertices outside their source bounds.
            let grass = item.appearance.material.as_deref() == Some("terrain:grass");
            if item.appearance.material.is_some() && !grass || item.decal {
                return Cull::default();
            }
            let Some(mesh) = meshes.get(&item.mesh_kind) else {
                return Cull::default();
            };
            let t = item.transform;
            let radius = mesh.bounds.radius(t.scale);
            let mut culled = Cull {
                view: view.outside(t.position, radius),
                ..Default::default()
            };
            if grass {
                let offset = diff(t.position, camera.position);
                let limit = 41. * lighting.grass_render_distance.clamp(0.1, 8.) + radius;
                let tip = lighting.grass_height * (6. + 5. * lighting.wind.abs());
                culled.grass =
                    dot(offset, offset) > limit * limit || view.outside(t.position, radius + tip);
                return culled;
            }
            let sun_offset = diff(t.position, center);
            // sun_clip snaps its XY origin to the shadow texel grid.
            let edge = reach * (1. + 1. / 1024.) + radius;
            culled.shadow = dot(x, sun_offset).abs() > edge
                || dot(y, sun_offset).abs() > edge
                || dot(d, sun_offset).abs() > 2. * reach + radius;
            if culled.view || walls.is_empty() {
                return culled;
            }
            let rays = mesh
                .bounds
                .corners(item.transform)
                .map(|v| diff(v, camera.position));
            culled.view = walls
                .iter()
                .any(|wall| rays.iter().all(|ray| wall.blocks(*ray)));
            culled
        })
        .collect()
}
#[test]
fn cube_occlusion_is_conservative() {
    let wall = Occluder {
        eye: [0., 0., -5.],
        half: [1.; 3],
        score: 1.,
        axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
    };
    assert!(wall.blocks([0., 0., 10.]));
    assert!(!wall.blocks([0., 0., 3.]));
    assert!(!wall.blocks([4., 0., 10.]));
}

#[test]
fn view_bounds_preserve_crossings_and_camera_roll() {
    let camera = EngineCamera {
        position: [0.; 3],
        near: 1.,
        far: 20.,
        vertical_fov_radians: std::f32::consts::FRAC_PI_2,
        ..Default::default()
    };
    let f = Frustum::new(camera, 2.);
    assert!(f.outside([0., 0., -3.], 1.));
    assert!(!f.outside([0., 0., 0.9], 0.2));
    assert!(!f.outside([11., 0., 5.], 1.));
    assert!(f.outside([0., 9., 5.], 1.));
    assert!(f.outside([0., 0., 21.], 0.25));
    let rolled = Frustum::new(
        EngineCamera {
            roll: std::f32::consts::FRAC_PI_2,
            ..camera
        },
        2.,
    );
    assert!(!rolled.outside([0., 9., 5.], 1.));
    let ortho = Frustum::new(
        EngineCamera {
            ortho: true,
            orthographic_size: 2.,
            ..camera
        },
        2.,
    );
    assert!(ortho.outside([5., 0., 12.], 0.1));
    assert!(!ortho.outside([4.1, 0., 12.], 0.2));
}
#[test]
fn dirty_span_handles_sparse_and_resized_uploads() {
    assert_eq!(changed_span(&[1, 2], &[1, 2]), None);
    assert_eq!(changed_span(&[1, 2, 3], &[1, 5, 3]), Some(1..2));
    assert_eq!(changed_span(&[1, 2, 3, 4], &[0, 2, 5, 4]), Some(0..3));
    assert_eq!(changed_span(&[1, 2], &[1, 2, 3]), Some(0..3));
}
