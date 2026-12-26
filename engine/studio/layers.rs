use super::tools::Action;
use super::*;
use std::collections::BTreeSet;
#[derive(Clone)]
struct Drag(Vec<usize>);
#[derive(Default)]
pub struct Layers {
    pub motion_open: bool,
    pub tool: canvas::vector::Tool,
    pub stroke: Vec<Pos2>,
    pub simplify: f32,
    pub boolean_action: Option<&'static str>,
    pub marquee_start: Option<Pos2>,
    pub pan: Vec2,
    pub snap: bool,
    pub grid: bool,
    pub step: f32,
    pub preview: Option<f32>,
    pub guides: Vec<(usize, f32)>,
    pub multiple: Vec<Vec<usize>>,
    pub filter: String,
    pub issue: String,
    clip: Vec<Element>,
    drop: Option<(Vec<usize>, Vec<usize>, bool)>,
}
pub(super) fn names(items: &[Element], set: &mut BTreeSet<String>) {
    for item in items {
        set.insert(item.id.clone());
        names(&item.children, set);
    }
}
fn rename(item: &mut Element, set: &mut BTreeSet<String>) {
    let base = if item.id.is_empty() {
        &item.kind
    } else {
        &item.id
    };
    let mut i = 1;
    while !set.insert(format!("{base} {i}")) {
        i += 1;
    }
    item.id = format!("{base} {i}");
    for e in &mut item.children {
        rename(e, set);
    }
}
impl Layers {
    pub fn tree(
        &mut self,
        ui: &mut Ui,
        children: &mut [Element],
        parent: &[usize],
        selected: &mut Vec<usize>,
    ) -> bool {
        let mut changed = false;
        for (i, c) in children.iter_mut().enumerate() {
            let mut path = parent.to_vec();
            path.push(i);
            let name = if c.id.is_empty() { &c.kind } else { &c.id };
            if name.to_lowercase().contains(&self.filter.to_lowercase()) {
                ui.push_id(&path, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space((parent.len().min(4) * 8) as f32);
                        if crate::icons::button(
                            ui,
                            crate::icons::Icon::Eye,
                            "Toggle visibility",
                            false,
                            if c.visible { TEAL } else { C::GRAY },
                        ) {
                            c.visible = !c.visible;
                            changed = true;
                        }
                        if crate::icons::button(
                            ui,
                            crate::icons::Icon::Lock,
                            "Lock or unlock",
                            false,
                            if c.locked { GOLD } else { C::GRAY },
                        ) {
                            c.locked = !c.locked;
                            changed = true;
                        }
                        let label = egui::Button::selectable(
                            *selected == path || self.multiple.contains(&path),
                            name,
                        )
                        .sense(Sense::click_and_drag())
                        .truncate();
                        let r = ui
                            .add_sized([ui.available_width(), 22.], label)
                            .on_hover_text(format!(
                                "{} · {}\nShift-click to extend. Drop before, or hold Alt to nest.",
                                c.kind, name
                            ));
                        r.dnd_set_drag_payload(Drag(path.clone()));
                        if let Some(payload) = r.dnd_release_payload::<Drag>() {
                            self.drop = Some((
                                payload.0.clone(),
                                path.clone(),
                                ui.input(|i| i.modifiers.alt),
                            ));
                        }
                        if r.clicked() || r.secondary_clicked() {
                            let extend = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                            if extend
                                && selected.len() == path.len()
                                && selected.starts_with(parent)
                            {
                                if !self.multiple.contains(selected) {
                                    self.multiple.push(selected.clone());
                                }
                                if !self.multiple.contains(&path) {
                                    self.multiple.push(path.clone());
                                }
                            } else if !r.secondary_clicked() || !self.multiple.contains(&path) {
                                self.multiple.clear();
                            }
                            selected.clone_from(&path);
                        }
                    });
                });
            }
            changed |= self.tree(ui, &mut c.children, &path, selected);
        }
        changed
    }
    pub fn root_drop(&mut self, ui: &mut Ui, selected: &mut Vec<usize>) {
        let r = ui
            .add_sized(
                [ui.available_width(), 26.],
                egui::Button::selectable(selected.is_empty(), "Canvas root"),
            )
            .on_hover_text("Drop here to move a layer to the root");
        if r.clicked() {
            selected.clear();
            self.multiple.clear();
        }
        if r.dnd_hover_payload::<Drag>().is_some() {
            ui.painter()
                .rect_stroke(r.rect, 4., (1., TEAL), egui::StrokeKind::Inside);
        }
        if let Some(source) = r.dnd_release_payload::<Drag>() {
            self.drop = Some((source.0.clone(), vec![], true));
        }
    }
    pub fn boolean(
        &mut self,
        canvas: &mut Canvas,
        selected: &mut Vec<usize>,
        action: &str,
    ) -> bool {
        self.issue.clear();
        if action == "Separate" {
            if canvas
                .at(selected)
                .is_some_and(|e| e.kind == "BooleanGroup")
            {
                return self.execute(canvas, selected, Action::Ungroup);
            }
            self.issue = "Select a Boolean group to separate".into();
            return false;
        }
        if action == "Flatten" {
            if canvas
                .at(selected)
                .is_some_and(|e| e.kind == "BooleanGroup" && canvas::vector::flatten(e))
            {
                return true;
            }
            self.issue = "Flatten needs a nonempty group with at most 4096 points".into();
            return false;
        }
        if selected.is_empty()
            || self.multiple.len() < 2
            || !self.multiple.contains(selected)
            || !self.multiple.iter().all(|p| {
                p.len() == selected.len()
                    && p[..p.len() - 1] == selected[..selected.len() - 1]
                    && canvas
                        .at(p)
                        .is_some_and(|e| !e.locked && canvas::vector::operand(e))
            })
        {
            self.issue = "Select two or more unlocked sibling shapes".into();
            return false;
        }
        let active = selected.clone();
        let index = self.multiple.iter().filter(|p| **p < active).count();
        let mut before = canvas.clone();
        if !self.execute(&mut before, selected, Action::Group) {
            return false;
        }
        let e = before.at(selected).unwrap();
        e.kind = "BooleanGroup".into();
        e.operation = action.into();
        e.color = e.children[index].color;
        if action == "Subtract" {
            e.children[..=index].rotate_right(1);
        }
        *canvas = before;
        true
    }
    pub fn reorder(&mut self, canvas: &mut Canvas, selected: &mut Vec<usize>) -> bool {
        let Some((mut src, mut dst, nest)) = self.drop.take() else {
            return false;
        };
        if dst.starts_with(&src) || canvas.at(&src).is_none_or(|e| e.locked) {
            return false;
        }
        if nest
            && !dst.is_empty()
            && canvas
                .at(&dst)
                .is_none_or(|e| e.kind == "ImageMask" || e.locked)
        {
            return false;
        }
        let Some(i) = src.pop() else {
            return false;
        };
        if dst.starts_with(&src) && dst.len() > src.len() && dst[src.len()] > i {
            dst[src.len()] -= 1;
        }
        let mut origin = Vec2::ZERO;
        for k in 1..=src.len() {
            let e = canvas.at(&src[..k]).unwrap();
            origin += vec2(e.x, e.y);
        }
        let mut element = canvas.list(&src).unwrap().remove(i);
        let index = if nest {
            canvas.list(&dst).unwrap().len()
        } else {
            dst.pop().unwrap()
        };
        for k in 1..=dst.len() {
            let e = canvas.at(&dst[..k]).unwrap();
            origin -= vec2(e.x, e.y);
        }
        element.x += origin.x;
        element.y += origin.y;
        canvas.list(&dst).unwrap().insert(index, element);
        dst.push(index);
        *selected = dst;
        self.multiple.clear();
        true
    }
    pub fn execute(
        &mut self,
        canvas: &mut Canvas,
        selected: &mut Vec<usize>,
        action: Action,
    ) -> bool {
        use Action::*;
        let mut used = BTreeSet::new();
        names(&canvas.children, &mut used);
        let mut parent = selected.clone();
        let current = parent.pop();
        let Some(list) = canvas.list(&parent) else {
            return false;
        };
        let mut ids = self
            .multiple
            .iter()
            .filter(|p| p.len() == parent.len() + 1 && p.starts_with(&parent))
            .filter_map(|p| p.last().copied())
            .chain(current)
            .filter(|&i| i < list.len())
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() && !matches!(action, Paste | Add) {
            return false;
        }
        if action == Copy {
            self.clip = ids.iter().map(|&i| list[i].clone()).collect();
            return false;
        }
        let mut next = Vec::new();
        match action {
            Add | Duplicate | Paste => {
                let mut batch = match action {
                    Add => vec![Element::default()],
                    Duplicate => ids.iter().map(|&i| list[i].clone()).collect(),
                    _ => self.clip.clone(),
                };
                if batch.is_empty() {
                    return false;
                }
                for e in &mut batch {
                    rename(e, &mut used);
                    e.x += 16.;
                    e.y += 16.;
                    next.push(list.len());
                    list.push(e.clone());
                }
            }
            Delete | Group | Front | Back => {
                let mut batch = ids
                    .iter()
                    .rev()
                    .map(|&i| list.remove(i))
                    .collect::<Vec<_>>();
                batch.reverse();
                match action {
                    Group => {
                        let bounds = batch.iter().fold(Rect::NOTHING, |r, e| {
                            r.union(Rect::from_min_size(pos2(e.x, e.y), vec2(e.width, e.height)))
                        });
                        for e in &mut batch {
                            e.x -= bounds.min.x;
                            e.y -= bounds.min.y;
                        }
                        let mut group = Element {
                            x: bounds.min.x,
                            y: bounds.min.y,
                            width: bounds.width(),
                            height: bounds.height(),
                            color: [0; 4],
                            id: "Group".into(),
                            ..Default::default()
                        };
                        rename(&mut group, &mut used);
                        group.children = batch;
                        next.push(ids[0]);
                        list.insert(ids[0], group);
                    }
                    Front => {
                        next.extend(list.len()..list.len() + batch.len());
                        list.extend(batch);
                    }
                    Back => {
                        next.extend(0..batch.len());
                        list.splice(..0, batch);
                    }
                    _ => {}
                }
            }
            Ungroup => {
                let i = ids[0];
                if list[i].children.is_empty() {
                    return false;
                }
                let mut parent = list.remove(i);
                for e in &mut parent.children {
                    e.x += parent.x;
                    e.y += parent.y;
                }
                next.extend(i..i + parent.children.len());
                list.splice(i..i, parent.children);
            }
            AlignX | AlignY | Distribute => {
                ids.sort_by(|&a, &b| list[a].x.total_cmp(&list[b].x));
                let x = list[ids[0]].x;
                let top = ids.iter().map(|&i| list[i].y).fold(f32::INFINITY, f32::min);
                let step = if action == Distribute && ids.len() > 1 {
                    (list[*ids.last().unwrap()].x - x) / (ids.len() - 1) as f32
                } else {
                    0.
                };
                for (j, &i) in ids.iter().enumerate() {
                    if action == AlignY {
                        list[i].y = top;
                    } else {
                        list[i].x = x + step * j as f32;
                    }
                }
                return true;
            }
            Hide | Lock => {
                for i in ids {
                    let e = &mut list[i];
                    if action == Hide {
                        e.visible = !e.visible;
                    } else {
                        e.locked = !e.locked;
                    }
                }
                return true;
            }
            _ => return false,
        }
        self.multiple = next
            .iter()
            .map(|i| {
                let mut p = parent.clone();
                p.push(*i);
                p
            })
            .collect();
        *selected = self.multiple.last().cloned().unwrap_or(parent);
        true
    }
}
impl Layers {
    pub fn guidance(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        canvas_rect: Rect,
        view: &View<'_>,
        canvas: &mut Canvas,
    ) {
        let s = view.scale;
        let p = ui.painter_at(area);
        for axis in 0..2 {
            let other = 1 - axis;
            let mut size = area.size();
            size[other] = 16.;
            let ruler = Rect::from_min_size(area.min, size);
            let r = ui
                .interact(ruler, ui.scope_id().with(("ruler", axis)), Sense::click())
                .on_hover_text("Click to place a guide");
            if r.clicked()
                && let Some(at) = r.interact_pointer_pos()
            {
                self.guides
                    .push((axis, ((at[axis] - canvas_rect.min[axis]) / s).round()));
            }
            let spacing = 8. * (64. / s).log2().ceil().exp2() / 8.;
            let mut unit =
                ((area.min[axis] - canvas_rect.min[axis]) / s / spacing).floor() * spacing;
            p.rect_filled(ruler, 0., C::from_rgb(35, 47, 63));
            for _ in 0..128 {
                let x = canvas_rect.min[axis] + unit * s;
                if x > area.max[axis] {
                    break;
                }
                let mut a = area.min;
                a[axis] = x;
                let mut b = a;
                b[other] += 6.;
                p.line_segment([a, b], (1., C::GRAY));
                p.text(
                    a + vec2(2., 2.),
                    Align2::LEFT_TOP,
                    format!("{unit:.0}"),
                    FontId::monospace(9.),
                    C::LIGHT_GRAY,
                );
                if self.grid {
                    a[other] += 16.;
                    b[other] = area.max[other];
                    p.line_segment([a, b], (1., C::from_white_alpha(12)));
                }
                unit += spacing;
            }
        }
        let line = |axis: usize, x: f32, color: C| {
            let mut a = area.min;
            let mut b = area.max;
            a[axis] = x;
            b[axis] = x;
            p.line_segment([a, b], (1., color));
        };
        for &(axis, v) in &self.guides {
            line(axis, canvas_rect.min[axis] + v * s, TEAL);
        }
        for path in &self.multiple {
            if let Some(&r) = view.bounds.get(path) {
                p.rect_stroke(r, 0., (1., BLUE), egui::StrokeKind::Outside);
            }
        }
        if self.multiple.len() > 1 || !self.snap || !view.moved || ui.input(|i| i.modifiers.alt) {
            return;
        }
        let Some(&r) = view.bounds.get(view.selected) else {
            return;
        };
        let Some(e) = canvas.at(view.selected) else {
            return;
        };
        if e.locked {
            return;
        }
        let delta = ui.input(|i| i.pointer.delta());
        for axis in 0..2 {
            let mut best = 4.;
            let mut shift = 0.;
            let mut target = None;
            let mut consider = |x: f32| {
                for at in [r.min[axis], r.center()[axis], r.max[axis]] {
                    let d = x - at - delta[axis];
                    if d.abs() < best {
                        best = d.abs();
                        shift = d;
                        target = Some(x);
                    }
                }
            };
            for &(a, v) in &self.guides {
                if a == axis {
                    consider(canvas_rect.min[axis] + v * s);
                }
            }
            for (path, b) in &view.bounds {
                if path.starts_with(view.selected) {
                    continue;
                }
                for x in [b.min[axis], b.center()[axis], b.max[axis]] {
                    consider(x);
                }
            }
            if self.grid && target.is_none() {
                let x = (r.min[axis] + delta[axis] - canvas_rect.min[axis]) / s;
                let grid = (x / self.step.max(1.)).round() * self.step.max(1.);
                if (grid - x).abs() * s < 3. {
                    shift = (grid - x) * s;
                    target = Some(canvas_rect.min[axis] + grid * s);
                }
            }
            if let Some(x) = target {
                line(axis, x, PINK);
                let key = ui
                    .scope_id()
                    .with(("residual", axis, view.selected.as_slice()));
                let prev = if ui.input(|i| i.pointer.any_pressed()) {
                    0.
                } else {
                    ui.data(|d| d.get_temp::<f32>(key)).unwrap_or_default()
                };
                if (prev - shift).abs() < 4. {
                    if axis == 0 {
                        e.x += shift / s;
                    } else {
                        e.y += shift / s;
                    }
                    ui.data_mut(|d| d.insert_temp(key, prev - shift));
                } else {
                    if axis == 0 {
                        e.x += prev / s;
                    } else {
                        e.y += prev / s;
                    }
                    ui.data_mut(|d| d.insert_temp(key, 0f32));
                }
            }
        }
    }
}
pub fn properties(ui: &mut Ui, e: &mut Element) -> bool {
    let mut changed = false;
    let interactive = matches!(
        e.kind.as_str(),
        "Button" | "TextInput" | "Slider" | "Toggle" | "Checkbox" | "Dropdown"
    );
    let tab_id = ui.scope_id().with(("properties", &e.kind));
    let mut tab = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        for (i, label) in ["Layout", "Style", "Effects", "Input"]
            .into_iter()
            .enumerate()
        {
            if i != 3 || interactive {
                ui.selectable_value(&mut tab, i, label);
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(tab_id, tab));
    ui.separator();
    let heading = |ui: &mut Ui, name: &str, color: C| {
        ui.add_space(3.);
        ui.colored_label(color, egui::RichText::new(name).strong());
    };
    if tab == 0 {
        heading(ui, "Transform", TEAL);
        changed |= angle(ui, "Rotation", &mut e.rotation);
        egui::Grid::new("pairs")
            .num_columns(3)
            .spacing([10., 6.])
            .show(ui, |ui| {
                for (label, pair) in [
                    ("Pivot", &mut e.pivot),
                    ("Anchor", &mut e.anchor),
                    ("Scale", &mut e.scale),
                    ("Min", &mut e.min_size),
                    ("Max", &mut e.max_size),
                ] {
                    ui.colored_label(if label == "Scale" { GOLD } else { BLUE }, label);
                    for v in pair {
                        changed |= ui
                            .add_sized([62., 22.], egui::DragValue::new(v).speed(0.02))
                            .changed();
                    }
                    ui.end_row();
                }
            });
        ui.horizontal(|ui| {
            for (v, label) in e.stretch.iter_mut().zip(["Stretch X", "Stretch Y"]) {
                changed |= ui.checkbox(v, label).changed();
            }
        });
        changed |= ui
            .add(egui::DragValue::new(&mut e.z_index).prefix("Order  "))
            .changed();
        changed |= ui.checkbox(&mut e.clip, "Clip children").changed();
        ui.separator();
        heading(ui, "Flex layout", GOLD);
        for (label, v) in [("Grow", &mut e.grow), ("Shrink", &mut e.shrink)] {
            changed |= number(ui, label, v, 0.);
        }
        if e.kind == "UILayout" {
            changed |= ui.checkbox(&mut e.wrap, "Wrap").changed();
            for (v, label) in e.padding.iter_mut().zip(["Top", "Right", "Bottom", "Left"]) {
                changed |= number(ui, label, v, 0.);
            }
            for (name, v, options) in [
                (
                    "Align",
                    &mut e.align,
                    &["Start", "Center", "End", "Stretch"][..],
                ),
                (
                    "Justify",
                    &mut e.justify,
                    &["Start", "Center", "End", "SpaceBetween", "SpaceAround"][..],
                ),
            ] {
                egui::ComboBox::from_label(name)
                    .selected_text(v.as_str())
                    .show_ui(ui, |ui| {
                        for &o in options {
                            changed |= ui.selectable_value(v, o.to_string(), o).changed();
                        }
                    });
            }
        }
    }
    if tab == 1 {
        heading(ui, "Fill", TEAL);
        changed |= ui
            .add(egui::Slider::new(&mut e.opacity, 0.0..=1.).text("Opacity"))
            .changed();
        ui.horizontal_wrapped(|ui| {
            ui.label("Corners");
            for v in &mut e.radius {
                changed |= ui.add(egui::DragValue::new(v).range(0.0..=2048.)).changed();
            }
        });
        changed |= number(ui, "Blur", &mut e.blur, 0.);
        for f in &mut e.fills {
            ui.horizontal(|ui| {
                changed |= ui
                    .color_edit_button_srgba_unmultiplied(&mut f.color)
                    .changed();
                if let Some(end) = &mut f.end {
                    changed |= ui.color_edit_button_srgba_unmultiplied(end).changed();
                }
                changed |= ui.checkbox(&mut f.radial, "Radial").changed();
            });
            changed |= angle(ui, "Angle", &mut f.angle);
        }
        if ui
            .button("Add gradient")
            .on_hover_text("Layer a linear or radial fill")
            .clicked()
            && e.fills.len() < 16
        {
            e.fills.push(crate::canvas::Fill {
                color: e.color,
                end: Some([96, 214, 220, 255]),
                angle: 0.,
                radial: false,
            });
            changed = true;
        }
        if !e.fills.is_empty() && ui.button("Remove top fill").clicked() {
            e.fills.pop();
            changed = true;
        }
    }
    if tab == 1 && matches!(e.kind.as_str(), "Button" | "TextInput" | "TextSpace") {
        ui.collapsing("Typography", |ui| {
            changed |= ui
                .add(
                    egui::Slider::new(&mut e.weight, 100..=900)
                        .step_by(100.)
                        .text("Weight"),
                )
                .changed();
            changed |= number(ui, "Line height", &mut e.line_height, 0.);
            changed |= number(ui, "Letter spacing", &mut e.letter_spacing, -100.);
            changed |= ui.checkbox(&mut e.text_wrap, "Wrap text").changed();
            ui.horizontal(|ui| {
                for v in [
                    canvas::VerticalAlign::Top,
                    canvas::VerticalAlign::Center,
                    canvas::VerticalAlign::Bottom,
                ] {
                    changed |= ui
                        .selectable_value(&mut e.vertical_align, v, format!("{v:?}"))
                        .changed();
                }
            });
            for (field, values) in [
                (&mut e.text_align, ["Left", "Center", "Right"]),
                (&mut e.overflow, ["Visible", "Clip", "Ellipsis"]),
            ] {
                ui.horizontal(|ui| {
                    for option in values {
                        changed |= ui.selectable_value(field, option.into(), option).changed();
                    }
                });
            }
        });
    }
    if tab == 2 {
        heading(ui, "Image & blending", PINK);
        egui::ComboBox::from_label("Filter")
            .selected_text(format!("{:?}", e.effect))
            .show_ui(ui, |ui| {
                for fx in [
                    canvas::Effect::None,
                    canvas::Effect::Grayscale,
                    canvas::Effect::Sepia,
                    canvas::Effect::Invert,
                ] {
                    changed |= ui
                        .selectable_value(&mut e.effect, fx, format!("{fx:?}"))
                        .changed();
                }
            });
        egui::ComboBox::from_label("Blend")
            .selected_text(&e.blend)
            .show_ui(ui, |ui| {
                for mode in [
                    "Normal",
                    "Add",
                    "Multiply",
                    "Screen",
                    "Overlay",
                    "Difference",
                ] {
                    changed |= ui
                        .selectable_value(&mut e.blend, mode.into(), mode)
                        .changed();
                }
            });
        heading(ui, "Shadows", GOLD);
        if !matches!(e.blend.as_str(), "Normal" | "Add") {
            ui.horizontal(|ui| {
                ui.label("Blend tint");
                changed |= ui.color_edit_button_srgb(&mut e.tint).changed();
            });
        }
        for (i, shadow) in e.shadows.iter_mut().enumerate() {
            ui.push_id(("shadow", i), |ui| {
                ui.horizontal(|ui| {
                    changed |= ui
                        .color_edit_button_srgba_unmultiplied(&mut shadow.color)
                        .changed();
                    changed |= ui.checkbox(&mut shadow.inner, "Inner").changed();
                });
                changed |= number(ui, "Blur", &mut shadow.blur, 0.);
                for (v, t) in shadow.offset.iter_mut().zip(["Offset X", "Offset Y"]) {
                    changed |= number(ui, t, v, -1024.);
                }
            });
        }
        if ui
            .button("Add shadow")
            .on_hover_text("Add a drop or inner shadow")
            .clicked()
            && e.shadows.len() < 16
        {
            e.shadows.push(canvas::Shadow {
                color: [0, 0, 0, 100],
                offset: [0., 4.],
                blur: 6.,
                inner: false,
            });
            changed = true;
        }
        if !e.shadows.is_empty() && ui.button("Remove last shadow").clicked() {
            e.shadows.pop();
            changed = true;
        }
    }
    if tab == 1 {
        ui.separator();
        heading(ui, "Stroke", BLUE);
        changed |= ui
            .color_edit_button_srgba_unmultiplied(&mut e.stroke)
            .changed();
        changed |= ui
            .add(
                egui::DragValue::new(&mut e.stroke_width)
                    .range(0.0..=1024.)
                    .prefix("Width  "),
            )
            .on_hover_text("Outline width in design units")
            .changed();
        changed |= ui
            .add(
                egui::DragValue::new(&mut e.miter_limit)
                    .range(1.0..=32.)
                    .prefix("Miter  "),
            )
            .on_hover_text("Bevel joins beyond this length ratio")
            .changed();
        ui.horizontal(|ui| {
            use canvas::StrokeAlign::*;
            for a in [Inner, Center, Outer] {
                changed |= ui
                    .selectable_value(&mut e.stroke_align, a, format!("{a:?}"))
                    .changed();
            }
        });

        ui.horizontal(|ui| {
            for mode in [canvas::StrokeMode::Shape, canvas::StrokeMode::Pixels] {
                changed |= ui
                    .selectable_value(&mut e.stroke_mode, mode, format!("{mode:?}"))
                    .on_hover_text("Pixels follows image alpha or text glyphs")
                    .changed();
            }
        });
        ui.weak("Additional shape outlines");
        for (i, stroke) in e.strokes.iter_mut().enumerate() {
            ui.push_id(("stroke", i), |ui| {
                ui.horizontal(|ui| {
                    changed |= ui
                        .color_edit_button_srgba_unmultiplied(&mut stroke.color)
                        .changed();
                    changed |= number(ui, "Width", &mut stroke.width, 0.);
                });
                for (v, t) in stroke.dash.iter_mut().zip(["Dash", "Gap"]) {
                    changed |= number(ui, t, v, 0.);
                }
                ui.horizontal(|ui| {
                    for align in [
                        canvas::StrokeAlign::Inner,
                        canvas::StrokeAlign::Center,
                        canvas::StrokeAlign::Outer,
                    ] {
                        changed |= ui
                            .selectable_value(&mut stroke.align, align, format!("{align:?}"))
                            .changed();
                    }
                });
                for (title, v, values) in [
                    ("Cap", &mut stroke.cap, ["Butt", "Round", "Square"]),
                    ("Join", &mut stroke.join, ["Miter", "Round", "Bevel"]),
                ] {
                    egui::ComboBox::from_label(title)
                        .selected_text(v.as_str())
                        .show_ui(ui, |ui| {
                            for option in values {
                                changed |= ui.selectable_value(v, option.into(), option).changed();
                            }
                        });
                }
            });
        }
        if ui
            .button("Add stroke")
            .on_hover_text("Layer another outline over the fill")
            .clicked()
            && e.strokes.len() < 16
        {
            e.strokes.push(canvas::Pen {
                color: [255; 4],
                width: 2.,
                align: Default::default(),
                dash: [0.; 2],
                join: "Miter".into(),
                cap: "Butt".into(),
            });
            changed = true;
        }
        if !e.strokes.is_empty() && ui.button("Remove last stroke").clicked() {
            e.strokes.pop();
            changed = true;
        }
    }
    if tab == 3 {
        heading(ui, "Interaction", GOLD);
        egui::ComboBox::from_label("Cursor")
            .selected_text(&e.cursor)
            .show_ui(ui, |ui| {
                for c in ["Default", "Pointer", "Text", "Crosshair", "Grab"] {
                    changed |= ui.selectable_value(&mut e.cursor, c.into(), c).changed();
                }
            });
        for (label, v) in [
            ("Hover", &mut e.hover_color),
            ("Pressed", &mut e.pressed_color),
            ("Focus", &mut e.focus_color),
            ("Disabled tint", &mut e.disabled_color),
        ] {
            ui.horizontal(|ui| {
                let mut set = v.is_some();
                if ui.checkbox(&mut set, label).changed() {
                    *v = set.then_some(e.color);
                    changed = true;
                }
                if let Some(col) = v {
                    changed |= ui.color_edit_button_srgba_unmultiplied(col).changed();
                }
            });
        }

        changed |= ui.checkbox(&mut e.disabled, "Disabled").changed();
        changed |= ui
            .add(egui::DragValue::new(&mut e.tab_index).prefix("Tab order "))
            .changed();
        if e.kind == "TextInput" {
            changed |= ui.text_edit_singleline(&mut e.placeholder).changed();
        }
    }
    changed
}
fn angle(ui: &mut Ui, label: &str, v: &mut f32) -> bool {
    let mut x = v.to_degrees();
    if ui
        .add(
            egui::DragValue::new(&mut x)
                .prefix(format!("{label}  "))
                .speed(0.5)
                .suffix("°"),
        )
        .changed()
    {
        *v = x.to_radians();
        true
    } else {
        false
    }
}

#[test]
fn nested_clipboard_and_group_preserve_ids_and_positions() {
    let mut model = Canvas {
        children: vec![
            Element {
                id: "a".into(),
                x: 120.,
                y: 100.,
                children: vec![Element {
                    id: "child".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            Element {
                id: "b".into(),
                x: 40.,
                y: 50.,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let mut state = Layers {
        multiple: vec![vec![0], vec![1]],
        ..Default::default()
    };
    let mut selection = vec![0];
    assert!(state.execute(&mut model, &mut selection, Action::Group));
    assert_eq!(model.children.len(), 1);
    assert_eq!(model.children[0].children[0].x, 80.);
    assert!(state.execute(&mut model, &mut selection, Action::Ungroup));
    assert_eq!(model.children[0].x, 120.);
    state.execute(&mut model, &mut selection, Action::Copy);
    assert!(state.execute(&mut model, &mut selection, Action::Paste));
    assert_eq!(model.children.len(), 4);
    assert_ne!(
        model.children[0].children[0].id,
        model.children[2].children[0].id
    );
    model.validate().unwrap();
}

#[test]
fn boolean_group_retains_operands_and_moves_to_root() {
    let mut canvas = Canvas {
        children: vec![
            Element {
                id: "a".into(),
                x: 120.,
                y: 100.,
                ..Default::default()
            },
            Element {
                id: "b".into(),
                x: 170.,
                y: 130.,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let mut layers = Layers {
        multiple: vec![vec![0], vec![1]],
        ..Default::default()
    };
    let mut selected = vec![1];
    assert!(layers.boolean(&mut canvas, &mut selected, "Subtract"));
    assert_eq!(canvas.children[0].children[0].id, "b");
    layers.drop = Some((vec![0, 0], vec![], true));
    assert!(layers.reorder(&mut canvas, &mut selected));
    assert_eq!(canvas.children[1].x, 170.);
    assert_eq!(canvas.children[1].y, 130.);
}
