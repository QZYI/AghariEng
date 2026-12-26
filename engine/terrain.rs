use crate::{
    assets::AssetManager,
    geometry::{MeshData, MeshVertexData},
    material::{Catalog, Material, Surface},
    renderer::{EngineRenderItem, Renderer},
    script::{Appearance, SceneEntity},
};
use crate::{
    terrain_noise::Noise,
    terrain_weights::{self, COUNT, EDGE},
};
use anyhow::{Result, ensure};
use egui::{Color32 as C, Ui, vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};
pub fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Terrain>, D::Error> {
    let mut terrain = Option::<Terrain>::deserialize(d)?;
    if let Some(t) = &mut terrain {
        if (8..=512).contains(&t.resolution) && t.resolution != N {
            if t.heights.len() == SIDE * SIDE && t.heights.iter().all(|h| *h == 0.) {
                t.heights = vec![0.; (t.resolution + 1).pow(2)];
            }
            if t.grass.len() == N * N && !t.grass.contains(&true) {
                t.grass = vec![false; t.resolution.pow(2)];
            }
        }
        t.validate().map_err(serde::de::Error::custom)?;
        if !t.paint.is_empty() {
            t.weights = terrain_weights::migrate(&t.paint, t.materials.len());
            t.paint.clear();
        }
    }
    Ok(terrain)
}
const N: usize = 64;
const SIDE: usize = N + 1;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Terrain {
    size: f32,
    resolution: usize,
    dyntopo: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    mixer: BTreeMap<usize, Material>,
    heights: Vec<f32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    paint: Vec<u8>,
    #[serde(with = "terrain_weights")]
    weights: Vec<Vec<u8>>,
    materials: Vec<String>,
    grass: Vec<bool>,
    water: bool,
    level: f32,
}
impl Default for Terrain {
    fn default() -> Self {
        Self {
            size: 32.,
            resolution: N,
            dyntopo: false,
            mixer: Default::default(),
            heights: vec![0.; SIDE * SIDE],
            paint: vec![],
            weights: vec![],
            materials: vec![],
            grass: vec![false; N * N],
            water: false,
            level: 0.,
        }
    }
}
impl Terrain {
    fn resample(&mut self, n: usize) {
        let scale = self.resolution as f32 / n as f32;
        let heights = (0..(n + 1).pow(2))
            .map(|k| self.vertex((k % (n + 1)) as f32 * scale, (k / (n + 1)) as f32 * scale)[1])
            .collect();
        self.grass = (0..n * n)
            .map(|k| {
                self.grass
                    [(k / n * self.resolution / n) * self.resolution + k % n * self.resolution / n]
            })
            .collect();
        self.resolution = n;
        self.heights = heights;
    }
    pub fn drop_center(&mut self, path: &str) -> bool {
        self.drop_material(egui::Vec2::splat(self.resolution as f32 * 0.5), path)
    }
    pub fn drop_material(&mut self, pos: egui::Vec2, path: &str) -> bool {
        let pixel = |x: f32| ((x / self.resolution as f32 * EDGE as f32) as usize).min(EDGE - 1);
        let k = pixel(pos.y) * EDGE + pixel(pos.x);
        let base = 255 - self.weights.iter().map(|w| u16::from(w[k])).sum::<u16>();
        if let Some((i, _)) = self
            .weights
            .iter()
            .enumerate()
            .max_by_key(|(_, w)| w[k])
            .filter(|(_, w)| u16::from(w[k]) >= base)
        {
            self.materials[i] = path.into();
            self.mixer.remove(&i);
        } else {
            let i = if let Some(i) = self.materials.iter().position(|m| m == path) {
                i
            } else if self.materials.len() < 32 {
                self.materials.push(path.into());
                self.materials.len() - 1
            } else {
                return false;
            };
            self.weights
                .resize_with(self.materials.len(), || vec![0; COUNT]);
            for k in 0..COUNT {
                let free = 255 - self.weights.iter().map(|m| u16::from(m[k])).sum::<u16>();
                self.weights[i][k] += free as u8;
            }
        }
        true
    }
    pub fn generate(&mut self, noise: Noise, strength: f32) {
        let n = self.resolution;
        let side = n + 1;
        for (k, h) in self.heights.iter_mut().enumerate() {
            *h =
                noise.sample((k % side) as f32 / n as f32, (k / side) as f32 / n as f32) * strength;
        }
    }
    pub fn check_materials(&self, catalog: &Catalog) -> Result<()> {
        for (i, key) in self.materials.iter().enumerate() {
            if let Some(mat) = self.mixer.get(&i) {
                mat.validate(catalog)?;
            }
            ensure!(
                catalog.materials.contains_key(key),
                "Missing or incompatible terrain material {key}"
            );
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        let n = self.resolution;
        ensure!((8..=512).contains(&n), "Resolution must be 8–512");
        let side = n + 1;
        ensure!(
            self.mixer.keys().all(|&i| i < self.materials.len())
                && self.heights.len() == side * side
                && (self.paint.is_empty()
                    || (n == N && self.paint.len() == n * n && self.weights.is_empty()))
                && self.weights.len() <= self.materials.len()
                && self.weights.iter().all(|w| w.len() == COUNT)
                && self.grass.len() == n * n
                && self.heights.iter().all(|h| h.is_finite())
                && (1.0..=4096.).contains(&self.size)
                && self.level.is_finite(),
            "Invalid terrain grid or dimensions"
        );
        ensure!(
            self.materials.len() <= 32
                && self
                    .paint
                    .iter()
                    .all(|&i| i as usize <= self.materials.len())
                && self.materials.iter().all(|s| s.ends_with(".mat")),
            "Invalid terrain material palette"
        );
        if self.weights.len() > 1 {
            ensure!(
                (0..COUNT).all(|k| self.weights.iter().map(|w| w[k] as u16).sum::<u16>() <= 255),
                "Paint weights exceed 1"
            );
        }
        Ok(())
    }
    fn meshes(&self, surfaces: &[Surface]) -> Vec<(u8, Arc<MeshData>)> {
        let n = self.resolution;
        let side = n + 1;
        let mut grid = MeshData {
            vertices: vec![],
            indices: vec![],
        };
        let mut layers = BTreeMap::<u8, Vec<u32>>::new();
        // Collapse planar 8x8 patches into fans. Retaining every boundary vertex
        // keeps adjacent full-detail patches watertight as the brush moves.
        let mut coarse = vec![false; n * n];
        if self.dyntopo
            && !self.grass.contains(&true)
            && surfaces.iter().all(|m| *m == Surface::Standard)
        {
            for z in (0..=n - 8).step_by(8) {
                for x in (0..=n - 8).step_by(8) {
                    let start = z * side + x;
                    let origin = self.heights[start];
                    let dx = (self.heights[start + 8] - origin) / 8.;
                    let dz = (self.heights[start + 8 * side] - origin) / 8.;
                    if (0..=8).any(|j| {
                        (0..=8).any(|i| {
                            (self.heights[start + j * side + i]
                                - origin
                                - dx * i as f32
                                - dz * j as f32)
                                .abs()
                                > 0.0001
                        })
                    }) {
                        continue;
                    }
                    for j in 0..8 {
                        coarse[(z + j) * n + x..(z + j) * n + x + 8].fill(true);
                    }
                    let center = (start + 4 * side + 4) as u32;
                    let out = layers.entry(0).or_default();
                    for i in 0..8 {
                        let p = start + i;
                        let q = start + i * side;
                        for (a, b) in [
                            (p + 1, p),
                            (q, q + side),
                            (p + 8 * side, p + 8 * side + 1),
                            (q + 8 + side, q + 8),
                        ] {
                            out.extend([center, a as u32, b as u32]);
                        }
                    }
                }
            }
        }
        for z in 0..side {
            for x in 0..side {
                let uv = [x as f32 / n as f32, z as f32 / n as f32];
                let k = z * side + x;
                grid.vertices.push(MeshVertexData {
                    position: [
                        (uv[0] - 0.5) * self.size,
                        self.heights[k],
                        (uv[1] - 0.5) * self.size,
                    ],
                    normal: [0.; 3],
                    color: [1.; 3],
                    uv: uv.map(|v| v * self.size * 0.25),
                });
                if x == n || z == n || coarse[z * n + x] {
                    continue;
                }
                let i = k as u32;
                let j = i + side as u32;
                let indices = [i, j, i + 1, i + 1, j, j + 1];
                let cell = z * n + x;
                let pixel = ((2 * z + 1) * EDGE / (2 * n)) * EDGE + (2 * x + 1) * EDGE / (2 * n);
                let special = surfaces.iter().enumerate().find(|(i, m)| {
                    matches!(m, Surface::Water)
                        && self.weights.get(*i).is_some_and(|w| w[pixel] >= 128)
                });
                let layer = special.map_or(0, |(i, _)| i as u8 + 1);
                layers.entry(layer).or_default().extend(indices);
                if self.grass[cell] {
                    layers.entry(255).or_default().extend(indices)
                }
            }
        }
        grid.indices.extend(layers.values().flatten().copied());
        grid.recalculate_normals();
        layers
            .into_iter()
            .map(|(key, indices)| {
                let mut remap = vec![u32::MAX; grid.vertices.len()];
                let mut vertices = vec![];
                let indices = indices
                    .into_iter()
                    .map(|i| {
                        let v = &mut remap[i as usize];
                        if *v == u32::MAX {
                            *v = vertices.len() as u32;
                            vertices.push(grid.vertices[i as usize]);
                        }
                        *v
                    })
                    .collect();
                (key, Arc::new(MeshData { vertices, indices }))
            })
            .collect()
    }
    fn dab(&mut self, brush: &Brush, x: f32, z: f32, amount: f32) {
        let n = self.resolution;
        let side = n + 1;
        if brush.kind == "Retopologize" {
            self.dyntopo = true;
        }
        if matches!(brush.kind, "Paint" | "Erase") {
            let slot = if brush.kind == "Paint" {
                brush.slot as usize
            } else {
                0
            };
            if slot > self.materials.len() {
                return;
            }
            self.weights
                .resize_with(self.materials.len(), || vec![0; COUNT]);
            let factor = EDGE as f32 / n as f32;
            let bounds = |p: f32| {
                ((p - brush.radius) * factor) as usize
                    ..(((p + brush.radius) * factor).ceil() as usize).min(EDGE)
            };
            for j in bounds(z) {
                for i in bounds(x) {
                    let d = brush.distance(vec2(
                        (i as f32 + 0.5) / factor - x,
                        (j as f32 + 0.5) / factor - z,
                    )) / brush.radius;
                    if d >= 1. {
                        continue;
                    }
                    let alpha = (1. - d * d).powf(brush.falloff) * amount.min(1.);
                    let mut sum = 0f32;
                    let k = j * EDGE + i;
                    for (l, map) in self.weights.iter_mut().enumerate() {
                        let prev = sum.round();
                        sum += map[k] as f32 * (1. - alpha)
                            + if l + 1 == slot { 255. * alpha } else { 0. };
                        map[k] = (sum.round() - prev) as u8;
                    }
                }
            }
            return;
        }
        let old = self.heights.clone();
        let bounds = |p: f32| (p - brush.radius) as usize..=((p + brush.radius) as usize).min(n);
        let center = self.vertex(x, z)[1];
        for j in bounds(z) {
            for i in bounds(x) {
                let k = j * side + i;
                let d = brush.distance(vec2(i as f32 - x, j as f32 - z)) / brush.radius;
                if d >= 1. {
                    continue;
                }
                let w = (1. - d * d).powf(brush.falloff) * amount;
                let h = old[k];
                let smooth = || {
                    (old[k - side * usize::from(j > 0)]
                        + old[k + side * usize::from(j < n)]
                        + old[k - usize::from(i > 0)]
                        + old[k + usize::from(i < n)])
                        * 0.25
                };
                self.heights[k] = match brush.kind {
                    "Raise" => h + w,
                    "Lower" => h - w,
                    "Flatten" => h + (brush.target - h) * w.min(1.),
                    "Smooth" => h + (smooth() - h) * w.min(1.),
                    "Terrace" => h + ((h / brush.step).round() * brush.step - h) * w.min(1.),
                    "Noise" => h + brush.noise.sample(i as f32 / n as f32, j as f32 / n as f32) * w,
                    "Sharpen" => h + (h - smooth()) * w.min(0.5),
                    "Scrape" => h - (h - brush.target).max(0.) * w.min(1.),
                    "Slope" => {
                        h + (brush.target + (i as f32 - x) * brush.step / brush.radius - h)
                            * w.min(1.)
                    }
                    "Dither" => h + if (i + j) % 2 == 0 { w } else { -w },
                    "Pull" => h + (center - h) * w.min(1.),
                    "Push" => h + (h - center) * w.min(0.5),
                    "Swirl" => {
                        let (s, c) = w.sin_cos();
                        let u = i as f32 - x;
                        let v = j as f32 - z;
                        let a = (x + u * c - v * s).clamp(0., n as f32);
                        let b = (z + u * s + v * c).clamp(0., n as f32);
                        let q = (b as usize).min(n - 1) * side + (a as usize).min(n - 1);
                        let lerp =
                            |k: usize| old[k] + (old[k + 1] - old[k]) * (a - (q % side) as f32);
                        lerp(q) + (lerp(q + side) - lerp(q)) * (b - (q / side) as f32)
                    }
                    "Wave" => h + w * (d * std::f32::consts::TAU * brush.step).cos(),
                    "Retopologize" => {
                        let a = (i / 8) * 8;
                        let b = (j / 8) * 8;
                        let c = (a + 8).min(n);
                        let e = (b + 8).min(n);
                        let u = (i - a) as f32 / (c - a).max(1) as f32;
                        let v = (j - b) as f32 / (e - b).max(1) as f32;
                        let row = |r: usize| old[r * side + a] * (1. - u) + old[r * side + c] * u;
                        h + (row(b) * (1. - v) + row(e) * v - h) * (w * 8.).min(1.)
                    }
                    _ => h,
                }
                .clamp(-2048., 2048.);
            }
        }
    }
    fn vertex(&self, x: f32, z: f32) -> [f32; 3] {
        let n = self.resolution;
        let side = n + 1;
        let x = x.clamp(0., n as f32);
        let z = z.clamp(0., n as f32);
        let i = (x as usize).min(n - 1);
        let j = (z as usize).min(n - 1);
        let k = j * side + i;
        let u = x - i as f32;
        let v = z - j as f32;
        let h = &self.heights;
        let y = if u + v <= 1. {
            h[k] * (1. - u - v) + h[k + 1] * u + h[k + side] * v
        } else {
            h[k + side + 1] * (u + v - 1.) + h[k + 1] * (1. - v) + h[k + side] * (1. - u)
        };
        [
            (x / n as f32 - 0.5) * self.size,
            y,
            (z / n as f32 - 0.5) * self.size,
        ]
    }
    pub fn hit(
        &self,
        eye: [f32; 3],
        direction: [f32; 3],
        transform: crate::renderer::EngineTransform,
    ) -> Option<(f32, egui::Vec2)> {
        self.hit_normal(eye, direction, transform)
            .map(|(d, p, _)| (d, p))
    }
    pub fn hit_normal(
        &self,
        eye: [f32; 3],
        direction: [f32; 3],
        transform: crate::renderer::EngineTransform,
    ) -> Option<(f32, egui::Vec2, [f32; 3])> {
        let n = self.resolution;
        let side = n + 1;
        let mut normal = [0.; 3];
        let (p, v) = crate::ui::local_ray(eye, direction, transform)?;
        let k = n as f32 / self.size;
        let u = p[0] * k + n as f32 * 0.5;
        let w = p[2] * k + n as f32 * 0.5;
        let du = v[0] * k;
        let dw = v[2] * k;
        let mut best = f32::INFINITY;
        let mut pos = egui::Vec2::ZERO;
        let h = &self.heights;
        // Intersect the ray with each grid row before testing its triangles.
        // Include both cells at shared edges, including the outermost vertex.
        for j in 0..n {
            let (left, right) = if dw == 0. {
                if w < j as f32 - 0.0001 || w > j as f32 + 1.0001 {
                    continue;
                }
                if du == 0. { (u, u) } else { (0., n as f32) }
            } else {
                let a = (j as f32 - w) / dw;
                let b = (j as f32 + 1. - w) / dw;
                let enter = a.min(b).max(0.);
                let exit = a.max(b).min(best);
                if enter > exit {
                    continue;
                }
                let x0 = u + enter * du;
                let x1 = u + exit * du;
                (x0.min(x1), x0.max(x1))
            };
            let first = (left - 0.0001) as usize;
            let last = ((right + 0.0001) as usize).min(n - 1);
            for i in first..=last {
                let idx = j * side + i;
                for reverse in [false, true] {
                    let sign = if reverse { -1. } else { 1. };
                    let base = if reverse { h[idx + side + 1] } else { h[idx] };
                    let sx = h[idx + if reverse { side } else { 1 }] - base;
                    let sz = h[idx + if reverse { 1 } else { side }] - base;
                    let x = (u - i as f32) * sign + f32::from(reverse);
                    let z = (w - j as f32) * sign + f32::from(reverse);
                    let speed = v[1] - sign * (sx * du + sz * dw);
                    if speed.abs() < 1e-8 {
                        continue;
                    }
                    let t = (base + x * sx + z * sz - p[1]) / speed;
                    let a = x + t * du * sign;
                    let b = z + t * dw * sign;
                    if t >= 0.1 && t < best && a >= -0.00001 && b >= -0.00001 && a + b <= 1.00001 {
                        best = t;
                        pos = vec2(u + t * du, w + t * dw);
                        normal = [-sign * sx * k, 1., -sign * sz * k];
                    }
                }
            }
        }
        best.is_finite().then_some((best, pos, normal))
    }
    pub fn paint_viewport(
        ctx: &egui::Context,
        viewport: egui::Rect,
        camera: crate::renderer::EngineCamera,
        e: &SceneEntity,
        commands: &mut Vec<crate::ui::UiCommand>,
    ) -> bool {
        let Some(t) = &e.components.terrain else {
            return false;
        };
        let key = egui::Id::unique(("terrain", e.id));
        let Some(b) = ctx
            .data_mut(|d| d.get_temp::<Brush>(key))
            .filter(|b| b.viewport)
        else {
            return false;
        };
        let Some(pointer) = ctx
            .pointer_hover_pos()
            .filter(|p| viewport.contains(*p) && crate::ui::viewport_input(ctx, *p))
        else {
            return true;
        };
        let dir = crate::ui::viewport_ray(pointer, viewport, camera);
        let Some((_, pos)) = t.hit(camera.position, dir, e.transform) else {
            return true;
        };
        let painter = ctx
            .layer_painter(egui::LayerId::background())
            .with_clip_rect(viewport);
        let mut prev = None;
        for i in 0..=64 {
            let angle = i as f32 * std::f32::consts::TAU / 64.;
            let p = pos + b.boundary(angle);
            let local = t.vertex(p.x, p.y);
            let delta = crate::ui::rotate_euler(
                std::array::from_fn(|i| local[i] * e.transform.scale[i]),
                e.transform.rotation,
            );
            let screen = crate::ui::project_to_viewport(
                std::array::from_fn(|i| delta[i] + e.transform.position[i]),
                camera,
                viewport,
            )
            .map(|p| p.0);
            if let (Some(a), Some(b)) = (prev, screen) {
                painter.line_segment([a, b], (3., C::BLACK));
                painter.line_segment([a, b], (1.6, C::WHITE));
            }
            prev = screen;
        }
        if ctx.input(|i| {
            i.pointer.primary_clicked()
                || i.pointer.primary_down()
                    && i.pointer
                        .press_origin()
                        .is_some_and(|p| viewport.contains(p))
        }) {
            let mut updated = e.clone();
            updated.components.terrain.as_mut().unwrap().dab(
                &b,
                pos.x,
                pos.y,
                b.strength * ctx.input(|i| i.stable_dt.clamp(0.008, 0.06)),
            );
            commands.push(crate::ui::UiCommand::UpdateEntity(updated));
            ctx.request_repaint();
        }
        true
    }
    pub fn editor(&mut self, ui: &mut Ui, id: u32, catalog: &Catalog) -> bool {
        let key = egui::Id::unique(("terrain", id));
        let mut b = ui
            .data_mut(|d| d.get_temp::<Brush>(key))
            .unwrap_or_default();
        let mut changed = false;
        ui.horizontal(|ui| {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut self.size)
                        .prefix("Span  ")
                        .range(1.0..=4096.),
                )
                .changed();
            egui::ComboBox::from_id_salt("resolution")
                .selected_text(format!("{} × {}", self.resolution, self.resolution))
                .show_ui(ui, |ui| {
                    for n in [8, 16, 32, 64, 128, 256, 512] {
                        if ui
                            .selectable_label(n == self.resolution, format!("{n} × {n}"))
                            .clicked()
                            && n != self.resolution
                        {
                            b.radius *= n as f32 / self.resolution as f32;
                            self.resample(n);
                            changed = true;
                        }
                    }
                });
        });
        ui.horizontal(|ui| {
            changed |= ui
                .checkbox(&mut self.dyntopo, "Dyntopo")
                .on_hover_text(
                    "Simplify planar patches and refine sculpted areas up to the grid resolution",
                )
                .changed();
            ui.checkbox(&mut b.viewport, "Viewport");
        });
        ui.separator();
        use crate::icons::{BLUE, GOLD, Icon, RED, TEAL, VIOLET};
        let sculpt = [
            ("Raise", Icon::Raise, TEAL),
            ("Lower", Icon::Lower, RED),
            ("Flatten", Icon::Flat, GOLD),
            ("Smooth", Icon::Wave, BLUE),
            ("Sharpen", Icon::Terrain, VIOLET),
            ("Scrape", Icon::Subtract, GOLD),
            ("Terrace", Icon::Steps, GOLD),
            ("Slope", Icon::Curve, TEAL),
            ("Noise", Icon::Particles, VIOLET),
            ("Retopologize", Icon::Cube, BLUE),
        ];
        let deform = [
            ("Pull", Icon::Raise, TEAL),
            ("Push", Icon::Lower, RED),
            ("Swirl", Icon::Rotate, VIOLET),
            ("Wave", Icon::Wave, BLUE),
            ("Dither", Icon::Particles, GOLD),
        ];
        let paint = [
            ("Paint", Icon::Material, TEAL),
            ("Erase", Icon::Subtract, RED),
        ];
        let groups = [&sculpt[..], &deform[..], &paint[..]];
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Sculpt", "Deform", "Paint"].into_iter().enumerate() {
                if ui.selectable_value(&mut b.category, i, name).changed() {
                    b.kind = groups[i][0].0;
                }
            }
        });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(4., 4.);
            let width = (ui.available_width() - 4.) * 0.5;
            for row in groups[b.category].chunks(2) {
                ui.horizontal(|ui| {
                    for &(name, icon, color) in row {
                        let (r, response) =
                            ui.allocate_exact_size(vec2(width, 30.), egui::Sense::click());
                        if response.clicked() {
                            b.kind = name;
                        }
                        let p = ui.painter_at(r);
                        let active = b.kind == name;
                        p.rect_filled(
                            r,
                            5.,
                            color.gamma_multiply(if active {
                                0.25
                            } else if response.hovered() {
                                0.16
                            } else {
                                0.06
                            }),
                        );
                        if active {
                            p.rect_stroke(r, 5., (1., color), egui::StrokeKind::Inside);
                        }
                        crate::icons::paint(
                            ui,
                            egui::Rect::from_center_size(
                                r.left_center() + vec2(14., 0.),
                                egui::Vec2::splat(21.),
                            ),
                            icon,
                            color,
                        );
                        p.text(
                            r.left_center() + vec2(28., 0.),
                            egui::Align2::LEFT_CENTER,
                            name,
                            egui::FontId::proportional(12.),
                            if active { color } else { crate::icons::TEXT },
                        );
                    }
                });
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Footprint");
            for (i, name) in ["Circle", "Square", "Diamond", "Oval"]
                .into_iter()
                .enumerate()
            {
                let (r, response) =
                    ui.allocate_exact_size(egui::Vec2::splat(28.), egui::Sense::click());
                if response.on_hover_text(name).clicked() {
                    b.shape = i;
                }
                let shape = Brush {
                    shape: i,
                    radius: 9.,
                    ..Default::default()
                };
                if b.shape == i {
                    ui.painter().rect_filled(r, 5., TEAL.gamma_multiply(0.2));
                }
                ui.painter().add(egui::Shape::closed_line(
                    (0..32)
                        .map(|k| {
                            r.center() + shape.boundary(k as f32 * std::f32::consts::TAU / 32.)
                        })
                        .collect(),
                    (1.6, if b.shape == i { TEAL } else { C::LIGHT_GRAY }),
                ));
            }
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 134.).clamp(72., 220.);
        let n = self.resolution;
        let side = n + 1;
        ui.add(egui::Slider::new(&mut b.radius, 1.0..=n as f32 * 0.5).text("Radius"));
        if b.kind == "Paint" {
            b.slot = b.slot.min(self.materials.len() as u8);
            crate::palette::menu(
                ui,
                if b.slot == 0 {
                    "Base".to_owned()
                } else {
                    self.materials[b.slot as usize - 1].clone()
                },
                |ui| {
                    if let Some(path) = crate::palette::show(
                        ui,
                        "Terrain material",
                        std::iter::once("Base").chain(catalog.materials.keys().map(String::as_str)),
                    ) {
                        if path == "Base" {
                            b.slot = 0;
                        } else {
                            if self.materials.len() < 32
                                && !self.materials.iter().any(|v| v == path)
                            {
                                self.materials.push(path.into());
                                changed = true;
                            }
                            if let Some(i) = self.materials.iter().position(|v| v == path) {
                                b.slot = i as u8 + 1;
                            }
                        }
                    }
                },
            );
        }
        {
            ui.add(egui::Slider::new(&mut b.strength, 0.1..=16.).text("Strength"));
            ui.add(egui::Slider::new(&mut b.falloff, 0.1..=5.).text("Falloff"));
            if b.kind == "Noise" {
                b.noise.controls(ui);
                if ui
                    .button("Apply noise to terrain")
                    .on_hover_text("Replace all heights with the seamless preview at this strength")
                    .clicked()
                {
                    self.generate(b.noise, b.strength);
                    changed = true;
                }
            }
            if matches!(b.kind, "Flatten" | "Scrape" | "Slope") {
                ui.add(
                    egui::DragValue::new(&mut b.target)
                        .speed(0.1)
                        .prefix("Height  "),
                );
            }
            if matches!(b.kind, "Terrace" | "Wave" | "Slope") {
                ui.add(egui::Slider::new(&mut b.step, 0.1..=5.).text("Step"));
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Material mixer");
            ui.weak(format!("{}/32", self.materials.len()));
        });
        if self.materials.is_empty() {
            ui.weak("Drop a material on the terrain");
        }
        for (i, key) in self.materials.iter().enumerate() {
            let Some(asset) = catalog.materials.get(key) else {
                ui.colored_label(C::RED, key);
                continue;
            };
            ui.push_id(i, |ui| {
                let mut m = self.mixer.get(&i).unwrap_or(asset).clone();
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            b.slot as usize == i + 1,
                            key.rsplit('/')
                                .next()
                                .unwrap_or(key)
                                .trim_end_matches(".mat"),
                        )
                        .on_hover_text(key)
                        .clicked()
                    {
                        b.slot = i as u8 + 1;
                        b.category = 2;
                        b.kind = "Paint";
                    }
                    if self.mixer.contains_key(&i) && ui.small_button("Reset").clicked() {
                        self.mixer.remove(&i);
                        m = asset.clone();
                        changed = true;
                    }
                });
                if b.slot as usize != i + 1 {
                    return;
                }
                let mut edit = false;
                for (title, v, min, max) in [
                    ("Tiling", &mut m.tiling, 0.01, 32.),
                    ("Roughness", &mut m.roughness, 0., 1.),
                    ("Metalness", &mut m.metalness, 0., 1.),
                    ("Height", &mut m.displacement, -3., 3.),
                    ("Motion", &mut m.motion, -5., 5.),
                    ("Opacity", &mut m.opacity, 0., 1.),
                    ("Emission", &mut m.intensity, 0., 10.),
                ] {
                    edit |= ui
                        .add(
                            egui::Slider::new(v, min..=max)
                                .clamping(egui::SliderClamping::Edits)
                                .text(title),
                        )
                        .changed();
                }
                edit |= ui.color_edit_button_rgb(&mut m.emissive).changed();
                ui.collapsing("Maps", |ui| {
                    for slot in crate::material::MAPS {
                        let mut image = m.maps.get(slot).cloned();
                        if crate::ui_assets::asset_choice(
                            ui,
                            slot,
                            &mut image,
                            catalog.images.iter(),
                        ) {
                            if let Some(path) = image {
                                m.maps.insert(slot.into(), path);
                            } else {
                                m.maps.remove(slot);
                            }
                            edit = true;
                        }
                    }
                });
                if edit {
                    self.mixer.insert(i, m);
                    changed = true;
                }
            });
        }
        ui.separator();
        ui.strong("Height map");
        let (rect, response) = ui.allocate_exact_size(
            egui::Vec2::splat(ui.available_width().min(360.)),
            egui::Sense::click_and_drag(),
        );
        let unit = rect.width() / n as f32;
        let stride = n.div_ceil(64);
        if ui.is_rect_visible(rect) {
            for z in (0..n).step_by(stride) {
                for x in (0..n).step_by(stride) {
                    let k = z * side + x;
                    let c = z * n + x;
                    let h = self.heights[k];
                    let shade = (120.
                        + h * 6.
                        + (h - self.heights[k + 1]) * 65.
                        + (h - self.heights[k + side]) * 36.)
                        .clamp(35., 210.) as u8;
                    let color = if self.water && h < self.level {
                        C::from_rgb(35, 111, 170)
                    } else if self.grass[c] {
                        C::from_rgb(62, shade, 68)
                    } else {
                        let p = (z * EDGE / n) * EDGE + x * EDGE / n;
                        let mut rgb = [shade as f32, shade as f32 + 9., shade as f32 + 14.];
                        let base = rgb;
                        for (layer, w) in self.weights.iter().enumerate() {
                            let tint = [
                                ((layer as u8 + 1).wrapping_mul(73)) as f32,
                                shade as f32,
                                155.,
                            ];
                            for i in 0..3 {
                                rgb[i] += (tint[i] - base[i]) * w[p] as f32 / 255.;
                            }
                        }
                        C::from_rgb(rgb[0] as u8, rgb[1] as u8, rgb[2] as u8)
                    };
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            rect.min + vec2(x as f32, z as f32) * unit,
                            egui::Vec2::splat(unit * stride as f32 + 0.5),
                        ),
                        0.,
                        color,
                    );
                }
            }
            if let Some(p) = response
                .hover_pos()
                .or_else(|| response.interact_pointer_pos())
                .filter(|p| rect.contains(*p))
            {
                ui.painter_at(rect).add(egui::Shape::closed_line(
                    (0..64)
                        .map(|i| p + b.boundary(i as f32 * std::f32::consts::TAU / 64.) * unit)
                        .collect(),
                    (1.5, crate::icons::TEAL),
                ));
                if response.dragged() || response.clicked() {
                    let pos = (p - rect.min) / unit;
                    self.dab(
                        &b,
                        pos.x,
                        pos.y,
                        b.strength * ui.input(|i| i.stable_dt.clamp(0.008, 0.06)),
                    );
                    changed = true;
                    ui.ctx().request_repaint();
                }
            }
        }
        ui.data_mut(|d| d.insert_temp(key, b));
        changed
    }
}
#[derive(Clone)]
struct Brush {
    shape: usize,
    category: usize,
    noise: Noise,
    viewport: bool,
    kind: &'static str,
    radius: f32,
    strength: f32,
    falloff: f32,
    target: f32,
    step: f32,
    slot: u8,
}
impl Brush {
    fn distance(&self, delta: egui::Vec2) -> f32 {
        let d = delta.abs();
        match self.shape {
            1 => d.max_elem(),
            2 => d.x + d.y,
            3 => d.x.hypot(d.y * 2.),
            _ => d.length(),
        }
    }
    fn boundary(&self, angle: f32) -> egui::Vec2 {
        let d = egui::Vec2::angled(angle);
        d * (self.radius / self.distance(d))
    }
}
impl Default for Brush {
    fn default() -> Self {
        Self {
            shape: 0,
            category: 0,
            noise: Noise::default(),
            viewport: true,
            kind: "Raise",
            radius: 6.,
            strength: 3.,
            falloff: 1.6,
            target: 0.,
            step: 1.,
            slot: 0,
        }
    }
}
type Layers = Vec<(u8, Arc<MeshData>)>;
struct CachedTerrain {
    terrain: Terrain,
    surfaces: Vec<Surface>,
    meshes: Layers,
    masks: Vec<crate::renderer::overlay::Layer>,
    base: Option<usize>,
}
#[derive(Default)]
pub struct Cache(HashMap<u32, CachedTerrain>);
impl Cache {
    pub fn append(
        &mut self,
        entities: &[SceneEntity],
        items: &mut Vec<EngineRenderItem>,
        renderer: &mut Renderer,
        assets: &AssetManager,
        catalog: &Catalog,
        local: &mut HashMap<String, Material>,
    ) -> Result<()> {
        self.0.retain(|id, _| {
            entities
                .iter()
                .any(|e| e.id == *id && e.components.terrain.is_some())
        });
        for e in entities {
            let Some(t) = &e.components.terrain else {
                continue;
            };
            if !crate::project::visible(entities, e) {
                continue;
            }
            let surfaces = t
                .materials
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    t.mixer
                        .get(&i)
                        .or_else(|| catalog.materials.get(k))
                        .map_or(Surface::Standard, |m| m.surface)
                })
                .collect::<Vec<_>>();
            let name = |i: usize| format!("runtime:terrain:{}:{i}.mat", e.id);
            let material = |i: usize| {
                if t.mixer.contains_key(&i) {
                    name(i)
                } else {
                    t.materials[i].clone()
                }
            };
            for (&i, m) in &t.mixer {
                local.insert(name(i), m.clone());
            }
            if self
                .0
                .get(&e.id)
                .is_none_or(|old| &old.terrain != t || old.surfaces != surfaces)
            {
                t.validate()?;
                let previous = self.0.get(&e.id);
                let special = surfaces.iter().any(|m| matches!(m, Surface::Water));
                let meshes = previous
                    .filter(|c| {
                        let old = &c.terrain;
                        old.heights == t.heights
                            && old.size == t.size
                            && old.grass == t.grass
                            && old.dyntopo == t.dyntopo
                            && c.surfaces == surfaces
                            && (!special || old.weights == t.weights)
                    })
                    .map_or_else(|| t.meshes(&surfaces), |c| c.meshes.clone());
                let mut base = None;
                let masks = terrain_weights::masks(&t.weights)
                    .into_iter()
                    .enumerate()
                    .filter(|(i, map)| {
                        if matches!(surfaces[*i], Surface::Water) {
                            return false;
                        }
                        if map.iter().all(|w| *w == 255)
                            && (surfaces[*i] != Surface::Grass
                                || t.weights[*i].iter().all(|w| *w == 255))
                        {
                            base = Some(*i);
                            return false;
                        }
                        map.iter().any(|w| *w != 0)
                    })
                    .map(|(i, map)| {
                        crate::renderer::overlay::Layer::paint(
                            i as u8,
                            map,
                            t.size,
                            (surfaces[i] == Surface::Grass).then(|| Arc::new(t.weights[i].clone())),
                        )
                    })
                    .collect();
                self.0.insert(
                    e.id,
                    CachedTerrain {
                        terrain: t.clone(),
                        surfaces,
                        meshes,
                        masks,
                        base,
                    },
                );
            }
            let cache = &self.0[&e.id];
            for (key, surface) in [
                ("terrain:water", Surface::Water),
                ("terrain:grass", Surface::Grass),
            ] {
                let needed = match surface {
                    Surface::Grass => cache.meshes.iter().any(|(i, _)| *i == 255),
                    _ => t.water,
                };
                if needed && !renderer.has_material(key) {
                    renderer.install_material(
                        key,
                        renderer.prepare_material(
                            assets,
                            key,
                            &Material {
                                surface,
                                ..Default::default()
                            },
                        )?,
                    )
                }
            }
            for (layer, mesh) in &cache.meshes {
                let material = match layer {
                    0 => cache.base.map(material),
                    255 => Some("terrain:grass".into()),
                    i => Some(material(*i as usize - 1)),
                };
                items.push(EngineRenderItem {
                    layer: None,
                    decal: false,
                    id: e.id,
                    mesh_kind: format!("runtime:terrain:{}:{layer}", e.id),
                    mesh_data: Some(mesh.clone()),
                    appearance: Appearance {
                        material,
                        tint: if *layer == 0 && cache.base.is_none() {
                            [0.48, 0.65, 0.31]
                        } else {
                            [1.; 3]
                        },
                        ..Default::default()
                    },
                    transform: e.transform,
                });
            }
            for layer in &cache.masks {
                if !cache.meshes.iter().any(|(l, _)| *l == 0) {
                    continue;
                }
                items.push(EngineRenderItem {
                    layer: Some(layer.clone()),
                    decal: false,
                    id: e.id,
                    mesh_kind: format!("runtime:terrain:{}:0", e.id),
                    mesh_data: None,
                    appearance: Appearance {
                        material: Some(material(layer.slot as usize)),
                        tint: [1.; 3],
                        ..Default::default()
                    },
                    transform: e.transform,
                });
            }
            if t.water {
                let mut transform = e.transform;
                transform.position[1] += t.level * transform.scale[1];
                transform.scale[0] *= t.size * 0.5;
                transform.scale[2] *= t.size * 0.5;
                items.push(EngineRenderItem {
                    layer: None,
                    decal: false,
                    id: e.id,
                    mesh_kind: "plane".into(),
                    mesh_data: None,
                    appearance: Appearance {
                        material: Some("terrain:water".into()),
                        ..Default::default()
                    },
                    transform,
                });
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_paint_converts_once_and_roundtrips() -> Result<()> {
        let old = (0..N * N).map(|k| 1 + (k % 2) as u8).collect::<Vec<_>>();
        let data = serde_json::json!({"terrain":{"materials":["a.mat","b.mat"],"paint":old}});
        let c: crate::project::Components = serde_json::from_value(data)?;
        let t = c.terrain.as_ref().unwrap();
        assert_eq!(t.weights.len(), 2);
        assert!(t.weights[0].iter().any(|v| *v > 0 && *v < 255));
        assert!(
            t.weights[0]
                .iter()
                .zip(&t.weights[1])
                .all(|(a, b)| *a as u16 + *b as u16 == 255)
        );
        let encoded = serde_json::to_value(&c)?;
        assert!(encoded["terrain"].get("paint").is_none());
        let next: crate::project::Components = serde_json::from_value(encoded)?;
        assert_eq!(next.terrain, c.terrain);
        Ok(())
    }
    #[test]
    fn adaptive_grid_and_drops_preserve_unrelated_weights() -> Result<()> {
        let mut t = Terrain {
            dyntopo: true,
            ..Default::default()
        };
        t.resample(128);
        let flat = t.meshes(&[])[0].1.indices.len();
        t.dab(&Brush::default(), 64., 64., 1.);
        assert!(t.meshes(&[])[0].1.indices.len() > flat);
        assert!(t.drop_material(vec2(10., 10.), "a.mat"));
        t.materials.push("b.mat".into());
        t.dab(
            &Brush {
                kind: "Paint",
                slot: 2,
                ..Default::default()
            },
            64.,
            64.,
            1.,
        );
        let original = t.weights.clone();
        assert!(t.drop_material(vec2(64., 64.), "c.mat"));
        assert_eq!(t.materials, ["a.mat", "c.mat"]);
        assert_eq!(original, t.weights);
        t.mixer.insert(
            1,
            Material {
                tiling: 3.,
                ..Default::default()
            },
        );
        let loaded: Terrain = serde_json::from_value(serde_json::to_value(&t)?)?;
        assert_eq!(loaded.mixer, t.mixer);
        assert!(t.drop_center("b.mat"));
        assert!(t.mixer.is_empty());
        // Grass uses the continuous paint mask on the base mesh. Only water splits geometry.
        assert_eq!(t.meshes(&[Surface::Standard, Surface::Grass]).len(), 1);
        assert_eq!(t.meshes(&[Surface::Standard, Surface::Water]).len(), 2);
        t.validate()
    }
    #[test]
    fn high_resolution_picking_handles_grid_edges_and_reverse_rays() {
        let mut t = Terrain::default();
        t.resample(512);
        for (x, z) in [
            (0., 0.),
            (16., 16.),
            (-16., 16.),
            (-16., -16.),
            (8.25, 4.125),
        ] {
            for (dx, dz) in [(0., 0.), (1., 0.), (-1., 1.), (0., -1.), (2., -3.)] {
                assert_eq!(
                    t.hit(
                        [x - 5. * dx, 5., z - 5. * dz],
                        [dx, -1., dz],
                        Default::default()
                    ),
                    Some((5., vec2(256. + 16. * x, 256. + 16. * z)))
                );
            }
        }
        assert!(
            t.hit([17., 5., 0.], [0., -1., 0.], Default::default())
                .is_none()
        );
    }
    #[test]
    fn brush_footprint_matches_the_preview() {
        for shape in 0..4 {
            let brush = Brush {
                shape,
                ..Default::default()
            };
            for k in 0..30 {
                assert!((brush.distance(brush.boundary(k as f32)) - brush.radius).abs() < 0.0001);
            }
            let mut t = Terrain::default();
            t.dab(&brush, 10., 10., 1.);
            assert_eq!(t.heights[14 * SIDE + 14] > 0., shape < 2);
        }
    }
    #[test]
    fn terrain_brush_and_layers() {
        let mut t = Terrain::default();
        assert_eq!(
            t.hit([0., 5., 0.], [0., -1., 0.], Default::default()),
            Some((5., vec2(32., 32.)))
        );
        let mut b = Brush::default();
        t.dab(&b, 32., 32., 1.);
        assert_eq!(t.heights[32 * SIDE + 32], 1.);
        t.grass[32 * N + 32] = true;
        t.materials.push("sand.mat".into());
        b.slot = 1;
        b.kind = "Paint";
        t.dab(&b, 8., 8., 1.);
        let layers = t.meshes(&[]);
        assert_eq!(layers.len(), 2);
        assert!(t.weights[0].iter().any(|v| *v > 0 && *v < 255));
        for (_, m) in layers {
            m.validate().unwrap();
            assert!(m.vertices.iter().all(|v| v.normal[1] > 0.));
        }
        t.heights.clear();
        assert!(t.validate().is_err());
    }
}
