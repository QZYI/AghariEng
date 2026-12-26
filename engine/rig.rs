//! Spatial dope sheet. A diamond owns all transform keys at one bone/time.
use crate::{
    icons::{BLUE, GOLD, TEAL},
    motion::{Clip, Key, Marker, SCENE, Timeline},
    script::SceneEntity,
    ui::{self, UiCommand},
};
use egui::{Color32 as C, Rect, Sense, Ui, pos2, vec2};
use std::collections::BTreeSet;

pub fn skeleton(all: &[SceneEntity], id: u32) -> Option<u32> {
    let mut e = all.iter().find(|e| e.id == id)?;
    loop {
        if e.components.skeleton {
            return Some(e.id);
        }
        if !e.components.bone && !(e.components.group && e.components.animation.is_some()) {
            break;
        }
        e = all.iter().find(|p| Some(p.id) == e.components.parent)?;
    }
    let ids = crate::project::descendants(all, id);
    all.iter()
        .find(|e| e.components.skeleton && ids.contains(&e.id))
        .map(|e| e.id)
}
pub fn bones(all: &[SceneEntity], id: u32) -> Vec<&SceneEntity> {
    let Some(root) = skeleton(all, id) else {
        return vec![];
    };
    ui::hierarchy(all)
        .into_iter()
        .map(|(e, _)| e)
        .filter(|e| e.components.bone && skeleton(all, e.id) == Some(root))
        .collect()
}
pub fn key_pose(original: &SceneEntity, pose: &SceneEntity, time: f32) -> SceneEntity {
    let mut next = original.clone();
    let clip = next.components.animation.get_or_insert_default();
    clip.duration = clip.duration.max(time);
    for (channel, value) in SCENE[..9].iter().zip(crate::motion::scene_values(pose)) {
        if let Some(key) = clip
            .keys
            .iter_mut()
            .find(|k| k.time == time && k.channel == *channel)
        {
            key.value = value;
            continue;
        }
        if clip.keys.len() >= 16384 {
            return original.clone();
        }
        clip.keys.push(Key {
            channel: channel.to_string(),
            time,
            value,
            easing: Default::default(),
            interpolation: Default::default(),
            incoming: 0.,
            outgoing: 0.,
        });
    }
    next
}
#[derive(Default)]
pub struct Sheet {
    selected: BTreeSet<(u32, u32)>,
    root: Option<u32>,
    length: f32,
    looping: bool,
    event: String,
}
impl Sheet {
    pub fn record(&self, original: &SceneEntity, pose: &SceneEntity, time: f32) -> SceneEntity {
        let mut next = key_pose(original, pose, time);
        if let Some(c) = &mut next.components.animation {
            c.looping = self.looping;
        }
        next
    }
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        all: &[SceneEntity],
        active: &mut Option<u32>,
        timeline: &mut Timeline,
        prefs: &crate::preferences::Preferences,
        commands: &mut Vec<UiCommand>,
    ) {
        let Some(id) = *active else { return };
        let tracks = bones(all, id);
        let Some(first) = tracks.first() else {
            ui.weak("Add bones under a skeleton to animate.");
            return;
        };
        let root = skeleton(all, id);
        if root != self.root {
            *self = Self {
                root,
                length: tracks
                    .iter()
                    .filter_map(|b| b.components.animation.as_ref().map(|c| c.duration))
                    .fold(2., f32::max),
                looping: tracks
                    .iter()
                    .find_map(|e| e.components.animation.as_ref().map(|c| c.looping))
                    .unwrap_or(false),
                ..Default::default()
            };
        }
        let current = tracks.iter().copied().find(|e| e.id == id).unwrap_or(first);
        let clips = || {
            tracks
                .iter()
                .filter_map(|e| e.components.animation.as_deref())
        };
        let end = clips().map(Clip::end).fold(0., f32::max);
        self.length = self.length.max(end);
        let enabled = !ui.ctx().egui_wants_keyboard_input() && !egui::Popup::is_any_open(ui.ctx());
        let key = |s| enabled && ui.input(|i| prefs.pressed(i, s));
        let (play, insert, marker, delete, escape, all_keys, home, last) = (
            key("Space"),
            key("I"),
            key("M"),
            key("Delete") || key("X"),
            key("Escape"),
            key("Ctrl+A"),
            key("Home"),
            key("End"),
        );
        if escape {
            self.selected.clear();
            timeline.preview = false;
            timeline.playing = false;
        }
        if home || last {
            timeline.seek(if last { end } else { 0. });
        }
        if timeline.playing {
            timeline.time += ui.input(|i| i.stable_dt.min(0.1));
            if timeline.time >= end {
                if self.looping && end > 0. {
                    timeline.time %= end
                } else {
                    timeline.seek(end);
                }
            }
            ui.ctx().request_repaint();
        }
        let mut event_clip = current
            .components
            .animation
            .as_deref()
            .cloned()
            .unwrap_or_default();
        let mut events_changed = false;
        let mut ease = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if timeline.playing { "Pause" } else { "Play" })
                .clicked()
                || play
            {
                if timeline.time >= end {
                    timeline.time = 0.;
                }
                timeline.playing = !timeline.playing;
                timeline.preview = true;
            }
            if ui.button("Rest").clicked() {
                timeline.playing = false;
                timeline.preview = false;
            }
            if ui.checkbox(&mut self.looping, "Loop").changed() {
                let mut batch = all.to_vec();
                for e in &mut batch {
                    if tracks.iter().any(|b| b.id == e.id)
                        && let Some(c) = &mut e.components.animation
                    {
                        c.looping = self.looping;
                    }
                }
                commands.push(UiCommand::ReplaceScene(batch));
            }
            ui.add(
                egui::DragValue::new(&mut self.length)
                    .speed(0.05)
                    .range(end.max(0.1)..=86400.)
                    .suffix(" s"),
            );
            if ui.button("+ Pose   I").clicked() || insert {
                let mut pose = (*current).clone();
                if timeline.preview {
                    crate::motion::pose(&mut pose, timeline.time);
                }
                let mut next = key_pose(current, &pose, timeline.time);
                next.components.animation.as_mut().unwrap().looping = self.looping;
                commands.push(UiCommand::UpdateEntity(next));
            }
            ui.add_enabled_ui(!self.selected.is_empty(), |ui| {
                use crate::motion::Ease::*;
                let current = tracks.iter().find_map(|e| {
                    e.components
                        .animation
                        .as_ref()?
                        .keys
                        .iter()
                        .find(|k| self.selected.contains(&(e.id, k.time.to_bits())))
                        .map(|k| k.easing)
                });
                ui.menu_button("Easing", |ui| {
                    ui.weak("From selected poses");
                    for choice in [Linear, In, Out, InOut, Sine, Back] {
                        if ui
                            .selectable_label(current == Some(choice), format!("{choice:?}"))
                            .clicked()
                        {
                            ease = Some(choice);
                            ui.close();
                        }
                    }
                });
            });
            let mut add = marker;
            ui.menu_button("Events", |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.event)
                            .hint_text("Event name")
                            .desired_width(128.),
                    );
                    add |= ui.button("Add here").clicked();
                });
                let mut remove = None;
                for (i, m) in event_clip.events.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("Go").clicked() {
                            timeline.seek(m.time);
                        }
                        events_changed |= ui
                            .add(
                                egui::DragValue::new(&mut m.time)
                                    .range(0.0..=self.length)
                                    .speed(0.01),
                            )
                            .changed();
                        let prev = m.name.clone();
                        if ui.text_edit_singleline(&mut m.name).changed() {
                            if m.name.trim().is_empty() {
                                m.name = prev;
                            } else {
                                events_changed = true;
                            }
                        }
                        if ui.button("×").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    event_clip.events.remove(i);
                    events_changed = true;
                }
            });
            if add && event_clip.events.len() < 4096 {
                let name = if self.event.trim().is_empty() {
                    format!("Event {}", event_clip.events.len() + 1)
                } else {
                    self.event.trim().to_owned()
                };
                event_clip.events.push(Marker {
                    name,
                    time: timeline.time,
                });
                events_changed = true;
            }
            ui.colored_label(TEAL, format!("{:.3} s", timeline.time));
        });
        if events_changed {
            let mut next = current.clone();
            event_clip.duration = self.length.max(event_clip.duration);
            event_clip.looping = self.looping;
            next.components.animation = Some(Box::new(event_clip));
            commands.push(UiCommand::UpdateEntity(next));
        }
        let width = (ui.available_width() - 12.).max(210.);
        let (r, ruler) = ui.allocate_exact_size(vec2(width, 24.), Sense::click_and_drag());
        let start = r.left() + 137.;
        let scale = (r.right() - start - 10.) / self.length;
        let x = |t: f32| start + t * scale;
        let time =
            |p: egui::Pos2| (((p.x - start) / scale * 30.).round() / 30.).clamp(0., self.length);
        for n in 0..=8 {
            let t = self.length * n as f32 / 8.;
            ui.painter().text(
                pos2(x(t), r.center().y),
                egui::Align2::CENTER_CENTER,
                format!("{t:.2}"),
                egui::FontId::monospace(11.),
                C::LIGHT_GRAY,
            );
        }
        if (ruler.dragged() || ruler.clicked())
            && let Some(p) = ruler.interact_pointer_pos()
        {
            timeline.seek(time(p));
        }
        let mut marquee = None;
        let mut points = vec![];
        let mut shift = None;
        egui::ScrollArea::vertical()
            .id_salt("bone-rows")
            .show(ui, |ui| {
                for bone in &tracks {
                    let (row, response) =
                        ui.allocate_exact_size(vec2(width, 24.), Sense::click_and_drag());
                    let p = ui.painter();
                    p.rect_filled(
                        row,
                        3.,
                        if current.id == bone.id {
                            C::from_rgb(28, 66, 74)
                        } else {
                            C::from_rgb(20, 39, 48)
                        },
                    );
                    p.with_clip_rect(row.with_max_x(start - 9.)).text(
                        row.left_center() + vec2(8., 0.),
                        egui::Align2::LEFT_CENTER,
                        &bone.name,
                        egui::FontId::proportional(13.),
                        TEAL,
                    );
                    if response.clicked() {
                        *active = Some(bone.id);
                        if let Some(pos) = response.interact_pointer_pos().filter(|p| p.x >= start)
                        {
                            timeline.seek(time(pos));
                        }
                    }
                    if response.dragged()
                        && let Some((a, b)) =
                            ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
                    {
                        marquee = Some(Rect::from_two_pos(a, b));
                    }
                    let cursor = Rect::from_center_size(
                        pos2(x(timeline.time), row.center().y),
                        vec2(10., row.height()),
                    );
                    p.vline(cursor.center().x, row.y_range(), (2., TEAL));
                    let line = ui
                        .interact(
                            cursor,
                            ui.scope_id().with(("playhead", bone.id)),
                            Sense::drag(),
                        )
                        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    if line.dragged()
                        && let Some(p) = line.interact_pointer_pos()
                    {
                        timeline.seek(time(p));
                    }
                    let Some(clip) = &bone.components.animation else {
                        continue;
                    };
                    for m in &clip.events {
                        let at = pos2(x(m.time), row.top() + 4.);
                        p.circle_filled(at, 3., GOLD);
                        ui.interact(
                            Rect::from_center_size(at, vec2(8., 8.)),
                            ui.scope_id().with((bone.id, &m.name, m.time.to_bits())),
                            Sense::hover(),
                        )
                        .on_hover_text(&m.name);
                    }
                    let times: BTreeSet<_> = clip.keys.iter().map(|k| k.time.to_bits()).collect();
                    for (ordinal, bits) in times.into_iter().enumerate() {
                        let t = f32::from_bits(bits);
                        let at = pos2(x(t), row.center().y);
                        let item = (bone.id, bits);
                        points.push((item, at));
                        let hit = ui.interact(
                            Rect::from_center_size(at, vec2(14., 14.)),
                            ui.scope_id().with(("pose", bone.id, ordinal)),
                            Sense::click_and_drag(),
                        );
                        if hit.clicked() || hit.drag_started() {
                            if !self.selected.contains(&item) && !ui.input(|i| i.modifiers.shift) {
                                self.selected.clear();
                            }
                            self.selected.insert(item);
                            *active = Some(bone.id);
                            timeline.seek(t);
                        }
                        if hit.dragged()
                            && let Some(p) = hit.interact_pointer_pos()
                        {
                            shift = Some(time(p) - t);
                        }
                        p.add(egui::Shape::convex_polygon(
                            vec![
                                at - vec2(6., 0.),
                                at - vec2(0., 6.),
                                at + vec2(6., 0.),
                                at + vec2(0., 6.),
                            ],
                            if self.selected.contains(&item) {
                                GOLD
                            } else {
                                C::WHITE
                            },
                            egui::Stroke::NONE,
                        ));
                    }
                }
            });
        if let Some(area) = marquee {
            ui.painter().rect_filled(area, 1., BLUE.gamma_multiply(0.2));
            ui.painter()
                .rect_stroke(area, 1., (1., BLUE), egui::StrokeKind::Inside);
        }
        if all_keys || marquee.is_some() {
            self.selected = points
                .into_iter()
                .filter(|(_, p)| all_keys || marquee.is_some_and(|r| r.contains(*p)))
                .map(|(item, _)| item)
                .collect();
        }
        if (ease.is_some() || delete || shift.is_some_and(|d| d != 0.)) && !self.selected.is_empty()
        {
            let mut batch = all.to_vec();
            let delta = shift.unwrap_or(0.);
            let mut moved = BTreeSet::new();
            for e in &mut batch {
                if let Some(clip) = &mut e.components.animation {
                    clip.keys.retain_mut(|k| {
                        if !self.selected.contains(&(e.id, k.time.to_bits())) {
                            return true;
                        }
                        if delete {
                            return false;
                        }
                        if let Some(value) = ease {
                            k.easing = value;
                        }
                        k.time += delta;
                        moved.insert((e.id, k.time.to_bits()));
                        true
                    });
                    if moved.iter().any(|(id, _)| *id == e.id) {
                        clip.duration = clip.duration.max(self.length);
                    }
                }
            }
            if crate::project::validate(&batch).is_ok() {
                commands.push(UiCommand::ReplaceScene(batch));
                self.selected = moved;
                if !delete {
                    timeline.seek((timeline.time + delta).clamp(0., self.length));
                }
            }
        }
    }
}
