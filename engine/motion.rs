//! Scalar channels shared by scene and canvas editors. Time is in seconds.
use crate::{
    canvas::Element,
    icons::{GOLD, TEAL, VIOLET},
    script::SceneEntity,
};
use anyhow::{Result, ensure};
use egui::{Color32 as C, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};

pub const SCENE: [&str; 13] = [
    "PositionX",
    "PositionY",
    "PositionZ",
    "RotationX",
    "RotationY",
    "RotationZ",
    "ScaleX",
    "ScaleY",
    "ScaleZ",
    "Opacity",
    "TintR",
    "TintG",
    "TintB",
];
pub const HUD: [&str; 13] = [
    "x", "y", "width", "height", "rotation", "opacity", "value", "size", "scaleX", "scaleY",
    "colorR", "colorG", "colorB",
];
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Ease {
    #[default]
    Linear,
    In,
    Out,
    InOut,
    Sine,
    Back,
    Bezier([f32; 4]),
}
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Interpolation {
    Step,
    #[default]
    Linear,
    Smooth,
    Cubic,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub channel: String,
    pub time: f32,
    pub value: f32,
    #[serde(default)]
    pub easing: Ease,
    #[serde(default)]
    pub interpolation: Interpolation,
    #[serde(default)]
    pub incoming: f32,
    #[serde(default)]
    pub outgoing: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Clip {
    pub events: Vec<Marker>,
    pub name: String,
    pub duration: f32,
    pub looping: bool,
    pub autoplay: bool,
    pub keys: Vec<Key>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    pub name: String,
    pub time: f32,
}
impl Default for Clip {
    fn default() -> Self {
        Self {
            name: "Take 1".into(),
            duration: 2.,
            looping: false,
            autoplay: true,
            keys: vec![],
            events: vec![],
        }
    }
}
impl Clip {
    pub fn end(&self) -> f32 {
        self.keys
            .iter()
            .map(|k| k.time)
            .chain(self.events.iter().map(|m| m.time))
            .fold(0., f32::max)
    }
    pub fn validate_any(&self) -> Result<()> {
        if self
            .keys
            .first()
            .is_some_and(|k| HUD.contains(&k.channel.as_str()))
        {
            self.validate(&HUD)
        } else {
            self.validate(&SCENE)
        }
    }
    pub fn validate(&self, channels: &[&str]) -> Result<()> {
        ensure!(
            (0.001..=86400.).contains(&self.duration) && self.keys.len() <= 16384,
            "Expected a positive clip up to 24 h and at most 16384 keys"
        );
        ensure!(
            self.events.len() <= 4096
                && self
                    .events
                    .iter()
                    .all(|m| !m.name.trim().is_empty() && (0.0..=self.duration).contains(&m.time)),
            "Invalid animation marker"
        );
        let mut set = std::collections::HashSet::new();
        for k in &self.keys {
            if let Ease::Bezier([x1, y1, x2, y2]) = k.easing {
                ensure!(
                    [x1, x2].iter().all(|v| (0.0..=1.).contains(v))
                        && [y1, y2].iter().all(|v| (-2.0..=3.).contains(v)),
                    "Invalid Bézier easing controls"
                );
            }
            ensure!(
                channels.contains(&k.channel.as_str())
                    && (0.0..=self.duration).contains(&k.time)
                    && [k.value, k.incoming, k.outgoing]
                        .iter()
                        .all(|v| v.abs() <= 1e9),
                "Invalid channel, time or value for {}",
                k.channel
            );
            ensure!(
                set.insert((&k.channel, k.time.abs().to_bits())),
                "Duplicate {} key at {}",
                k.channel,
                k.time
            );
        }
        Ok(())
    }
    pub fn sample(&self, channel: &str, time: f32) -> Option<f32> {
        let keys = || self.keys.iter().filter(|k| k.channel == channel);
        let a = keys()
            .filter(|k| k.time <= time)
            .max_by(|a, b| a.time.total_cmp(&b.time));
        let b = keys()
            .filter(|k| k.time > time)
            .min_by(|a, b| a.time.total_cmp(&b.time));
        let (Some(a), Some(b)) = (a, b) else {
            return a.or(b).map(|k| k.value);
        };
        Some(Self::segment(a, b, time))
    }
    fn segment(a: &Key, b: &Key, time: f32) -> f32 {
        let dt = b.time - a.time;
        let x = (time - a.time) / dt;
        let t = match a.easing {
            Ease::Bezier(points) => bezier(x, points),
            Ease::Linear => x,
            Ease::In => x * x,
            Ease::Out => x * (2. - x),
            Ease::InOut => {
                if x < 0.5 {
                    2. * x * x
                } else {
                    1. - 2. * (1. - x).powi(2)
                }
            }
            Ease::Sine => 0.5 - 0.5 * (x * std::f32::consts::PI).cos(),
            Ease::Back => 1. + (x - 1.).powi(2) * (2.70158 * (x - 1.) + 1.70158),
        };
        let d = b.value - a.value;
        match a.interpolation {
            Interpolation::Step => a.value,
            Interpolation::Linear => a.value + d * t,
            Interpolation::Smooth => a.value + d * t * t * (3. - 2. * t),
            Interpolation::Cubic => {
                a.value
                    + d * t * t * (3. - 2. * t)
                    + dt * t * (1. - t) * ((1. - t) * a.outgoing - t * b.incoming)
            }
        }
    }
}
pub fn scene_values(e: &SceneEntity) -> [f32; 13] {
    let t = e.transform;
    let [x, y, z] = t.position;
    let [a, b, c] = t.rotation;
    let [i, j, k] = t.scale;
    let [r, g, b2] = e.appearance.tint;
    [x, y, z, a, b, c, i, j, k, e.appearance.opacity, r, g, b2]
}
pub fn pose(e: &mut SceneEntity, t: f32) {
    let Some(clip) = &e.components.animation else {
        return;
    };
    let mut v = scene_values(e);
    for (i, key) in SCENE.iter().enumerate() {
        if let Some(value) = clip.sample(key, t) {
            v[i] = value;
        }
    }
    e.transform.position = [v[0], v[1], v[2]];
    e.transform.rotation = [v[3], v[4], v[5]];
    e.transform.scale = [v[6], v[7], v[8]];
    e.appearance.tint = [v[10], v[11], v[12]];
    e.appearance.opacity = v[9].clamp(0., 1.);
}
pub fn hud_values(e: &Element) -> [f32; 13] {
    [
        e.x,
        e.y,
        e.width,
        e.height,
        e.rotation,
        e.opacity,
        e.value,
        e.size,
        e.scale[0],
        e.scale[1],
        e.color[0] as f32 / 255.,
        e.color[1] as f32 / 255.,
        e.color[2] as f32 / 255.,
    ]
}
pub fn pose_hud(e: &mut Element, t: f32) {
    let Some(c) = &e.animation else { return };
    let mut v = hud_values(e);
    for (i, key) in HUD.iter().enumerate() {
        if let Some(x) = c.sample(key, t) {
            v[i] = x;
        }
    }
    e.x = v[0];
    e.y = v[1];
    e.width = v[2].clamp(0.001, 32768.);
    e.height = v[3].clamp(0.001, 32768.);
    e.rotation = v[4];
    e.opacity = v[5].clamp(0., 1.);
    e.value = v[6];
    e.size = v[7].clamp(0.001, 32768.);
    for (c, x) in e.color.iter_mut().zip(&v[10..]) {
        *c = (x * 255.).round() as u8;
    }
    e.scale = [v[8], v[9]].map(|x| x.clamp(0.001, 100.));
}
#[derive(Default)]
pub struct Timeline {
    path: String,
    pub open: bool,
    pub in_scene: bool,
    pub time: f32,
    pub preview: bool,
    pub(crate) playing: bool,
    channel: usize,
    selected: Option<usize>,
    selection: std::collections::BTreeSet<usize>,
    clipboard: Vec<Key>,
    pub(crate) graph: bool,
    zoom: f32,
    offset: f32,
    drag_range: Option<(f32, f32)>,
    fps: u32,
    snap: bool,
    import: Option<String>,
    error: String,
    target: String,
    pub(crate) height: f32,
}
fn angular(ch: &str) -> bool {
    ch == "rotation" || ch.starts_with("Rotation")
}
fn scalar(ui: &mut Ui, label: &str, v: &mut f32, angle: bool) -> bool {
    let mut x = if angle { v.to_degrees() } else { *v };
    if ui
        .add(
            egui::DragValue::new(&mut x)
                .prefix(label)
                .speed(if angle { 0.5 } else { 0.02 })
                .suffix(if angle { "°" } else { "" }),
        )
        .changed()
    {
        *v = (if angle { x.to_radians() } else { x }).clamp(-1e9, 1e9);
        true
    } else {
        false
    }
}
impl Timeline {
    fn clear_selection(&mut self) {
        self.selection.clear();
        self.selected = None;
    }
    fn delete(&mut self, c: &mut Clip) -> bool {
        if self.selection.is_empty() {
            return false;
        }
        let mut i = 0;
        c.keys.retain(|_| {
            i += 1;
            !self.selection.contains(&(i - 1))
        });
        self.clear_selection();
        true
    }
    fn shift(&self, c: &mut Clip, delta: f32) -> bool {
        let mut seen = std::collections::HashSet::new();
        for (i, k) in c.keys.iter().enumerate() {
            let t = if self.selection.contains(&i) {
                k.time + delta
            } else {
                k.time
            };
            if !(0.0..=c.duration).contains(&t) || !seen.insert((&k.channel, t.abs().to_bits())) {
                return false;
            }
        }
        for &i in &self.selection {
            c.keys[i].time += delta;
        }
        true
    }
    pub fn seek(&mut self, time: f32) {
        self.time = time;
        self.preview = true;
        self.playing = false;
    }
    pub fn split(&mut self, ui: &mut Ui, area: &mut egui::Rect) -> egui::Rect {
        if self.height == 0. {
            self.height = 210.;
            self.fps = 30;
            self.snap = true;
        }
        self.height = self.height.clamp(128., (area.height() - 90.).max(128.));
        let mut bottom = *area;
        bottom.min.y = area.max.y - self.height;
        area.max.y = bottom.top() - 9.;
        let grip = egui::Rect::from_min_max(area.left_bottom(), bottom.right_top());
        let response = ui
            .interact(
                grip,
                ui.scope_id().with("timeline-height"),
                egui::Sense::drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        self.height -= response.drag_delta().y;
        ui.painter().rect_filled(
            egui::Rect::from_center_size(grip.center(), vec2(64., 3.)),
            2.,
            if response.hovered() {
                TEAL
            } else {
                C::from_rgb(63, 103, 112)
            },
        );
        bottom
    }
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        target: String,
        slot: &mut Option<Box<Clip>>,
        channels: &[&str],
        values: [f32; 13],
        (manager, catalog, commands, prefs): (
            Option<&crate::assets::AssetManager>,
            &crate::material::Catalog,
            &mut Vec<crate::ui::UiCommand>,
            &crate::preferences::Preferences,
        ),
    ) -> bool {
        if self.target != target {
            if !self.target.is_empty() {
                self.preview = false;
                self.time = 0.;
                self.playing = false;
            }
            self.clear_selection();
            self.zoom = 1.;
            self.offset = 0.;
            self.channel = 0;
            self.target = target;
            self.import = None;
            self.error.clear();
        }
        if self.fps == 0 {
            self.fps = 30;
            self.snap = true;
        }
        let scratch = &mut Clip::default();
        let clip = slot.as_deref_mut().unwrap_or(scratch);
        let mut changed = false;
        if self.selection.iter().any(|&i| i >= clip.keys.len()) {
            self.clear_selection();
        }
        let keys = !ui.ctx().egui_wants_keyboard_input() && !egui::Popup::is_any_open(ui.ctx());
        let key = |s: &str| keys && ui.input(|i| prefs.pressed(i, s));
        let fps = self.fps as f32;
        let duration = clip.duration;
        let snap = self.snap;
        let quantize =
            |t: f32| (if snap { (t * fps).round() / fps } else { t }).clamp(0., duration);
        let (
            toggle,
            first,
            last,
            left,
            right,
            prev,
            next,
            insert,
            all,
            delete,
            copy,
            cut,
            paste,
            duplicate,
            cancel,
            graph,
            reset,
        ) = (
            key("Space"),
            key("Home"),
            key("End"),
            key("Left"),
            key("Right"),
            key("Shift+Left"),
            key("Shift+Right"),
            key("I"),
            key("Ctrl+A"),
            key("Delete") || key("X"),
            key("Ctrl+C"),
            key("Ctrl+X"),
            key("Ctrl+V"),
            key("Ctrl+D"),
            key("Escape"),
            key("Tab"),
            key("Ctrl+0"),
        );
        if graph {
            self.graph = !self.graph;
        }
        if key("M") && clip.events.len() < 4096 {
            clip.events.push(Marker {
                name: format!("Event {}", clip.events.len() + 1),
                time: self.time.min(duration),
            });
            changed = true;
        }
        if reset {
            self.zoom = 1.;
            self.offset = 0.;
        }
        if cancel {
            self.clear_selection();
            self.playing = false;
            self.preview = false;
        }
        if first || last || left || right {
            self.seek(if first {
                0.
            } else if last {
                duration
            } else {
                quantize(self.time + if left { -1. / fps } else { 1. / fps })
            });
        }
        if all {
            self.selection = (0..clip.keys.len()).collect();
            self.selected = self.selection.first().copied();
        }
        if (copy || cut) && !self.selection.is_empty() {
            self.clipboard = self
                .selection
                .iter()
                .map(|&i| clip.keys[i].clone())
                .collect();
        }
        if delete || cut {
            changed |= self.delete(clip);
        }
        if paste || duplicate {
            let batch = if duplicate {
                self.selection
                    .iter()
                    .map(|&i| clip.keys[i].clone())
                    .collect()
            } else {
                self.clipboard.clone()
            };
            if !batch.is_empty() {
                let min = batch.iter().map(|k| k.time).fold(f32::INFINITY, f32::min);
                let max = batch.iter().map(|k| k.time).fold(0., f32::max);
                let dest = if duplicate {
                    max + 1. / fps
                } else {
                    quantize(self.time)
                };
                let mut candidate = clip.clone();
                let start = candidate.keys.len();
                for mut k in batch {
                    k.time = dest + (k.time - min);
                    candidate.duration = candidate.duration.max(k.time);
                    candidate.keys.push(k);
                }
                match candidate.validate(channels) {
                    Ok(()) => {
                        self.selection = (start..candidate.keys.len()).collect();
                        self.selected = Some(start);
                        *clip = candidate;
                        self.seek(dest);
                        changed = true;
                        self.error.clear();
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
        }
        if let Some(i) = self.selected
            && let Some(ch) = channels.iter().position(|&s| s == clip.keys[i].channel)
        {
            self.channel = ch;
        }
        let end = clip.end();
        self.time = self.time.min(clip.duration);
        if self.playing {
            self.time += ui.input(|i| i.stable_dt.min(0.1));
            if self.time >= end {
                if clip.looping && end > 0. {
                    self.time %= end
                } else {
                    self.playing = false;
                    self.time = end
                }
            }
            ui.ctx().request_repaint();
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if ui
                .selectable_label(!self.graph, "Keys")
                .on_hover_text("Dope sheet · Tab")
                .clicked()
            {
                self.graph = false;
            }
            if ui
                .selectable_label(self.graph, "Curve")
                .on_hover_text("Graph editor · Tab")
                .clicked()
            {
                self.graph = true;
            }
            ui.separator();
            changed |= ui
                .add(egui::TextEdit::singleline(&mut clip.name).desired_width(86.))
                .changed();
            if ui
                .button("|<")
                .on_hover_text("First frame · Home")
                .clicked()
            {
                self.seek(0.)
            }
            if ui
                .button(if self.playing { "Ⅱ" } else { "▶" })
                .on_hover_text("Play / pause · Space")
                .clicked()
                || toggle
            {
                if self.time >= end {
                    self.time = 0.
                }
                self.playing = !self.playing;
                self.preview = true;
            }
            if ui
                .selectable_label(!self.preview, "Rest")
                .on_hover_text("Return to the editable pose")
                .clicked()
            {
                self.preview = false;
                self.playing = false;
            }
            changed |= ui.checkbox(&mut clip.looping, "Loop").changed();
            ui.menu_button("Settings", |ui| {
                changed |= ui
                    .checkbox(&mut clip.autoplay, "Auto")
                    .on_hover_text("Start when the scene plays")
                    .changed();
                let last = clip
                    .keys
                    .iter()
                    .map(|k| k.time)
                    .chain(clip.events.iter().map(|m| m.time))
                    .fold(0.001, f32::max);
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut clip.duration)
                            .speed(0.05)
                            .range(last..=86400.)
                            .suffix(" s"),
                    )
                    .on_hover_text("Duration")
                    .changed();
                ui.add(
                    egui::DragValue::new(&mut self.fps)
                        .range(1..=240)
                        .suffix(" fps"),
                );
                ui.checkbox(&mut self.snap, "Snap");
            });
            ui.menu_button("Events", |ui| {
                if ui.button("+ Marker   M").clicked() && clip.events.len() < 4096 {
                    clip.events.push(Marker {
                        name: format!("Event {}", clip.events.len() + 1),
                        time: self.time,
                    });
                    changed = true;
                }
                let mut remove = None;
                egui::ScrollArea::vertical()
                    .max_height(240.)
                    .show(ui, |ui| {
                        for (i, m) in clip.events.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.small_button("◆").clicked() {
                                    self.seek(m.time);
                                }
                                changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut m.time)
                                            .range(0.0..=clip.duration)
                                            .speed(0.01)
                                            .suffix(" s"),
                                    )
                                    .changed();
                                let mut name = m.name.clone();
                                if ui
                                    .add(egui::TextEdit::singleline(&mut name).desired_width(112.))
                                    .changed()
                                    && !name.trim().is_empty()
                                {
                                    m.name = name;
                                    changed = true;
                                }
                                if ui.small_button("×").clicked() {
                                    remove = Some(i);
                                }
                            });
                        }
                    });
                if let Some(i) = remove {
                    clip.events.remove(i);
                    changed = true;
                }
            });
            ui.menu_button("File", |ui| {
                if ui
                    .button("Export")
                    .on_hover_text("Copy clip JSON")
                    .clicked()
                {
                    ui.ctx()
                        .copy_text(serde_json::to_string_pretty(clip).unwrap());
                }
                if let Some(manager) = manager {
                    ui.menu_button("Clips", |ui| {
                        ui.label("Export a new asset");
                        ui.text_edit_singleline(&mut self.path);
                        if ui.button("Save .ahmotion").clicked() {
                            let name = if self.path.is_empty() {
                                clip.name.clone()
                            } else {
                                self.path.clone()
                            };
                            let path = if name.ends_with(".ahmotion") {
                                name
                            } else {
                                format!("{name}.ahmotion")
                            };
                            commands.push(crate::ui::UiCommand::SaveAnimation(path, clip.clone()));
                            ui.close();
                        }
                        ui.separator();
                        ui.label("Load a clip");
                        egui::ScrollArea::vertical()
                            .max_height(240.)
                            .show(ui, |ui| {
                                for name in &catalog.animations {
                                    if ui.button(name).clicked() {
                                        match manager.animation(name).and_then(|c| {
                                            c.validate(channels)?;
                                            Ok(c)
                                        }) {
                                            Ok(c) => {
                                                *clip = c;
                                                self.error.clear();
                                                self.seek(0.);
                                                self.clear_selection();
                                                changed = true;
                                            }
                                            Err(err) => self.error = err.to_string(),
                                        }
                                        ui.close();
                                    }
                                }
                            });
                    });
                }
                if ui.button("Import").clicked() {
                    self.import = Some(String::new());
                }
            });
        });
        if let Some(buf) = &mut self.import {
            let mut close = false;
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::multiline(buf)
                        .desired_rows(2)
                        .hint_text("Paste clip JSON"),
                );
                if ui.button("Load").clicked() {
                    match serde_json::from_str::<Clip>(buf)
                        .map_err(anyhow::Error::from)
                        .and_then(|c| {
                            c.validate(channels)?;
                            Ok(c)
                        }) {
                        Ok(c) => {
                            *clip = c;
                            changed = true;
                            self.selection.clear();
                            self.selected = None;
                            self.time = 0.;
                            self.preview = true;
                            self.playing = false;
                            close = true;
                        }
                        Err(err) => self.error = err.to_string(),
                    }
                }
                close |= ui.button("Cancel").clicked();
            });
            if close {
                self.import = None;
                self.error.clear();
            }
        }
        if !self.error.is_empty() {
            ui.horizontal(|ui| {
                ui.colored_label(C::LIGHT_RED, &self.error);
                if ui.button("Dismiss").clicked() {
                    self.error.clear();
                }
            });
        }
        let duration = clip.duration;
        let quantize =
            |t: f32| (if snap { (t * fps).round() / fps } else { t }).clamp(0., duration);
        let mut choose = None;
        ui.horizontal_wrapped(|ui| {
            let mut frame = self.time * fps;
            if ui
                .add(
                    egui::DragValue::new(&mut frame)
                        .prefix("Frame ")
                        .range(0.0..=duration * fps),
                )
                .changed()
            {
                self.seek(quantize(frame / fps));
            }
            egui::ComboBox::from_id_salt("channel")
                .selected_text(channels[self.channel])
                .show_ui(ui, |ui| {
                    for (i, c) in channels.iter().enumerate() {
                        if ui.selectable_value(&mut self.channel, i, *c).clicked() {
                            self.clear_selection();
                        }
                    }
                });
            let ch = channels[self.channel];
            if insert
                || ui
                    .add(egui::Button::new("◆ Key").fill(C::from_rgb(27, 104, 97)))
                    .on_hover_text("Insert editable value · I")
                    .clicked()
            {
                let time = quantize(self.time);
                if clip.keys.len() >= 16384
                    && !clip.keys.iter().any(|k| k.time == time && k.channel == ch)
                {
                    self.error = "Key limit reached".into();
                    return;
                }
                let index = clip
                    .keys
                    .iter()
                    .position(|k| k.channel == ch && k.time == time)
                    .unwrap_or_else(|| {
                        clip.keys.push(Key {
                            channel: ch.into(),
                            time,
                            value: values[self.channel],
                            easing: Ease::Linear,
                            interpolation: Interpolation::Linear,
                            incoming: 0.,
                            outgoing: 0.,
                        });
                        clip.keys.len() - 1
                    });
                clip.keys[index].value = values[self.channel];
                choose = Some(index);
                changed = true;
            }
            for (label, dir) in [("<", -1.), (">", 1.)] {
                if ui
                    .button(label)
                    .on_hover_text("Adjacent key · Shift + Left / Right")
                    .clicked()
                    || (prev && dir < 0.)
                    || (next && dir > 0.)
                {
                    choose = clip
                        .keys
                        .iter()
                        .enumerate()
                        .filter(|(_, k)| k.channel == ch && (k.time - self.time) * dir > 0.)
                        .min_by(|(_, a), (_, b)| (a.time * dir).total_cmp(&(b.time * dir)))
                        .map(|(i, _)| i);
                }
            }
            if let Some(index) = self.selected.filter(|&i| i < clip.keys.len()) {
                let has_incoming = clip
                    .keys
                    .iter()
                    .filter(|k| k.channel == ch && k.time < clip.keys[index].time)
                    .max_by(|a, b| a.time.total_cmp(&b.time))
                    .is_some_and(|k| k.interpolation == Interpolation::Cubic);
                let k = &mut clip.keys[index];
                let mut time = k.time;
                if ui
                    .add(egui::DragValue::new(&mut time).speed(0.01).suffix(" s"))
                    .changed()
                {
                    time = quantize(time);
                }
                let angle = angular(&k.channel);
                changed |= scalar(ui, "Value ", &mut k.value, angle);
                let original = (k.interpolation, k.easing);
                macro_rules! picker {
                    ($field:ident,$variants:expr) => {
                        egui::ComboBox::from_id_salt(stringify!($field))
                            .width(74.)
                            .selected_text(format!("{:?}", k.$field).split('(').next().unwrap())
                            .show_ui(ui, |ui| {
                                for v in $variants {
                                    changed |= ui
                                        .selectable_value(&mut k.$field, v, format!("{v:?}"))
                                        .changed();
                                }
                            });
                    };
                }
                use Interpolation::*;
                picker!(interpolation, [Step, Linear, Smooth, Cubic]);
                picker!(
                    easing,
                    [
                        Ease::Linear,
                        Ease::In,
                        Ease::Out,
                        Ease::InOut,
                        Ease::Sine,
                        Ease::Back
                    ]
                );
                ui.menu_button("Curve", |ui| {
                    if let Some(ease) = ease_graph(ui, k.easing) {
                        k.easing = ease;
                        changed = true;
                    }
                });
                if has_incoming {
                    changed |= scalar(ui, "In ", &mut k.incoming, angle);
                }
                if k.interpolation == Cubic {
                    changed |= scalar(ui, "Out ", &mut k.outgoing, angle);
                }
                let style = (k.interpolation, k.easing);
                if original != style {
                    for &j in &self.selection {
                        (clip.keys[j].interpolation, clip.keys[j].easing) = style;
                    }
                }
                if time != clip.keys[index].time
                    && !clip.keys.iter().any(|b| b.channel == ch && b.time == time)
                {
                    clip.keys[index].time = time;
                    self.seek(time);
                    changed = true;
                }
                if crate::icons::button(
                    ui,
                    crate::icons::Icon::Trash,
                    "Delete selected keys · Del",
                    false,
                    crate::icons::RED,
                ) {
                    changed |= self.delete(clip);
                    choose = None;
                }
            }
        });
        let width = (ui.available_width() - 12.).max(120.);
        let region = ui.available_rect_before_wrap();
        let (zoom_factor, pan, pointer) = ui.input(|i| {
            (
                i.zoom_delta(),
                i.pointer.middle_down().then(|| i.pointer.delta().x),
                i.pointer.hover_pos(),
            )
        });
        self.zoom = self.zoom.max(1.);
        if let Some(p) = pointer.filter(|p| region.contains(*p)) {
            let anchor = ((p.x - region.left() - 98.) / (width - 108.)).clamp(0., 1.);
            let old = self.zoom;
            self.zoom = (old * zoom_factor).clamp(1., 128.);
            self.offset += anchor * (1. / old - 1. / self.zoom)
                - pan.unwrap_or_default() / (width - 108.) / self.zoom;
        }
        self.offset = self.offset.clamp(0., 1. - 1. / self.zoom);
        let zoom = self.zoom;
        let offset = self.offset;
        let graph_height = (ui.available_height() - 34.).max(68.);

        let (r, resp) = ui.allocate_exact_size(vec2(width, 28.), egui::Sense::click_and_drag());
        let x = |t: f32| r.left() + 98. + (width - 108.) * (t / duration - offset) * zoom;
        let time = |p: egui::Pos2| {
            quantize(((p.x - r.left() - 98.) / (width - 108.) / zoom + offset) * duration)
        };
        let p = ui.painter();
        p.rect_filled(r, 6., C::from_rgb(14, 32, 39));
        let divisions = ((width - 108.) / 80.).clamp(2., 24.) as usize;
        for n in 0..=divisions {
            let t = duration * (offset + n as f32 / divisions as f32 / zoom);
            p.text(
                pos2(x(t), r.center().y),
                egui::Align2::CENTER_CENTER,
                format!("{:.0}", t * fps),
                egui::FontId::monospace(11.),
                C::LIGHT_GRAY,
            );
        }
        p.text(
            r.left_center() + vec2(8., 0.),
            egui::Align2::LEFT_CENTER,
            format!("{:.3} s", self.time),
            egui::FontId::monospace(12.),
            TEAL,
        );
        for m in &clip.events {
            let x = x(m.time);
            if x >= r.left() + 94. && x <= r.right() {
                p.circle_filled(pos2(x, r.bottom() - 4.), 3., GOLD);
            }
        }
        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.seek(time(pos));
        }
        let mut marquee = None;
        let mut centers = vec![];
        egui::ScrollArea::vertical()
            .id_salt("tracks")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, &channel) in channels.iter().enumerate() {
                    if self.graph && i != self.channel {
                        continue;
                    }
                    let (row, response) = ui.allocate_exact_size(
                        vec2(width, if self.graph { graph_height } else { 22. }),
                        egui::Sense::click_and_drag(),
                    );
                    if response.dragged()
                        && let Some((a, b)) =
                            ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
                    {
                        marquee = Some(egui::Rect::from_two_pos(a, b));
                    }
                    let handle = egui::Rect::from_center_size(
                        pos2(x(self.time), row.center().y),
                        vec2(10., row.height()),
                    );
                    let line = ui
                        .interact(
                            handle,
                            ui.scope_id().with(("playhead", i)),
                            egui::Sense::drag(),
                        )
                        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    if line.dragged()
                        && let Some(pos) = line.interact_pointer_pos()
                    {
                        self.seek(time(pos));
                    }
                    let color = match channel.chars().last() {
                        Some('X' | 'x') => crate::icons::RED,
                        Some('Y' | 'y') => TEAL,
                        Some('Z') => crate::icons::BLUE,
                        _ => VIOLET,
                    };
                    let p = ui.painter();
                    p.rect_filled(
                        row,
                        5.,
                        if i == self.channel {
                            C::from_rgb(29, 63, 70)
                        } else {
                            C::from_rgb(19, 43, 50)
                        },
                    );
                    p.text(
                        row.left_center() + vec2(6., 0.),
                        egui::Align2::LEFT_CENTER,
                        channel,
                        egui::FontId::proportional(12.),
                        color,
                    );
                    if response.clicked() {
                        self.channel = i;
                        self.clear_selection();
                        if let Some(pos) = response
                            .interact_pointer_pos()
                            .filter(|p| p.x >= row.left() + 95.)
                        {
                            self.seek(time(pos));
                        }
                    }
                    let mut lo = f32::INFINITY;
                    let mut hi = f32::NEG_INFINITY;
                    let mut track = Vec::new();
                    let mut samples = Vec::new();
                    if self.graph {
                        track.extend(
                            (0..clip.keys.len()).filter(|&j| clip.keys[j].channel == channel),
                        );
                        track.sort_unstable_by(|&a, &b| {
                            clip.keys[a].time.total_cmp(&clip.keys[b].time)
                        });
                        // Include segment boundaries, even for steps shorter than a pixel.
                        if let Some(&j) = track.first() {
                            samples.push((0., clip.keys[j].value));
                            samples.push((clip.keys[j].time, clip.keys[j].value));
                            for pair in track.windows(2) {
                                let (a, b) = (&clip.keys[pair[0]], &clip.keys[pair[1]]);
                                let count = if a.interpolation == Interpolation::Step {
                                    1
                                } else {
                                    ((x(b.time) - x(a.time)) / 5.).clamp(1., 256.) as usize
                                };
                                for k in 1..=count {
                                    let t = a.time + (b.time - a.time) * (k as f32 / count as f32);
                                    samples.push((t, Clip::segment(a, b, t)));
                                }
                                samples.push((b.time, b.value));
                            }
                            samples.push((duration, samples.last().unwrap().1));
                            for &(_, v) in &samples {
                                lo = lo.min(v);
                                hi = hi.max(v);
                            }
                        }
                    }
                    if let Some(range) = self.drag_range {
                        (lo, hi) = range;
                    }
                    if lo == hi {
                        let delta = (lo.abs() * 0.1).max(1.);
                        lo -= delta;
                        hi += delta;
                    }
                    let p =
                        &ui.painter_at(egui::Rect::from_min_max(row.min + vec2(90., 0.), row.max));
                    for n in 0..=divisions {
                        let x = x(duration * (offset + n as f32 / divisions as f32 / zoom));
                        p.vline(x, row.y_range(), (1., C::from_white_alpha(20)));
                    }
                    let graph = self.graph;
                    let y = |v: f32| {
                        if graph && hi > lo {
                            row.bottom()
                                - 8.
                                - (row.height() - 16.) * ((v - lo) / (hi - lo)).clamp(0., 1.)
                        } else {
                            row.center().y
                        }
                    };
                    if self.graph && lo <= hi {
                        let points = samples.into_iter().map(|(t, v)| pos2(x(t), y(v))).collect();
                        p.add(egui::Shape::line(points, (1.6, color)));
                        if let Some(j) = self.selected
                            && let Some(n) = track.iter().position(|&k| k == j)
                        {
                            let incoming = n > 0
                                && clip.keys[track[n - 1]].interpolation == Interpolation::Cubic;
                            let k = &mut clip.keys[j];
                            let at = pos2(x(k.time), y(k.value));
                            let sx = (width - 108.) * zoom / duration;
                            let sy = (row.height() - 16.) / (hi - lo);
                            for (dir, slope, active) in [
                                (-1., &mut k.incoming, incoming),
                                (
                                    1.,
                                    &mut k.outgoing,
                                    n + 1 < track.len() && k.interpolation == Interpolation::Cubic,
                                ),
                            ] {
                                if !active {
                                    continue;
                                }
                                let v = vec2(sx, -*slope * sy).normalized() * dir;
                                let span = if v.y < 0. {
                                    at.y - row.top() - 5.
                                } else {
                                    row.bottom() - at.y - 5.
                                };
                                let point = at + v * (span / v.y.abs().max(0.001)).clamp(12., 50.);
                                let hit = ui
                                    .interact(
                                        egui::Rect::from_center_size(point, vec2(13., 13.)),
                                        ui.scope_id().with(("slope", j, dir < 0.)),
                                        egui::Sense::drag(),
                                    )
                                    .on_hover_text(if dir < 0. {
                                        "Incoming slope"
                                    } else {
                                        "Outgoing slope"
                                    });
                                p.line_segment([at, point], (1., TEAL));
                                p.circle_filled(point, 4., if hit.hovered() { GOLD } else { TEAL });
                                if hit.dragged()
                                    && let Some(mouse) = hit.interact_pointer_pos()
                                {
                                    self.drag_range = Some((lo, hi));
                                    *slope = ((at.y - mouse.y) * sx
                                        / (dir * ((mouse.x - at.x) * dir).max(1.) * sy))
                                        .clamp(-1e9, 1e9);
                                    changed = true;
                                    self.seek(k.time);
                                }
                            }
                        }
                    }
                    for j in 0..clip.keys.len() {
                        let k = &clip.keys[j];
                        if k.channel != channel {
                            continue;
                        }
                        let at = pos2(x(k.time), y(k.value));
                        if !row.expand(2.).contains(at) || at.x < row.left() + 94. {
                            continue;
                        }
                        centers.push((j, at));
                        let hit = ui.interact(
                            egui::Rect::from_center_size(at, vec2(16., 16.)),
                            ui.scope_id().with(("key", j)),
                            egui::Sense::click_and_drag(),
                        );
                        p.add(egui::Shape::convex_polygon(
                            vec![
                                at - vec2(6., 0.),
                                at - vec2(0., 6.),
                                at + vec2(6., 0.),
                                at + vec2(0., 6.),
                            ],
                            if self.selection.contains(&j) {
                                GOLD
                            } else {
                                C::WHITE
                            },
                            egui::Stroke::NONE,
                        ));
                        if hit.clicked() || hit.drag_started() {
                            if ui.input(|i| i.modifiers.shift || i.modifiers.command)
                                && hit.clicked()
                            {
                                if !self.selection.insert(j) {
                                    self.selection.remove(&j);
                                }
                                self.selected = self.selection.last().copied();
                                self.seek(clip.keys[j].time);
                            } else if !self.selection.contains(&j) || hit.clicked() {
                                choose = Some(j);
                            } else {
                                self.selected = Some(j);
                            }
                            if self.graph && hit.drag_started() {
                                self.drag_range = Some((lo, hi));
                            }
                        }
                        if hit.dragged()
                            && let Some(pos) = hit.interact_pointer_pos()
                        {
                            if !self.selection.contains(&j) {
                                self.clear_selection();
                                self.selection.insert(j);
                                self.selected = Some(j);
                            }
                            let delta = time(pos) - clip.keys[j].time;
                            if delta != 0. && self.shift(clip, delta) {
                                changed = true;
                            }
                            if self.graph && hit.drag_delta().y != 0. {
                                let k = &mut clip.keys[j];
                                k.value = (k.value
                                    - hit.drag_delta().y * (hi - lo) / (row.height() - 16.))
                                    .clamp(-1e9, 1e9);
                                changed = true;
                            }
                            self.seek(clip.keys[j].time);
                        }
                    }
                    let cursor = x(self.time);
                    p.line_segment(
                        [pos2(cursor, row.top()), pos2(cursor, row.bottom())],
                        (1.5, TEAL),
                    );
                }
            });
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag_range = None;
        }
        if let Some(area) = marquee {
            ui.painter()
                .rect_filled(area, 1., TEAL.gamma_multiply(0.18));
            ui.painter()
                .rect_stroke(area, 1., (1., TEAL), egui::StrokeKind::Inside);
            self.selection = centers
                .into_iter()
                .filter(|(_, p)| area.contains(*p))
                .map(|(i, _)| i)
                .collect();
            self.selected = self.selection.first().copied();
        }
        if let Some(i) = choose {
            self.selection.clear();
            self.selection.insert(i);
            self.selected = Some(i);
            self.channel = channels
                .iter()
                .position(|&s| s == clip.keys[i].channel)
                .unwrap();
            self.seek(clip.keys[i].time);
        }
        if changed && slot.is_none() {
            *slot = Some(Box::new(std::mem::take(scratch)));
        }
        changed
    }
}

#[test]
fn keyed_segments_validate_and_sample() {
    let mut c:Clip=serde_json::from_str(r#"{"keys":[{"channel":"x","time":1,"value":10},{"channel":"x","time":0,"value":2,"easing":"In"}]}"#).unwrap();
    c.validate(&HUD).unwrap();
    assert!(c.validate(&SCENE).is_err());
    assert_eq!(c.sample("x", 0.5), Some(4.));
    assert_eq!(c.sample("x", 1.), Some(10.));
    c.keys[1].interpolation = Interpolation::Step;
    assert_eq!(c.sample("x", 0.9), Some(2.));
    c.keys.push(c.keys[0].clone());
    assert!(c.validate(&HUD).is_err());
}

fn cubic(t: f32, a: f32, b: f32) -> f32 {
    3. * (1. - t) * t * ((1. - t) * a + t * b) + t * t * t
}
fn bezier(x: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if x <= 0. || x >= 1. {
        return x;
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..18 {
        let t = (lo + hi) * 0.5;
        if cubic(t, x1, x2) < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    cubic((lo + hi) * 0.5, y1, y2)
}
pub fn ease_graph(ui: &mut Ui, ease: Ease) -> Option<Ease> {
    ui.set_min_width(236.);
    ui.strong("Timing curve");
    ui.weak("Drag the handles to set acceleration");
    let mut c = match ease {
        Ease::Bezier(c) => c,
        Ease::Linear => [0.33, 0.33, 0.67, 0.67],
        Ease::In => [0.33, 0., 0.67, 0.33],
        Ease::Out => [0.33, 0.67, 0.67, 1.],
        Ease::Back => [0.18, 0.9, 0.45, 1.4],
        _ => [0.42, 0., 0.58, 1.],
    };
    let (r, _) = ui.allocate_exact_size(vec2(236., 166.), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 5., C::from_rgb(10, 26, 34));
    let g = r.shrink2(vec2(14., 34.));
    let point = |x: f32, y: f32| pos2(g.left() + x * g.width(), g.bottom() - y * g.height());
    for i in 0..=4 {
        let t = i as f32 / 4.;
        for line in [[point(t, 0.), point(t, 1.)], [point(0., t), point(1., t)]] {
            p.line_segment(line, (1., C::from_white_alpha(30)));
        }
    }
    let mut changed = false;
    for i in [0, 2] {
        let at = point(c[i], c[i + 1]);
        let hit = ui.interact(
            egui::Rect::from_center_size(at, vec2(20., 20.)),
            ui.scope_id().with(("handle", i)),
            egui::Sense::drag(),
        );
        if hit.dragged()
            && let Some(q) = hit.interact_pointer_pos()
        {
            c[i] = ((q.x - g.left()) / g.width()).clamp(0., 1.);
            c[i + 1] = ((g.bottom() - q.y) / g.height()).clamp(-0.3, 1.3);
            changed = true;
        }
        let t = i as f32 / 2.;
        p.line_segment([point(t, t), at], (1., GOLD));
        p.circle_filled(at, 5., GOLD);
    }
    p.add(egui::epaint::CubicBezierShape::from_points_stroke(
        [
            point(0., 0.),
            point(c[0], c[1]),
            point(c[2], c[3]),
            point(1., 1.),
        ],
        false,
        C::TRANSPARENT,
        (2., TEAL),
    ));
    ui.monospace(format!(
        "{:.2}  {:.2}  {:.2}  {:.2}",
        c[0], c[1], c[2], c[3]
    ));
    changed.then_some(Ease::Bezier(c))
}

#[test]
fn easing_handles_round_trip() -> Result<()> {
    let mut clip: Clip = serde_json::from_str(
        r#"{"keys":[{"channel":"x","time":0,"value":0,"easing":{"Bezier":[0.25,0,0.75,1]}},{"channel":"x","time":1,"value":1}]}"#,
    )?;
    clip.validate_any()?;
    assert!((clip.sample("x", 0.5).unwrap() - 0.5).abs() < 0.00001);
    assert!(clip.sample("x", 0.25).unwrap() < 0.25);
    clip.keys[0].easing = Ease::Bezier([1.5, 0., 0., 1.]);
    assert!(clip.validate_any().is_err());
    Ok(())
}
