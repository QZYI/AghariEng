use crate::material::Catalog;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
type V3 = [f32; 3];
type V4 = [f32; 4];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Value {
    Constant(f32),
    Range([f32; 2]),
    Curve { curve: Vec<[f32; 2]> },
}
impl Value {
    pub fn sample(&self, t: f32) -> [f32; 2] {
        match self {
            Self::Constant(x) => [*x; 2],
            Self::Range(v) => *v,
            Self::Curve { curve } => {
                let hi = curve.partition_point(|p| p[0] < t);
                let a = curve[hi.saturating_sub(1)];
                let b = curve[hi.min(curve.len() - 1)];
                [a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]).max(1e-8); 2]
            }
        }
    }
    pub fn max(&self) -> f32 {
        match self {
            Self::Constant(x) => *x,
            Self::Range(r) => r[0].max(r[1]),
            Self::Curve { curve } => curve.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max),
        }
    }
    fn valid(&self) -> bool {
        match self {
            Self::Constant(n) => n.is_finite(),
            Self::Range(v) => v.iter().all(|n| n.is_finite()) && v[1] >= v[0],
            Self::Curve { curve } => {
                (2..=64).contains(&curve.len())
                    && curve
                        .iter()
                        .all(|[x, y]| (0.0..=1.).contains(x) && y.is_finite())
                    && curve.windows(2).all(|p| p[0][0] < p[1][0])
            }
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Burst {
    pub time: f32,
    pub count: u32,
    pub cycles: u32,
    pub interval: f32,
}
impl Default for Burst {
    fn default() -> Self {
        Self {
            time: 0.,
            count: 32,
            cycles: 1,
            interval: 1.,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Field {
    pub position: V3,
    pub strength: f32,
    pub falloff: f32,
}
impl Default for Field {
    fn default() -> Self {
        Self {
            position: [0., 1., 0.],
            strength: 2.,
            falloff: 1.,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "PascalCase", deny_unknown_fields)]
pub struct System {
    pub emission_mode: String,
    pub emission_shape: String,
    pub shape_radius: f32,
    pub shape_size: V3,
    pub shape_angle: f32,
    pub emission_mesh: String,
    pub rate: f32,
    pub duration: f32,
    pub burst_count: u32,
    pub bursts: Vec<Burst>,
    pub prewarm: bool,
    pub max_particles: u32,
    pub seed: u32,
    pub randomness: f32,
    pub lifetime: Value,
    pub particle_size: Value,
    pub start_speed: Value,
    pub start_rotation: Value,
    pub spread: Value,
    pub inherit_velocity: Value,
    pub opacity: Value,
    pub gravity: V3,
    pub acceleration: V3,
    pub drag: f32,
    pub turbulence: f32,
    pub swirling: f32,
    pub orbital_velocity: V3,
    pub attractors: Vec<Field>,
    pub repulsors: Vec<Field>,
    pub texture: Option<String>,
    pub color_over_lifetime: Vec<V4>,
    pub size_over_lifetime: Value,
    pub speed_over_lifetime: Value,
    pub opacity_over_lifetime: Value,
    pub rotation_over_lifetime: Value,
    pub blend_mode: String,
    pub erosion_strength: f32,
    pub erosion_map: Option<String>,
    pub erosion_edge_width: f32,
    pub erosion_edge_color: V4,
    pub erosion_scroll: [f32; 2],
    pub erosion_softness: f32,
    pub warping_amount: f32,
    pub warping_scale: f32,
    pub warping_speed: f32,
    pub warping_map: Option<String>,
    pub warping_axis: [f32; 2],
    pub playing: bool,
    pub time: f32,
    pub stop_time: Option<f32>,
    pub cleared: bool,
    pub velocity: V3,
}
impl Default for System {
    fn default() -> Self {
        use Value::*;
        Self {
            emission_mode: "VolumeEmission".into(),
            emission_shape: "Cone".into(),
            shape_radius: 0.38,
            shape_size: [2., 1., 2.],
            shape_angle: 15.,
            emission_mesh: "sphere".into(),
            rate: 220.,
            duration: 0.,
            burst_count: 0,
            bursts: vec![],
            prewarm: true,
            max_particles: 4096,
            seed: 42,
            randomness: 1.,
            lifetime: Range([1., 2.]),
            particle_size: Range([0.06, 0.17]),
            start_speed: Range([1., 2.]),
            start_rotation: Range([0., std::f32::consts::TAU]),
            spread: Constant(7.),
            inherit_velocity: Constant(0.),
            opacity: Constant(0.83),
            gravity: [0., -0.65, 0.],
            acceleration: [0.; 3],
            drag: 0.12,
            turbulence: 0.26,
            swirling: 0.,
            orbital_velocity: [0.; 3],
            attractors: vec![],
            repulsors: vec![],
            texture: None,
            color_over_lifetime: vec![
                [1., 0.96, 0.62, 1.],
                [1., 0.21, 0.015, 0.9],
                [0.65, 0.04, 0.004, 0.],
            ],
            size_over_lifetime: Curve {
                curve: vec![[0., 0.6], [0.25, 1.], [1., 0.1]],
            },
            speed_over_lifetime: Constant(1.),
            opacity_over_lifetime: Constant(1.),
            rotation_over_lifetime: Constant(0.),
            blend_mode: "Add".into(),
            erosion_strength: 0.,
            erosion_map: None,
            erosion_edge_width: 0.08,
            erosion_edge_color: [1., 0.75, 0.28, 1.],
            erosion_scroll: [0., 0.2],
            erosion_softness: 0.04,
            warping_amount: 0.,
            warping_scale: 1.,
            warping_speed: 1.,
            warping_map: None,
            warping_axis: [1., 1.],
            playing: true,
            time: 0.,
            stop_time: None,
            cleared: false,
            velocity: [0.; 3],
        }
    }
}
pub const PRESETS: [&str; 5] = ["Fire", "Smoke", "Sparks", "Magic", "Rain"];
pub const MODES: [&str; 3] = ["FixedEmission", "VolumeEmission", "SurfaceEmission"];
pub const SHAPES: [&str; 7] = [
    "Point",
    "Sphere",
    "Hemisphere",
    "Box",
    "Cone",
    "Circle",
    "Mesh",
];
pub const BLENDS: [&str; 3] = ["Alpha", "Add", "Multiply"];
impl System {
    pub fn preset(name: &str) -> Self {
        use Value::*;
        let mut s = Self::default();
        match name {
            "Smoke" => {
                s.blend_mode = "Alpha".into();
                s.rate = 42.;
                s.lifetime = Range([2., 3.]);
                s.start_speed = Range([0.7, 1.1]);
                s.gravity = [0.; 3];
                s.particle_size = Range([0.65, 1.4]);
                s.size_over_lifetime = Curve {
                    curve: vec![[0., 0.2], [1., 1.4]],
                };
                s.warping_amount = 0.17;
                s.color_over_lifetime = vec![
                    [0.07, 0.08, 0.11, 0.65],
                    [0.3, 0.37, 0.47, 0.33],
                    [0.7, 0.76, 0.81, 0.],
                ];
            }
            "Sparks" => {
                s.rate = 400.;
                s.emission_shape = "Hemisphere".into();
                s.shape_radius = 0.1;
                s.start_speed = Range([1., 6.]);
                s.particle_size = Range([0.015, 0.065]);
                s.gravity = [0., -6., 0.];
                s.burst_count = 256;
            }
            "Magic" => {
                s.emission_mode = "SurfaceEmission".into();
                s.emission_shape = "Sphere".into();
                s.shape_radius = 1.35;
                s.start_speed = Range([0.01, 0.1]);
                s.gravity = [0.; 3];
                s.swirling = 2.1;
                s.orbital_velocity = [0.6, 0.2, 0.1];
                s.color_over_lifetime = vec![
                    [0.1, 0.97, 1., 1.],
                    [0.25, 0.24, 1., 1.],
                    [0.92, 0.08, 1., 0.],
                ];
            }
            "Rain" => {
                s.emission_shape = "Box".into();
                s.shape_size = [12., 8., 8.];
                s.spread = Constant(0.);
                s.particle_size = Range([0.014, 0.045]);
                s.rate = 6500.;
                s.max_particles = 18000;
                s.start_speed = Constant(-5.);
                s.turbulence = 0.;
                s.acceleration = [1., -5., 0.];
                s.color_over_lifetime = vec![[0.4, 0.65, 0.9, 0.9], [0.5, 0.78, 1., 0.2]];
                s.blend_mode = "Alpha".into();
            }
            _ => {}
        }
        s
    }
    pub fn curves(&self) -> [&Value; 11] {
        [
            &self.lifetime,
            &self.particle_size,
            &self.start_speed,
            &self.start_rotation,
            &self.spread,
            &self.inherit_velocity,
            &self.opacity,
            &self.size_over_lifetime,
            &self.speed_over_lifetime,
            &self.opacity_over_lifetime,
            &self.rotation_over_lifetime,
        ]
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            MODES.contains(&self.emission_mode.as_str())
                && SHAPES.contains(&self.emission_shape.as_str())
                && BLENDS.contains(&self.blend_mode.as_str()),
            "Unknown particle mode, shape or blend"
        );
        ensure!(
            (1..=250000).contains(&self.max_particles)
                && (0.0..=1e6).contains(&self.rate)
                && self.duration >= 0.
                && self.time >= 0.
                && self.shape_radius >= 0.
                && self.shape_size.iter().all(|x| *x >= 0.)
                && self.drag >= 0.
                && (0.0..=1.).contains(&self.randomness),
            "Invalid particle emission parameters"
        );
        ensure!(
            self.curves().iter().all(|v| v.valid())
                && match &self.lifetime {
                    Value::Curve { curve } => curve.iter().all(|p| p[1] > 0.),
                    v => v.sample(0.)[0] > 0.,
                }
                && self.lifetime.max() <= 3600.,
            "Invalid particle range or curve"
        );
        ensure!(
            (1..=32).contains(&self.color_over_lifetime.len())
                && self
                    .color_over_lifetime
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite()),
            "Expected 1 to 32 RGBA stops"
        );
        ensure!(
            self.bursts.len() <= 16
                && self.bursts.iter().all(|b| b.time >= 0.
                    && b.cycles > 0
                    && b.cycles <= 1024
                    && b.interval >= 0.
                    && b.count <= 250000)
                && self.burst_count <= 250000,
            "Invalid particle bursts"
        );
        ensure!(
            self.attractors.len() + self.repulsors.len() <= 16
                && self
                    .attractors
                    .iter()
                    .chain(&self.repulsors)
                    .all(|f| f.falloff >= 0. && f.strength >= 0.),
            "Invalid particle force fields"
        );
        Ok(())
    }
    pub fn material(&self) -> crate::material::Material {
        let mut m = crate::material::Material::default();
        for (slot, key) in [
            ("ColorMap", &self.texture),
            ("RoughnessMap", &self.erosion_map),
            ("MetalnessMap", &self.warping_map),
        ] {
            if let Some(key) = key {
                m.maps.insert(slot.into(), key.clone());
            }
        }
        m
    }
}

use crate::icons::{self, Icon, TEAL, VIOLET};
use egui::{DragValue, Slider, Ui};
fn scalar(ui: &mut Ui, label: &str, v: &mut f32, min: f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(DragValue::new(v).speed(0.02).range(min..=1e6))
            .on_hover_text("Drag to adjust or click to type");
    });
}
fn vector(ui: &mut Ui, label: &str, v: &mut [f32], min: f32) {
    ui.label(label);
    ui.horizontal_wrapped(|ui| {
        for (i, x) in v.iter_mut().enumerate() {
            ui.add(
                DragValue::new(x)
                    .range(min..=1e6)
                    .speed(0.02)
                    .prefix(["X ", "Y ", "Z "][i]),
            );
        }
    });
}
fn choice(ui: &mut Ui, label: &str, v: &mut String, choices: &[&str]) {
    egui::ComboBox::from_label(label)
        .selected_text(v.as_str())
        .show_ui(ui, |ui| {
            for &s in choices {
                ui.selectable_value(v, s.to_string(), s);
            }
        });
}
fn curve_widget(ui: &mut Ui, curve: &mut Vec<[f32; 2]>, min: f32, max: f32) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(
            (ui.available_width() - ui.spacing().scroll.bar_width - 10.).max(1.),
            86.,
        ),
        egui::Sense::click(),
    );
    let rect = rect.shrink(7.);
    let lo = curve.iter().map(|p| p[1]).fold(0., f32::min);
    let hi = curve.iter().map(|p| p[1]).fold(1., f32::max);
    let range = hi - lo;
    let pos = |[t, y]: [f32; 2]| rect.lerp_inside(egui::vec2(t, 1. - (y - lo) / range));
    let coord = |p: egui::Pos2| {
        [
            (p.x - rect.left()) / rect.width(),
            (lo + (rect.bottom() - p.y) * range / rect.height()).clamp(min, max),
        ]
    };
    let d = ui.painter();
    d.rect_filled(rect, 3., ui.visuals().extreme_bg_color);
    for i in 1..4 {
        d.vline(
            rect.left() + rect.width() * i as f32 / 4.,
            rect.y_range(),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
    }
    for pair in curve.windows(2) {
        d.line_segment([pos(pair[0]), pos(pair[1])], (1.7, TEAL));
    }
    if response.double_clicked()
        && curve.len() < 64
        && let Some(p) = response.interact_pointer_pos()
    {
        let q = coord(p);
        if (0.0..1.0).contains(&q[0]) && curve.iter().all(|v| (v[0] - q[0]).abs() > 0.001) {
            curve.insert(curve.partition_point(|v| v[0] < q[0]), q);
        }
    }
    response.on_hover_text("Double-click to add a key. Drag keys or right-click to remove.");
    let mut remove = None;
    for i in 0..curve.len() {
        let pt = pos(curve[i]);
        let key = ui.interact(
            egui::Rect::from_center_size(pt, egui::Vec2::splat(11.)),
            ui.scope_id().with(i),
            egui::Sense::click_and_drag(),
        );
        ui.painter()
            .circle_filled(pt, 4., if key.hovered() { VIOLET } else { TEAL });
        if key.dragged()
            && let Some(p) = key.interact_pointer_pos()
        {
            let [t, y] = coord(p);
            let low = if i == 0 { 0. } else { curve[i - 1][0] + 0.0001 };
            let high = if i + 1 == curve.len() {
                1.
            } else {
                curve[i + 1][0] - 0.0001
            };
            if low <= high {
                curve[i] = [t.clamp(low, high), y];
            }
        }
        let [t, v] = curve[i];
        key.on_hover_text(format!("{t:.3} / {v:.3}"))
            .context_menu(|ui| {
                ui.add(
                    DragValue::new(&mut curve[i][1])
                        .range(min..=max)
                        .speed(0.01),
                );
                if ui
                    .add_enabled(curve.len() > 2, egui::Button::new("Remove key"))
                    .clicked()
                {
                    remove = Some(i);
                    ui.close();
                }
            });
    }
    if let Some(i) = remove {
        curve.remove(i);
    }
}
fn angle_parameter(ui: &mut Ui, name: &str, v: &mut Value) {
    let convert = |v: &mut Value, op: fn(f32) -> f32| match v {
        Value::Constant(x) => *x = op(*x),
        Value::Range(r) => *r = r.map(op),
        Value::Curve { curve } => {
            for p in curve {
                p[1] = op(p[1]);
            }
        }
    };
    let mut degrees = v.clone();
    convert(&mut degrees, f32::to_degrees);
    let before = degrees.clone();
    parameter(ui, name, &mut degrees);
    if degrees != before {
        convert(&mut degrees, f32::to_radians);
        *v = degrees;
    }
}
fn parameter(ui: &mut Ui, name: &str, v: &mut Value) {
    let (min, max) = if name == "Lifetime" {
        (0.001, 3600.)
    } else {
        (-1e6, 1e6)
    };
    ui.push_id(name, |ui| {
        ui.horizontal(|ui| {
            icons::mark(ui, Icon::Curve, TEAL);
            ui.label(name);
            let mode = match v {
                Value::Constant(_) => "Constant",
                Value::Range(_) => "Range",
                Value::Curve { .. } => "Curve",
            };
            ui.menu_button(mode, |ui| {
                let [a, b] = v.sample(0.);
                for (title, value) in [
                    ("Constant", Value::Constant(a)),
                    ("Range", Value::Range([a, b])),
                    (
                        "Curve",
                        Value::Curve {
                            curve: vec![[0., a], [1., b]],
                        },
                    ),
                ] {
                    if ui.selectable_label(title == mode, title).clicked() {
                        *v = value;
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Choose how this value changes");
        });
        match v {
            Value::Constant(x) => {
                ui.add(DragValue::new(x).speed(0.01).range(min..=max));
            }
            Value::Range([a, b]) => {
                ui.horizontal(|ui| {
                    ui.add(DragValue::new(a).prefix("Min ").speed(0.01).range(min..=*b));
                    ui.add(DragValue::new(b).prefix("Max ").speed(0.01).range(*a..=max));
                });
            }
            Value::Curve { curve } => curve_widget(ui, curve, min, max),
        }
    });
}
impl System {
    fn presets(&mut self, ui: &mut Ui) {
        for name in PRESETS {
            if ui
                .button(name)
                .on_hover_text("Replace these settings and restart preview")
                .clicked()
            {
                *self = Self::preset(name);
                self.time = f32::EPSILON;
                ui.close();
            }
        }
    }
    pub fn editor(&mut self, ui: &mut Ui, id: u32, catalog: &Catalog) -> bool {
        let old = self.clone();
        let mut time = if self.playing {
            ui.data(|d| d.get_temp::<f32>(egui::Id::unique(("particle_time", id))))
                .unwrap_or(self.time)
        } else {
            self.time
        };
        ui.horizontal(|ui| {
            icons::mark(ui, Icon::Particles, VIOLET);
            ui.strong("Particles")
                .on_hover_text("GPU preview in the scene viewport")
                .context_menu(|ui| self.presets(ui));
            ui.menu_button("Presets", |ui| self.presets(ui));
        });
        ui.horizontal(|ui| {
            if icons::button(ui, Icon::Play, "Play from current time", self.playing, TEAL) {
                self.cleared = false;
                self.playing = true;
                self.stop_time = None;
            }
            if ui
                .selectable_label(!self.playing && !self.cleared, "Pause")
                .on_hover_text("Freeze the preview clock")
                .clicked()
            {
                self.playing = false;
                self.time = time;
            }
            if icons::button(ui, Icon::Stop, "Stop and clear", self.cleared, icons::RED) {
                self.playing = false;
                self.time = 0.;
                self.cleared = true;
            }
            if icons::button(ui, Icon::Rotate, "Restart with the same seed", false, TEAL) {
                self.time = if self.time == 0. { f32::EPSILON } else { 0. };
                self.playing = true;
                self.stop_time = None;
                self.cleared = false;
            }
            ui.monospace(format!("{time:.2} s"));
        });
        let end = (self.duration + self.lifetime.max())
            .max(10.)
            .max(time.ceil());
        if ui
            .add(
                Slider::new(&mut time, 0.0..=end)
                    .text("Seek")
                    .show_value(false),
            )
            .on_hover_text("Scrub in seconds and pause")
            .changed()
        {
            self.time = time;
            self.playing = false;
            self.cleared = false;
            self.stop_time = None;
        }
        ui.collapsing("Emission", |ui| {
            choice(ui, "Mode", &mut self.emission_mode, &MODES);
            choice(ui, "Shape", &mut self.emission_shape, &SHAPES);
            if self.emission_shape == "Mesh" {
                crate::palette::menu(ui, self.emission_mesh.clone(), |ui| {
                    if let Some(name) = crate::palette::show(
                        ui,
                        "Emission mesh",
                        ["cube", "sphere", "plane", "torus", "cylinder"]
                            .into_iter()
                            .chain(catalog.meshes.iter().map(String::as_str)),
                    ) {
                        self.emission_mesh = name.into();
                    }
                });
            }
            scalar(ui, "Radius", &mut self.shape_radius, 0.);
            vector(ui, "Size", &mut self.shape_size, 0.);
            scalar(ui, "Cone angle", &mut self.shape_angle, 0.);
            scalar(ui, "Particles / s", &mut self.rate, 0.);
            scalar(ui, "Duration (0 loops)", &mut self.duration, 0.);
            ui.add(
                DragValue::new(&mut self.max_particles)
                    .range(1..=250000)
                    .prefix("Capacity "),
            );
            ui.add(DragValue::new(&mut self.seed).prefix("Seed "));
            ui.add(Slider::new(&mut self.randomness, 0.0..=1.).text("Randomness"));
            ui.checkbox(&mut self.prewarm, "Prewarm");
            ui.add(
                DragValue::new(&mut self.burst_count)
                    .range(0..=250000)
                    .prefix("Initial burst "),
            );
            self.bursts.retain_mut(|b| {
                ui.separator();
                scalar(ui, "Time", &mut b.time, 0.);
                ui.add(
                    DragValue::new(&mut b.count)
                        .range(0..=250000)
                        .prefix("Count "),
                );
                ui.add(
                    DragValue::new(&mut b.cycles)
                        .range(1..=1024)
                        .prefix("Cycles "),
                );
                scalar(ui, "Interval", &mut b.interval, 0.);
                !icons::button(ui, Icon::Trash, "Remove burst", false, icons::RED)
            });
            if self.bursts.len() < 16 && ui.button("+ Burst").clicked() {
                self.bursts.push(Burst::default());
            }
        });
        ui.collapsing("Start state", |ui| {
            parameter(ui, "Lifetime", &mut self.lifetime);
            parameter(ui, "Size", &mut self.particle_size);
            parameter(ui, "Speed", &mut self.start_speed);
            angle_parameter(ui, "Rotation °", &mut self.start_rotation);
            parameter(ui, "Spread", &mut self.spread);
            parameter(ui, "Inherit velocity", &mut self.inherit_velocity);
            parameter(ui, "Opacity", &mut self.opacity);
        });
        ui.collapsing("Forces", |ui| {
            vector(ui, "Gravity", &mut self.gravity, -1e6);
            vector(ui, "Acceleration", &mut self.acceleration, -1e6);
            scalar(ui, "Drag", &mut self.drag, 0.);
            scalar(ui, "Turbulence", &mut self.turbulence, 0.);
            scalar(ui, "Swirl", &mut self.swirling, -1e6);
            let mut orbit = self.orbital_velocity.map(f32::to_degrees);
            let before = orbit;
            vector(ui, "Orbit °/s", &mut orbit, -1e6);
            if orbit != before {
                self.orbital_velocity = orbit.map(f32::to_radians);
            }
            let mut fields = self.attractors.len() + self.repulsors.len();
            for (name, items) in [
                ("Attractor", &mut self.attractors),
                ("Repulsor", &mut self.repulsors),
            ] {
                items.retain_mut(|f| {
                    ui.separator();
                    vector(ui, name, &mut f.position, -1e6);
                    scalar(ui, "Strength", &mut f.strength, 0.);
                    scalar(ui, "Falloff", &mut f.falloff, 0.);
                    !icons::button(ui, Icon::Trash, "Remove field", false, icons::RED)
                });
                if fields < 16 && ui.button(format!("+ {name}")).clicked() {
                    items.push(Field::default());
                    fields += 1;
                }
            }
        });
        ui.collapsing("Appearance and lifetime", |ui| {
            crate::ui_assets::asset_choice(ui, "Texture", &mut self.texture, catalog.images.iter());
            choice(ui, "Blend", &mut self.blend_mode, &BLENDS);
            ui.label("Color stops");
            ui.horizontal_wrapped(|ui| {
                for c in &mut self.color_over_lifetime {
                    ui.color_edit_button_rgba_unmultiplied(c);
                }
                if self.color_over_lifetime.len() < 32
                    && icons::button(ui, Icon::Plus, "Add color stop", false, TEAL)
                {
                    self.color_over_lifetime.push([1.; 4]);
                }
                if self.color_over_lifetime.len() > 1
                    && icons::button(ui, Icon::Trash, "Remove last stop", false, icons::RED)
                {
                    self.color_over_lifetime.pop();
                }
            });
            parameter(ui, "Size factor", &mut self.size_over_lifetime);
            parameter(ui, "Speed factor", &mut self.speed_over_lifetime);
            parameter(ui, "Opacity factor", &mut self.opacity_over_lifetime);
            angle_parameter(ui, "Rotation offset °", &mut self.rotation_over_lifetime);
        });
        ui.collapsing("Erosion", |ui| {
            crate::ui_assets::asset_choice(
                ui,
                "Erosion map",
                &mut self.erosion_map,
                catalog.images.iter(),
            );
            scalar(ui, "Strength", &mut self.erosion_strength, 0.);
            scalar(ui, "Edge width", &mut self.erosion_edge_width, 0.);
            ui.color_edit_button_rgba_unmultiplied(&mut self.erosion_edge_color);
            vector(ui, "Scroll", &mut self.erosion_scroll, -1e6);
            scalar(ui, "Softness", &mut self.erosion_softness, 0.);
        });
        ui.collapsing("Warping", |ui| {
            crate::ui_assets::asset_choice(
                ui,
                "Warp map",
                &mut self.warping_map,
                catalog.images.iter(),
            );
            scalar(ui, "Amount", &mut self.warping_amount, -1e6);
            scalar(ui, "Scale", &mut self.warping_scale, 0.);
            scalar(ui, "Speed", &mut self.warping_speed, -1e6);
            vector(ui, "Axis", &mut self.warping_axis, -1e6);
        });
        old != *self
    }
}
