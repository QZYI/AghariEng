mod layers;
mod tools;
use crate::{
    assets::AssetManager,
    canvas::{self, Canvas, Element, Images, View},
    material::Catalog,
    node_image::{self, Graph, Kind, Node},
    script::SceneEntity,
    ui::{EngineMode, UiCommand},
};
use egui::{self, Align2, Color32 as C, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::HashMap;

const TEAL: C = C::from_rgb(89, 224, 199);
const BLUE: C = C::from_rgb(109, 172, 255);
const GOLD: C = C::from_rgb(253, 190, 103);
const PINK: C = C::from_rgb(211, 148, 255);
const INK: C = C::from_rgb(9, 25, 32);
fn tile(ui: &mut Ui, name: &str, color: C) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(vec2(91., 51.), Sense::click_and_drag());
    let p = ui.painter_at(r);
    p.rect_filled(
        r,
        10.,
        if response.hovered() {
            C::from_rgb(35, 83, 87)
        } else {
            C::from_rgb(23, 50, 58)
        },
    );
    let c = r.center() - vec2(0., 8.);
    match name {
        "Star" => {
            let points = (0..=10)
                .map(|i| {
                    c + Vec2::angled(std::f32::consts::TAU * (i as f32 / 10. - 0.25))
                        * if i % 2 == 0 { 10. } else { 5. }
                })
                .collect();
            p.add(egui::Shape::line(points, (1.6, GOLD)));
        }
        "Divider" => {
            p.line_segment([c - vec2(14., 0.), c + vec2(14., 0.)], (2., color));
        }
        "Toggle" => {
            p.rect_filled(Rect::from_center_size(c, vec2(28., 15.)), 8., TEAL);
            p.circle_filled(c + vec2(6., 0.), 5., INK);
        }
        "BoxShape" | "Button" | "Square" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(25., 15.)),
                if name == "Button" { 6. } else { 1. },
                (1.7, color),
                egui::StrokeKind::Inside,
            );
        }
        "SizeConstraint" | "AspectConstraint" => crate::icons::paint(
            ui,
            Rect::from_center_size(c, Vec2::splat(22.)),
            crate::icons::Icon::Scale,
            color,
        ),
        "Ring" | "Ellipse" | "EllipseMask" | "Circle" | "Rings" => {
            p.circle_stroke(c, 9., (1.6, color));
        }
        "TextSpace" => {
            p.text(
                c,
                Align2::CENTER_CENTER,
                "Aa",
                FontId::proportional(19.),
                color,
            );
        }
        "UILayout" | "ScrollableShape" | "Progress" => {
            for i in -1..=1 {
                p.rect_filled(
                    Rect::from_center_size(c + vec2(i as f32 * 9., 0.), vec2(6., 15.)),
                    1.,
                    color,
                );
            }
        }
        "Checkbox" | "Slider" | "TextInput" | "HorizontalScroll" | "Dropdown" => {
            crate::icons::paint(
                ui,
                Rect::from_center_size(c, Vec2::splat(22.)),
                match name {
                    "Checkbox" => crate::icons::Icon::Check,
                    "TextInput" => crate::icons::Icon::Font,
                    "Dropdown" => crate::icons::Icon::Dropdown,
                    _ => crate::icons::Icon::Slider,
                },
                color,
            )
        }
        "ImageMask" | "Image" => crate::icons::paint(
            ui,
            Rect::from_center_size(c, Vec2::splat(22.)),
            crate::icons::Icon::Image,
            color,
        ),
        "VectorShape" | "VectorMask" => {
            let points = [
                c - vec2(13., -4.),
                c + vec2(-3., -7.),
                c + vec2(4., 4.),
                c + vec2(13., -5.),
            ];
            for w in points.windows(2) {
                p.line_segment([w[0], w[1]], (1.5, color));
            }
            for point in points {
                p.circle_filled(point, 2.4, color);
            }
        }
        _ => {
            let symbol = match name {
                "Add" => "+",
                "Subtract" => "-",
                "Divide" => "/",
                "Multiply" => "×",
                "Power" => "x²",
                "Noise" => "░░",
                "Wave" | "Sine" => "≈",
                "Time" => "t",
                "Checker" => "▦",
                _ => name.get(..2).unwrap_or(name),
            };
            p.text(
                c,
                Align2::CENTER_CENTER,
                symbol,
                FontId::monospace(17.),
                color,
            );
        }
    }
    p.text(
        r.center() + vec2(0., 14.),
        Align2::CENTER_CENTER,
        match name {
            "SizeConstraint" => "Size limit",
            "AspectConstraint" => "Aspect ratio",
            "VectorMask" => "Vector mask",
            "EllipseMask" => "Ellipse mask",
            _ => name,
        },
        FontId::proportional(11.),
        C::from_gray(224),
    );
    response
}
fn grid(ui: &Ui, r: Rect, offset: Vec2) {
    ui.painter().rect_filled(r, 0., INK);
    let p = ui.painter().with_clip_rect(r);
    for i in 0..=(r.width() / 24.) as i32 {
        for j in 0..=(r.height() / 24.) as i32 {
            p.circle_filled(
                r.min
                    + vec2(
                        i as f32 * 24. + offset.x.rem_euclid(24.),
                        j as f32 * 24. + offset.y.rem_euclid(24.),
                    ),
                1.,
                C::from_rgb(39, 70, 76),
            );
        }
    }
}
#[derive(Default)]
pub struct Studio {
    widths: [f32; 2],
    timeline: crate::motion::Timeline,
    assets: crate::ui_assets::AssetEditor,
    folder: String,
    shelf: bool,
    layers: layers::Layers,
    pub canvas: Option<u32>,
    pub image: Option<ImageEditor>,
    selected: Vec<usize>,
    images: Images,
}
pub struct ImageEditor {
    selection: tools::Nodes,
    pub graph: Graph,
    name: String,
    create: bool,
    pan: Vec2,
    selected: u32,
    wire: Option<u32>,
    dragging_wire: bool,
    previews: HashMap<u32, egui::TextureHandle>,
    preview: Option<egui::TextureHandle>,
    last: f64,
    paused: bool,
    error: String,
    zoom: f32,
    program: Option<node_image::Program>,
    saved: Graph,
    confirm_close: bool,
    dragging: bool,
    undo: Vec<Graph>,
    redo: Vec<Graph>,
}
impl Studio {
    pub fn saved_image(&self) -> Option<&str> {
        self.image
            .as_ref()
            .filter(|image| !image.create)
            .map(|image| image.name.as_str())
    }
    pub fn active(&self) -> bool {
        self.canvas.is_some() || self.image.is_some()
    }
    pub fn animating(&self) -> bool {
        self.canvas.is_some() && self.timeline.open
    }
    pub fn clear_images(&mut self) {
        self.images = Default::default();
    }
    pub fn saved(&mut self, name: &str) {
        self.clear_images();
        if let Some(editor) = &mut self.image
            && editor.name == name
        {
            editor.create = false;
            editor.saved = editor.graph.clone();
            editor.confirm_close = false;
        }
    }
    pub fn animate(
        &mut self,
        id: u32,
        canvas: &Canvas,
        key: &str,
        time: Option<f32>,
    ) -> anyhow::Result<()> {
        fn path(list: &[Element], key: &str, out: &mut Vec<usize>) -> bool {
            for (i, e) in list.iter().enumerate() {
                out.push(i);
                if e.id == key || path(&e.children, key, out) {
                    return true;
                }
                out.pop();
            }
            false
        }
        let mut selected = vec![];
        anyhow::ensure!(
            path(&canvas.children, key, &mut selected),
            "Missing canvas element"
        );
        self.edit_canvas(id);
        self.selected = selected;
        self.timeline.open = true;
        if let Some(t) = time {
            self.timeline.seek(t);
        }
        Ok(())
    }
    pub fn edit_canvas(&mut self, id: u32) {
        self.timeline = Default::default();
        self.assets.images_only = true;
        self.layers = Default::default();
        self.layers.grid = true;
        self.layers.step = 8.;
        self.layers.snap = true;
        self.canvas = Some(id);
        self.selected.clear();
        self.image = None;
    }
    pub fn edit_image(
        &mut self,
        path: &str,
        assets: &AssetManager,
        folder: &str,
    ) -> anyhow::Result<()> {
        let create = !path.ends_with(".ahimage");
        let mut graph = Graph::default();
        let name = if create {
            let prefix = folder.trim_matches('/');
            let stem = if path.is_empty() {
                if prefix.is_empty() {
                    "Texture".to_owned()
                } else {
                    format!("{prefix}/Texture")
                }
            } else {
                graph.nodes.truncate(1);
                graph.nodes[0].kind = Kind::Image;
                graph.nodes[0].image = path.into();
                graph.output = 0;
                path.rsplit_once('.').map_or(path, |p| p.0).to_string()
            };
            let mut name = format!("{stem}.ahimage");
            let mut i = 2;
            while assets.resolve(&name)?.exists() {
                name = format!("{stem} {i}.ahimage");
                i += 1;
            }
            name
        } else {
            graph = assets.graph(path)?;
            graph.compile(assets)?;
            path.to_string()
        };
        self.canvas = None;
        self.image = Some(ImageEditor {
            selected: graph.output,
            selection: Default::default(),
            program: None,
            saved: graph.clone(),
            confirm_close: false,
            dragging: false,
            undo: vec![],
            redo: vec![],
            graph,
            name,
            create,
            pan: Vec2::ZERO,
            wire: None,
            dragging_wire: false,
            previews: Default::default(),
            preview: None,
            last: -1.,
            paused: false,
            error: String::new(),
            zoom: 1.,
        });
        Ok(())
    }
    pub fn run(&mut self, ctx: &egui::Context, frame: &Frame<'_>, commands: &mut Vec<UiCommand>) {
        if frame.mode == EngineMode::Playing {
            for entity in frame.entities {
                if let Some(mut canvas) = entity.components.canvas.clone()
                    && crate::project::visible(frame.entities, entity)
                {
                    let area = if entity.components.billboard {
                        let Some((center, _)) = crate::ui::project_to_viewport(
                            entity.transform.position,
                            frame.camera,
                            frame.viewport,
                        ) else {
                            continue;
                        };
                        let size =
                            vec2(canvas.width, canvas.height) * entity.transform.scale[0].abs();
                        let rect = Rect::from_center_size(center, size);
                        if !rect.intersects(frame.viewport) {
                            continue;
                        }
                        rect
                    } else {
                        frame.viewport
                    };
                    egui::Area::new(egui::Id::unique(("hud", entity.id)))
                        .fixed_pos(area.min)
                        .order(egui::Order::Middle)
                        .movable(false)
                        .constrain(false)
                        .show(ctx, |ui| {
                            ui.set_min_size(area.size());
                            ui.set_clip_rect(frame.viewport);
                            let mut view = View {
                                editing: false,
                                tool: Default::default(),
                                frames: Default::default(),
                                images: &mut self.images,
                                assets: frame.assets,
                                selected: &mut self.selected,
                                click: None,
                                changes: Vec::new(),
                                moved: false,
                                changed: false,
                                bounds: Default::default(),
                                scale: 1.,
                            };
                            view.paint(ui, area, &mut canvas);
                            for (key, value) in view.changes {
                                commands.push(UiCommand::Widget(entity.id, key, value));
                            }
                            if let Some(key) = view.click {
                                commands.push(UiCommand::Click(entity.id, key));
                            }
                        });
                }
            }
            return;
        }
        if !self.active() {
            return;
        }
        let mut close = false;
        let rect = ctx.content_rect();
        egui::Area::new(egui::Id::unique("studio"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.min)
            .fade_in(false)
            .movable(false)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_min_size(rect.size());
                ui.set_max_size(rect.size());
                ui.painter().rect_filled(rect, 0., C::from_rgb(10, 26, 33));
                let area = rect.shrink(12.);
                let header = Rect::from_min_size(area.min, vec2(area.width(), 34.));
                if self.widths == [0.; 2] {
                    self.widths = [220., 302.];
                }
                let left_w = if self.image.is_some() {
                    210.
                } else {
                    self.widths[0].clamp(128., (area.width() * 0.32).max(128.))
                };
                let right_w = self.widths[1].clamp(210., (area.width() - left_w - 218.).max(210.));
                let mut left = Rect::from_min_max(
                    area.min + vec2(0., 44.),
                    pos2(area.left() + left_w, area.bottom()),
                );
                let mut work = Rect::from_min_max(left.right_top() + vec2(14., 0.), area.max);
                let mut inspector = Rect::NOTHING;
                if self.image.is_none() {
                    inspector =
                        Rect::from_min_max(pos2(area.right() - right_w, work.top()), area.max);
                    work.max.x = inspector.left() - 12.;
                    for (i, x) in [work.left() - 7., work.right() + 6.]
                        .into_iter()
                        .enumerate()
                    {
                        let bar = Rect::from_center_size(
                            pos2(x, work.center().y),
                            vec2(9., work.height()),
                        );
                        let grip = ui
                            .interact(bar, ui.scope_id().with(("studio-side", i)), Sense::drag())
                            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                        ui.painter().rect_filled(
                            Rect::from_center_size(bar.center(), vec2(3., 46.)),
                            2.,
                            if grip.hovered() {
                                TEAL
                            } else {
                                C::from_rgb(48, 84, 93)
                            },
                        );
                        if grip.dragged() {
                            self.widths[i] = if i == 0 {
                                left_w + grip.drag_delta().x
                            } else {
                                right_w - grip.drag_delta().x
                            };
                        }
                        if grip.double_clicked() {
                            self.widths = [220., 302.];
                        }
                    }
                }
                ui.scope_builder(egui::UiBuilder::new().max_rect(header), |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("studio-toolbar")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                close = ui.button("Back to scene").clicked();
                                if let Some(ed) = &mut self.image {
                                    if close && ed.graph != ed.saved {
                                        ed.confirm_close = true;
                                        close = false;
                                    }
                                    if ed.confirm_close {
                                        if ui.button("Discard changes").clicked() {
                                            close = true;
                                        }
                                        if ui.button("Keep editing").clicked() {
                                            ed.confirm_close = false;
                                        }
                                    }
                                    if ed.graph != ed.saved {
                                        ui.label(
                                            egui::RichText::new("  Unsaved changes  ")
                                                .strong()
                                                .color(C::BLACK)
                                                .background_color(GOLD),
                                        );
                                    } else {
                                        ui.colored_label(TEAL, "Node Image");
                                    }
                                    ui.add_enabled(
                                        ed.create,
                                        egui::TextEdit::singleline(&mut ed.name)
                                            .desired_width(170.),
                                    );
                                    ui.add(
                                        egui::DragValue::new(&mut ed.graph.size)
                                            .range(1..=2048)
                                            .suffix(" px"),
                                    );
                                    if ui.button("Save").clicked()
                                        || ui.input(|i| frame.prefs.pressed(i, "Ctrl+S"))
                                    {
                                        commands.push(UiCommand::SaveGraph(
                                            ed.name.clone(),
                                            ed.graph.clone(),
                                            ed.create,
                                        ));
                                    }
                                    ui.label(egui::RichText::new(frame.status).small());
                                } else {
                                    ui.toggle_value(&mut self.shelf, "Assets")
                                        .on_hover_text("Drag an image onto the artboard");
                                    if !ctx.egui_wants_keyboard_input()
                                        && ui.input(|i| frame.prefs.pressed(i, "Ctrl+4"))
                                    {
                                        self.timeline.open = !self.timeline.open;
                                    }
                                    ui.toggle_value(&mut self.timeline.open, "Motion")
                                        .on_hover_text(
                                            frame.prefs.hint("Animate the selected layer   Ctrl+4"),
                                        );
                                    let key = egui::Id::unique("canvas-preview");
                                    let (mut size, mut zoom) = ui
                                        .data_mut(|d| d.get_temp::<([u32; 2], f32)>(key))
                                        .unwrap_or(([0, 0], 1.));
                                    egui::ComboBox::from_id_salt(key)
                                        .selected_text(if size[0] == 0 {
                                            "Fit work area".into()
                                        } else {
                                            format!("{} × {}", size[0], size[1])
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut size, [0, 0], "Fit work area");
                                            for [w, h] in [
                                                [390, 844],
                                                [844, 390],
                                                [768, 1024],
                                                [1280, 720],
                                                [1920, 1080],
                                                [2560, 1440],
                                                [3440, 1440],
                                                [3840, 2160],
                                            ] {
                                                ui.selectable_value(
                                                    &mut size,
                                                    [w, h],
                                                    format!("{w} × {h}"),
                                                );
                                            }
                                        });
                                    if header.width() > 1010. {
                                        ui.add(
                                            egui::Slider::new(&mut zoom, 0.05..=10.)
                                                .logarithmic(true)
                                                .text("Zoom"),
                                        );
                                    } else {
                                        ui.add(
                                            egui::DragValue::new(&mut zoom)
                                                .range(0.05..=10.)
                                                .speed(0.01)
                                                .suffix("×"),
                                        );
                                    }
                                    ui.toggle_value(&mut self.layers.grid, "Grid")
                                        .on_hover_text("Show design grid");
                                    ui.add(
                                        egui::DragValue::new(&mut self.layers.step)
                                            .range(1.0..=512.)
                                            .suffix(" px"),
                                    )
                                    .on_hover_text("Grid step");
                                    ui.toggle_value(&mut self.layers.snap, "Snap")
                                        .on_hover_text("Snap to edges, centers, guides and grid");
                                    if ui
                                        .button("Fit")
                                        .on_hover_text("Center and fit the artboard")
                                        .clicked()
                                    {
                                        self.layers.pan = Vec2::ZERO;
                                        zoom = 1.;
                                    }
                                    if ui
                                        .button("Clear guides")
                                        .on_hover_text("Click a ruler to add a guide")
                                        .clicked()
                                    {
                                        self.layers.guides.clear();
                                    }
                                    if ui.input(|i| frame.prefs.pressed(i, "Ctrl+S")) {
                                        commands.push(UiCommand::Scene(
                                            crate::project::Operation::Save(
                                                frame.scene_name.into(),
                                            ),
                                        ));
                                    }
                                    if !ctx.egui_wants_keyboard_input() {
                                        ui.input(|i| {
                                            let key = |s| frame.prefs.pressed(i, s);
                                            if key("Ctrl+Z") {
                                                commands.push(UiCommand::Undo);
                                            }
                                            if key("Ctrl+Shift+Z") || key("Ctrl+Y") {
                                                commands.push(UiCommand::Redo);
                                            }
                                            if self.timeline.open {
                                                return;
                                            }
                                            if key("Home") || key("F") {
                                                zoom = 1.;
                                                self.layers.pan = Vec2::ZERO;
                                            }
                                            if key("Escape") {
                                                if self.layers.tool != canvas::vector::Tool::Move {
                                                    self.layers.tool = canvas::vector::Tool::Move;
                                                    self.layers.stroke.clear();
                                                } else {
                                                    self.selected.clear();
                                                    self.layers.multiple.clear();
                                                }
                                            }
                                        });
                                    }
                                    ui.data_mut(|d| d.insert_temp(key, (size, zoom)));
                                    if ui.button("Undo").clicked() {
                                        commands.push(UiCommand::Undo)
                                    }
                                    if ui.button("Redo").clicked() {
                                        commands.push(UiCommand::Redo)
                                    }
                                }
                            })
                        });
                });
                if let Some(ed) = &mut self.image {
                    ed.show(ui, left, work, frame, commands);
                } else if let Some(mut e) = frame
                    .entities
                    .iter()
                    .find(|e| Some(e.id) == self.canvas)
                    .cloned()
                    && let Some(canvas) = &mut e.components.canvas
                {
                    let mut changed = false;
                    if self.shelf {
                        let mut shelf = left;
                        shelf.min.y = left.bottom() - left.height() * 0.43;
                        let mut elems = left;
                        elems.max.y = shelf.top() - 10.;
                        ui.scope_builder(
                            egui::UiBuilder::new().max_rect(shelf).id_salt("images"),
                            |ui| {
                                ui.set_clip_rect(shelf);
                                ui.colored_label(TEAL, "Asset Manager  /  Images");
                                self.assets.panel(
                                    ui,
                                    &mut self.folder,
                                    frame.catalog,
                                    (Some(frame.assets), &Default::default()),
                                    frame.status,
                                    commands,
                                );
                            },
                        );
                        left = elems;
                    }
                    if self.timeline.open {
                        let timeline = self.timeline.split(ui, &mut work);
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(timeline)
                                .id_salt("timeline"),
                            |ui| {
                                ui.set_clip_rect(timeline);
                                ui.painter()
                                    .rect_filled(timeline, 10., C::from_rgb(14, 32, 39));
                                if let Some(el) = canvas.at(&self.selected) {
                                    let values = crate::motion::hud_values(el);
                                    changed |= self.timeline.draw(
                                        ui,
                                        format!("{}-{:?}-{}", e.id, self.selected, el.id),
                                        &mut el.animation,
                                        &crate::motion::HUD,
                                        values,
                                        (Some(frame.assets), frame.catalog, commands, frame.prefs),
                                    );
                                } else {
                                    ui.label("Select a layer to animate.");
                                }
                            },
                        );
                    }
                    self.layers.motion_open = self.timeline.open;
                    self.layers.preview =
                        (self.timeline.open && self.timeline.preview).then_some(self.timeline.time);
                    if edit_canvas(
                        ui,
                        (left, work, inspector),
                        &mut self.layers,
                        canvas,
                        &mut self.selected,
                        &mut self.images,
                        frame,
                    ) || changed
                    {
                        commands.push(UiCommand::UpdateEntity(e));
                    }
                } else {
                    close = true;
                }
            });
        if close {
            self.canvas = None;
            self.image = None;
        }
    }
}
pub struct Frame<'a> {
    pub prefs: &'a crate::preferences::Preferences,
    pub scene_name: &'a str,
    pub camera: crate::renderer::EngineCamera,
    pub mode: EngineMode,
    pub viewport: Rect,
    pub entities: &'a [SceneEntity],
    pub assets: &'a AssetManager,
    pub catalog: &'a Catalog,
    pub status: &'a str,
}
fn number(ui: &mut Ui, label: &str, v: &mut f32, min: f32) -> bool {
    ui.add(
        egui::DragValue::new(v)
            .prefix(format!("{label}  "))
            .speed(0.5)
            .range(min..=16384.),
    )
    .changed()
}
fn edit_canvas(
    ui: &mut Ui,
    areas: (Rect, Rect, Rect),
    layers: &mut layers::Layers,
    canvas: &mut Canvas,
    selected: &mut Vec<usize>,
    images: &mut Images,
    frame: &Frame<'_>,
) -> bool {
    let (left, mut work, inspector) = areas;
    use canvas::vector::Tool;
    if !layers.motion_open {
        let bar = work.with_max_y(work.top() + 34.);
        work.min.y += 36.;
        ui.painter().rect_filled(bar, 5., INK);
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar.shrink(3.)), |ui| {
            ui.set_clip_rect(bar);
            egui::ScrollArea::horizontal()
                .id_salt("drawing-tools")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.;
                        for (tool, name, key, hint) in [
                            (Tool::Move, "Move", egui::Key::V, "Move or resize · V"),
                            (
                                Tool::Points,
                                "Points",
                                egui::Key::P,
                                "Click edge to insert, drag points · P",
                            ),
                            (
                                Tool::Bend,
                                "Bend",
                                egui::Key::B,
                                "Drag an anchor to bend · B",
                            ),
                            (
                                Tool::Pencil,
                                "Pencil",
                                egui::Key::D,
                                "Free draw a closed vector · D",
                            ),
                            (Tool::Rectangle, "Rect", egui::Key::R, "Draw rectangle · R"),
                            (Tool::Oval, "Oval", egui::Key::O, "Draw ellipse · O"),
                            (Tool::Text, "Text", egui::Key::T, "Place text · T"),
                        ] {
                            if ui
                                .selectable_label(
                                    layers.tool == tool,
                                    if bar.width() < 530. { key.name() } else { name },
                                )
                                .on_hover_text(hint)
                                .clicked()
                                || (!ui.ctx().egui_wants_keyboard_input()
                                    && ui.input(|i| i.modifiers.is_none() && i.key_pressed(key)))
                            {
                                layers.tool = tool;
                                layers.stroke.clear();
                            }
                        }
                        ui.separator();
                        use crate::icons::Icon;
                        for ((_, name, binding), icon) in crate::csg::TOOLS.into_iter().zip([
                            Icon::Union,
                            Icon::Subtract,
                            Icon::Intersect,
                            Icon::Separate,
                        ]) {
                            if crate::icons::button(
                                ui,
                                icon,
                                &format!("{name}   {binding}"),
                                false,
                                PINK,
                            ) {
                                layers.boolean_action = Some(name);
                            }
                        }
                    })
                });
        });
    }
    let motion = layers.motion_open;
    let mut add = None;
    let mut changed = false;
    let mut remove = false;
    if canvas.at(selected).is_none() {
        selected.clear();
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
        ui.set_clip_rect(left);
        egui::containers::menu::MenuButton::new("+  Element library")
            .config(
                egui::containers::menu::MenuConfig::default()
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
            )
            .ui(ui, |ui| {
                ui.set_width(310.);
                let id = ui.scope_id().with("element-filter");
                let mut search = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
                ui.add(
                    egui::TextEdit::singleline(&mut search)
                        .hint_text("Search elements")
                        .desired_width(295.),
                );
                ui.data_mut(|d| d.insert_temp(id, search.clone()));
                egui::ScrollArea::vertical()
                    .max_height(380.)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for kind in canvas::KINDS {
                                if matches!(kind, "Divider" | "BooleanGroup")
                                    || !kind.to_lowercase().contains(&search.to_lowercase())
                                {
                                    continue;
                                }
                                let response = tile(
                                    ui,
                                    kind,
                                    match kind {
                                        "Button" | "Progress" => TEAL,
                                        "UILayout" | "ScrollableShape" => GOLD,
                                        "ImageMask" | "EllipseMask" | "VectorMask"
                                        | "TextSpace" => PINK,
                                        "SizeConstraint" | "AspectConstraint" => GOLD,
                                        _ => BLUE,
                                    },
                                );
                                response.dnd_set_drag_payload(kind.to_string());
                                if response.clicked() {
                                    add = Some((kind.to_string(), None));
                                    ui.close();
                                }
                            }
                        });
                    });
            });
        ui.separator();
        ui.colored_label(GOLD, "Layers");
        layers.root_drop(ui, selected);
        ui.add(
            egui::TextEdit::singleline(&mut layers.filter)
                .hint_text("Search layers")
                .desired_width(188.),
        );
        egui::ScrollArea::vertical()
            .id_salt("layers")
            .show(ui, |ui| {
                changed |= layers.tree(ui, &mut canvas.children, &[], selected);
            });
    });
    changed |= layers.reorder(canvas, selected);
    if !layers.multiple.contains(selected) {
        layers.multiple.clear();
    }
    layers.multiple.retain(|p| canvas.at(p).is_some());
    let mut op = layers.boolean_action.take();
    if !motion && !ui.ctx().egui_wants_keyboard_input() {
        for (_, label, shortcut) in crate::csg::TOOLS {
            if ui.input(|i| frame.prefs.pressed(i, shortcut)) {
                op = Some(label);
            }
        }
        if ui.input(|i| frame.prefs.pressed(i, "Ctrl+Alt+F")) {
            op = Some("Flatten");
        }
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(inspector), |ui| {
        ui.set_clip_rect(inspector);
        ui.spacing_mut().text_edit_width = (inspector.width() - 20.).max(90.);
        ui.spacing_mut().slider_width = 95.;
        egui::ScrollArea::vertical()
            .id_salt("canvas-inspector")
            .show(ui, |ui| {
                if layers.multiple.len() > 1 {
                    ui.colored_label(TEAL, format!("{} layers", layers.multiple.len()));
                    ui.horizontal_wrapped(|ui| {
                        for (_, label, shortcut) in &crate::csg::TOOLS[..3] {
                            if ui
                                .button(*label)
                                .on_hover_text(frame.prefs.binding(shortcut))
                                .clicked()
                            {
                                op = Some(*label);
                            }
                        }
                    });
                    let mut values = layers
                        .multiple
                        .iter()
                        .filter_map(|path| canvas.at(path).map(|e| e.opacity))
                        .collect::<Vec<_>>();
                    let mut opacity = values.pop().unwrap_or_default();
                    if values.iter().any(|&v| v != opacity) {
                        ui.weak("Mixed opacity");
                    }
                    if ui
                        .add(egui::Slider::new(&mut opacity, 0.0..=1.).text("Opacity"))
                        .changed()
                    {
                        for p in &layers.multiple {
                            if let Some(e) = canvas.at(p) {
                                e.opacity = opacity;
                            }
                        }
                        changed = true;
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (label, a) in [
                            ("Left", tools::Action::AlignX),
                            ("Top", tools::Action::AlignY),
                            ("Distribute", tools::Action::Distribute),
                            ("Group", tools::Action::Group),
                        ] {
                            if ui
                                .button(label)
                                .on_hover_text("Apply to selected siblings")
                                .clicked()
                            {
                                changed |= layers.execute(canvas, selected, a);
                            }
                        }
                    });
                    ui.separator();
                }
                if !layers.issue.is_empty() {
                    ui.colored_label(C::LIGHT_RED, &layers.issue);
                    if ui.small_button("Dismiss").clicked() {
                        layers.issue.clear();
                    }
                }
                let mask_fill = selected.split_last().is_some_and(|(_, parent)| {
                    canvas.at(parent).is_some_and(|e| {
                        !matches!(
                            e.kind.as_str(),
                            "UILayout" | "HorizontalScroll" | "ScrollableShape"
                        )
                    })
                });
                if let Some(e) = canvas.at(selected) {
                    ui.horizontal(|ui| {
                        ui.colored_label(TEAL, egui::RichText::new(&e.kind).strong());
                        remove = crate::icons::button(
                            ui,
                            crate::icons::Icon::Trash,
                            "Delete layer",
                            false,
                            crate::icons::RED,
                        );
                    });
                    let old = e.clone();

                    let rename = ui.text_edit_singleline(&mut e.id);
                    if !ui.ctx().egui_wants_keyboard_input()
                        && ui.input(|i| frame.prefs.pressed(i, "F2"))
                    {
                        rename.request_focus();
                    }
                    changed |= rename.changed();
                    if !(matches!(e.kind.as_str(), "SizeConstraint" | "AspectConstraint")
                        || (mask_fill && e.kind == "ImageMask"))
                    {
                        ui.horizontal(|ui| {
                            changed |= number(ui, "X", &mut e.x, -16384.);
                            changed |= number(ui, "Y", &mut e.y, -16384.);
                        });
                        ui.horizontal(|ui| {
                            changed |= number(ui, "W", &mut e.width, 1.);
                            changed |= number(ui, "H", &mut e.height, 1.);
                        });
                        ui.horizontal(|ui| {
                            ui.colored_label(GOLD, "Color");
                            changed |= ui
                                .color_edit_button_srgba_unmultiplied(&mut e.color)
                                .changed();
                        });
                    }
                    if e.kind != "ImageMask" {
                        ui.separator();
                    }
                    match e.kind.as_str() {
                        "BooleanGroup" => {
                            ui.horizontal_wrapped(|ui| {
                                for mode in ["Union", "Subtract", "Intersect"] {
                                    changed |= ui
                                        .selectable_value(&mut e.operation, mode.into(), mode)
                                        .changed();
                                }
                            });
                            ui.horizontal(|ui| {
                                if ui.button("Separate").on_hover_text("Ctrl+Alt+P").clicked() {
                                    op = Some("Separate");
                                }
                                if ui
                                    .button("Flatten")
                                    .on_hover_text("Ctrl+Alt+F · Replace sources with paths")
                                    .clicked()
                                {
                                    op = Some("Flatten");
                                }
                            });
                        }
                        "SizeConstraint" => {
                            for (label, pair) in
                                [("Minimum", &mut e.min_size), ("Maximum", &mut e.max_size)]
                            {
                                ui.horizontal(|ui| {
                                    ui.label(label);
                                    for v in pair {
                                        changed |= ui
                                            .add(egui::DragValue::new(v).range(0.0..=32768.))
                                            .changed();
                                    }
                                });
                            }
                        }
                        "AspectConstraint" => {
                            ui.horizontal(|ui| {
                                changed |= number(ui, "W", &mut e.width, 0.01);
                                changed |= number(ui, "H", &mut e.height, 0.01);
                            });
                        }
                        "TextSpace" | "Button" | "TextInput" => {
                            changed |= ui.text_edit_multiline(&mut e.text).changed();
                            crate::palette::menu(ui, e.font.clone(), |ui| {
                                if let Some(font) = crate::palette::show(
                                    ui,
                                    "Font",
                                    canvas::FONTS
                                        .into_iter()
                                        .chain(frame.catalog.fonts.iter().map(String::as_str)),
                                ) {
                                    changed |= e.font != font;
                                    e.font = font.into();
                                }
                            });
                            changed |= number(ui, "Size", &mut e.size, 1.);
                        }
                        "Progress" | "Ring" | "Slider" | "Toggle" | "Checkbox" => {
                            changed |= ui.add(egui::Slider::new(&mut e.value, 0.0..=1.)).changed()
                        }
                        "Dropdown" => {
                            let mut items = e.options.join("\n");
                            ui.label("One option per line");
                            if ui.text_edit_multiline(&mut items).changed() {
                                e.options = items.split('\n').map(str::to_owned).collect();
                                changed = true;
                            }
                        }
                        "UILayout" => {
                            changed |= ui.checkbox(&mut e.horizontal, "Horizontal").changed();
                            changed |= number(ui, "Gap", &mut e.gap, 0.);
                        }
                        "ImageMask" | "Image" => {
                            crate::palette::menu(
                                ui,
                                if e.image.is_empty() {
                                    "Choose image".to_owned()
                                } else {
                                    e.image.clone()
                                },
                                |ui| {
                                    if let Some(name) = crate::palette::show(
                                        ui,
                                        "Images",
                                        frame.catalog.images.iter().map(String::as_str),
                                    ) {
                                        e.image = name.into();
                                        changed = true;
                                    }
                                },
                            );
                        }
                        "VectorShape" | "VectorMask" => {
                            ui.horizontal_wrapped(|ui| {
                                for preset in ["Rectangle", "Oval", "Star", "Ring"] {
                                    if ui
                                        .button(preset)
                                        .on_hover_text("Replace path with editable preset")
                                        .clicked()
                                    {
                                        canvas::vector::preset(e, preset);
                                        changed = true;
                                    }
                                }
                            });
                            ui.small("P · Click edge to add   B · Drag anchor to bend");
                            ui.add(
                                egui::Slider::new(&mut layers.simplify, 0.0..=24.)
                                    .text("Simplify")
                                    .suffix(" px"),
                            );
                            let size = vec2(e.width, e.height);
                            if layers.simplify > 0. {
                                let path =
                                    canvas::vector::path(e, Rect::from_min_size(Pos2::ZERO, size));
                                let result = canvas::vector::simplify(&path, layers.simplify);
                                if ui
                                    .add_enabled(
                                        result.len() < e.points.len()
                                            || (!e.handles.is_empty()
                                                && result.len()
                                                    + e.contours
                                                        .iter()
                                                        .map(Vec::len)
                                                        .sum::<usize>()
                                                    <= 4096),
                                        egui::Button::new(format!(
                                            "Apply · {} points",
                                            result.len()
                                        )),
                                    )
                                    .on_hover_text("Approximate curves with straight segments")
                                    .clicked()
                                {
                                    e.points = result
                                        .into_iter()
                                        .map(|p| (p.to_vec2() / size).into())
                                        .collect();
                                    e.handles.clear();
                                    changed = true;
                                }
                            }
                            if ui.button("Add point").clicked()
                                && e.points.len() + e.contours.iter().map(Vec::len).sum::<usize>()
                                    < 4096
                            {
                                canvas::vector::split(e, e.points.len() - 1, 0.5);
                                changed = true;
                            }
                            if ui.button("Remove last point").clicked() && e.points.len() > 3 {
                                e.points.pop();
                                e.handles.pop();
                                changed = true;
                            }
                        }
                        _ => {}
                    }
                    if matches!(e.kind.as_str(), "EllipseMask" | "VectorMask") {
                        changed |= ui.checkbox(&mut e.inverse, "Invert mask").changed();
                    }
                    if !(matches!(e.kind.as_str(), "SizeConstraint" | "AspectConstraint")
                        || (mask_fill && e.kind == "ImageMask"))
                    {
                        ui.separator();
                        changed |= layers::properties(ui, e);
                    }
                    if let Err(err) = canvas.validate() {
                        *canvas.at(selected).unwrap() = old;
                        ui.colored_label(C::LIGHT_RED, err.to_string());
                    }
                } else {
                    changed |= number(ui, "Width", &mut canvas.width, 1.);
                    changed |= number(ui, "Height", &mut canvas.height, 1.);
                }
            });
    });
    if let Some(action) = op {
        changed |= layers.boolean(canvas, selected, action);
    }
    if !motion
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| frame.prefs.pressed(i, "Ctrl+A"))
    {
        let mut parent = selected.clone();
        parent.pop();
        if let Some(list) = canvas.list(&parent) {
            layers.multiple = (0..list.len())
                .map(|i| {
                    let mut p = parent.clone();
                    p.push(i);
                    p
                })
                .collect();
            if let Some(last) = layers.multiple.last() {
                *selected = last.clone();
            }
        }
    }
    if remove && let Some(index) = selected.pop() {
        canvas.list(selected).unwrap().remove(index);
        return true;
    }
    if !motion
        && let Some(action) = tools::menu(
            ui,
            work.union(left),
            false,
            !selected.is_empty(),
            frame.prefs,
        )
    {
        changed |= layers.execute(canvas, selected, action);
    }
    let pointer = ui.ctx().pointer_hover_pos().filter(|p| work.contains(*p));
    if pointer.is_some() && ui.input(|i| i.pointer.middle_down()) {
        layers.pan += ui.input(|i| i.pointer.delta());
    }
    grid(ui, work, layers.pan);
    let target = ui.interact(work, ui.scope_id().with("drop"), Sense::click_and_drag());
    let drawing = !motion
        && layers.preview.is_none()
        && matches!(
            layers.tool,
            Tool::Pencil | Tool::Rectangle | Tool::Oval | Tool::Text
        );
    let previous = selected.clone();
    let mut view = View {
        editing: true,
        tool: layers.tool,
        frames: Default::default(),
        images,
        assets: frame.assets,
        selected,
        click: None,
        changes: Vec::new(),
        moved: false,
        changed: false,
        bounds: HashMap::new(),
        scale: 1.,
    };
    let (size, mut zoom) = ui
        .data_mut(|d| d.get_temp::<([u32; 2], f32)>(egui::Id::unique("canvas-preview")))
        .unwrap_or(([0, 0], 1.));
    if let Some(cursor) = pointer {
        let next = (zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.004).exp()).clamp(0.05, 10.);
        let at = cursor - work.center();
        layers.pan = at - (at - layers.pan) * next / zoom;
        zoom = next;
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("canvas-preview"), (size, zoom)));
    }
    let available = work.shrink(18.).size().max(Vec2::splat(1.));
    let screen = if size[0] == 0 {
        vec2(canvas.width, canvas.height)
    } else {
        vec2(size[0] as f32, size[1] as f32)
    };
    let preview = Rect::from_center_size(
        work.center() + layers.pan,
        screen * (available.x / screen.x).min(available.y / screen.y) * zoom,
    );
    ui.painter_at(work)
        .rect_filled(preview, 6., C::from_rgb(19, 43, 50));
    let rect = ui
        .scope_builder(egui::UiBuilder::new().max_rect(work), |ui| {
            ui.set_clip_rect(work);
            if drawing {
                ui.disable();
                ui.set_opacity(1.);
            }
            if let Some(t) = layers.preview {
                let mut copy = canvas.clone();
                fn pose(list: &mut [Element], time: f32) {
                    for el in list {
                        let local = el.animation.as_ref().map_or(time, |c| {
                            if c.looping && time > c.duration {
                                time % c.duration
                            } else {
                                time
                            }
                        });
                        crate::motion::pose_hud(el, local);
                        pose(&mut el.children, time);
                    }
                }
                pose(&mut copy.children, t);
                ui.disable();
                ui.set_opacity(1.);
                view.paint(ui, preview, &mut copy)
            } else {
                view.paint(ui, preview, canvas)
            }
        })
        .inner;
    ui.painter_at(work).rect_stroke(
        preview,
        6.,
        (1., TEAL.gamma_multiply(0.65)),
        egui::StrokeKind::Outside,
    );
    layers.tool = view.tool;
    if drawing {
        if pointer.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let (pressed, released, down, p) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.primary_down(),
                i.pointer.interact_pos(),
            )
        });
        if pressed {
            layers.stroke.clear();
            if let Some(p) = pointer.filter(|&p| rect.contains(p)) {
                layers.stroke.push(p);
            }
        }
        if let Some(&start) = layers.stroke.first()
            && let Some(p) = p
        {
            let p = rect.clamp(p);
            let bounds = Rect::from_two_pos(start, p);
            let painter = ui.painter_at(work);
            let line = (1.8, TEAL);
            match layers.tool {
                Tool::Pencil => {
                    if layers.stroke.len() < 4096 && layers.stroke.last().unwrap().distance(p) > 2.
                    {
                        layers.stroke.push(p);
                    }
                    painter.add(egui::Shape::line(layers.stroke.clone(), line));
                }
                Tool::Oval => {
                    painter.add(egui::epaint::EllipseShape::stroke(
                        bounds.center(),
                        bounds.size() * 0.5,
                        line,
                    ));
                }
                _ => {
                    painter.rect_stroke(bounds, 0., line, egui::StrokeKind::Inside);
                }
            }
            if released {
                let mut item = Element::default();
                let mut bounds = bounds;
                if layers.tool == Tool::Pencil {
                    let pts = canvas::vector::simplify(&layers.stroke, 1.5);
                    layers.stroke.clear();
                    if pts.len() < 3 {
                        return changed;
                    }
                    bounds = Rect::from_points(&pts);
                    item.points = pts
                        .into_iter()
                        .map(|p| ((p - bounds.min) / bounds.size().max(Vec2::splat(0.001))).into())
                        .collect();
                } else if layers.tool == Tool::Oval {
                    canvas::vector::preset(&mut item, "Oval");
                } else if layers.tool == Tool::Text {
                    item.kind = "TextSpace".into();
                    item.text = "Text".into();
                    item.color = [255; 4];
                }
                let at = (bounds.min - rect.min) / view.scale;
                item.x = at.x;
                item.y = at.y;
                if bounds.width() > 2. && bounds.height() > 2. {
                    item.width = (bounds.width() / view.scale).min(32768.);
                    item.height = (bounds.height() / view.scale).min(32768.);
                }
                let mut used = std::collections::BTreeSet::new();
                layers::names(&canvas.children, &mut used);
                item.id = (1..)
                    .map(|i| format!("{}{i}", item.kind))
                    .find(|id| !used.contains(id))
                    .unwrap();
                *view.selected = vec![canvas.children.len()];
                canvas.children.push(item);
                layers.multiple.clear();
                layers.stroke.clear();
                layers.tool = Tool::Move;
                return true;
            }
        }
        if !down {
            layers.stroke.clear();
        }
        return changed;
    }
    let grip = Rect::from_center_size(rect.center_bottom() + vec2(0., 6.), vec2(68., 8.));
    if work.contains(grip.center()) {
        let drag = ui
            .interact(grip, ui.scope_id().with("artboard-height"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text("Drag to resize canvas height");
        ui.painter_at(work).rect_filled(grip.shrink(2.), 3., TEAL);
        if drag.dragged() {
            canvas.height = (canvas.height + drag.drag_delta().y / view.scale).clamp(1., 32768.);
            changed = true;
        }
    }
    if layers.preview.is_none() {
        let extend = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if target.clicked() && layers.tool == Tool::Move && !view.changed {
            view.selected.clear();
            layers.multiple.clear();
        }
        if *view.selected != previous {
            if extend
                && !previous.is_empty()
                && previous.len() == view.selected.len()
                && previous[..previous.len() - 1] == view.selected[..previous.len() - 1]
            {
                if !layers.multiple.contains(&previous) {
                    layers.multiple.push(previous);
                }
                if !layers.multiple.contains(view.selected) {
                    layers.multiple.push(view.selected.clone());
                }
            } else if !layers.multiple.contains(view.selected) {
                layers.multiple.clear();
            }
        }
        // egui drops press_origin on release. Keep it through the commit frame.
        if layers.tool == Tool::Move && target.dragged_by(egui::PointerButton::Primary) {
            layers.marquee_start = ui.input(|i| i.pointer.press_origin());
        }
        let release = target.drag_stopped_by(egui::PointerButton::Primary);
        if (target.dragged_by(egui::PointerButton::Primary) || release)
            && let Some((a, b)) = layers
                .marquee_start
                .zip(ui.input(|i| i.pointer.interact_pos()))
        {
            let marquee = Rect::from_two_pos(a, b).intersect(work);
            let p = ui.painter_at(work);
            p.rect_filled(marquee, 0., BLUE.gamma_multiply(0.16));
            p.rect_stroke(marquee, 0., (1., BLUE), egui::StrokeKind::Inside);
            if release {
                let mut parent = view.selected.clone();
                parent.pop();
                if !extend {
                    layers.multiple.clear();
                    view.selected.clear();
                    parent.clear();
                }
                for (path, bound) in &view.bounds {
                    if path.len() == parent.len() + 1
                        && path.starts_with(&parent)
                        && marquee.intersects(*bound)
                        && !layers.multiple.contains(path)
                        && canvas.at(path).is_some_and(|e| {
                            !e.locked
                                && !matches!(e.kind.as_str(), "AspectConstraint" | "SizeConstraint")
                        })
                    {
                        layers.multiple.push(path.clone());
                    }
                }
                layers.multiple.sort();
                if let Some(last) = layers.multiple.last() {
                    view.selected.clone_from(last);
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            layers.marquee_start = None;
        }
        for path in &layers.multiple {
            if path != view.selected
                && let Some(&b) = view.bounds.get(path)
            {
                ui.painter_at(work)
                    .rect_stroke(b, 0., (1.5, BLUE), egui::StrokeKind::Outside);
                if view.moved
                    && let Some(e) = canvas.at(path)
                    && !e.locked
                {
                    let d = ui.input(|i| i.pointer.delta()) / view.scale;
                    e.x += d.x;
                    e.y += d.y;
                }
            }
        }
    }
    layers.guidance(ui, work, rect, &view, canvas);
    changed |= view.changed;
    if egui::DragAndDrop::has_payload_of_type::<String>(ui.ctx())
        && let Some(k) = target.dnd_release_payload::<String>()
    {
        add = Some(((*k).clone(), ui.ctx().pointer_interact_pos()));
    }
    let mut image = None;
    if let Some(pos) = pointer
        && ui.input(|i| i.pointer.primary_released())
        && let Some(payload) =
            egui::DragAndDrop::take_payload::<crate::ui_assets::AssetDrop>(ui.ctx())
        && payload.0 == crate::ui_assets::Kind::Image
    {
        if let Some((path, _)) = view
            .bounds
            .iter()
            .filter(|(_, r)| r.contains(pos))
            .max_by_key(|(k, _)| k.len())
            && let Some(el) = canvas.at(path)
            && matches!(el.kind.as_str(), "Image" | "ImageMask")
            && !el.locked
        {
            el.image = payload.1.clone();
            *view.selected = path.clone();
            return true;
        }
        image = Some(payload.1.clone());
        add = Some(("ImageMask".into(), Some(pos)));
    }
    if let Some((kind, drop)) = add {
        let mut parent = if let Some(p) = drop {
            view.bounds
                .iter()
                .filter(|(_, r)| r.contains(p))
                .max_by_key(|(k, _)| k.len())
                .map(|(k, _)| k.clone())
                .unwrap_or_default()
        } else {
            view.selected.clone()
        };
        layers.issue.clear();
        let modifier = |k: &str| {
            matches!(
                k,
                "ImageMask" | "EllipseMask" | "VectorMask" | "AspectConstraint" | "SizeConstraint"
            )
        };
        while canvas.at(&parent).is_some_and(|e| modifier(&e.kind)) {
            parent.pop();
        }
        if drop.is_none()
            && !modifier(&kind)
            && canvas
                .at(&parent)
                .is_some_and(|p| !matches!(p.kind.as_str(), "UILayout" | "ScrollableShape"))
        {
            parent.pop();
        }
        if modifier(&kind) && kind != "ImageMask" && parent.is_empty() {
            layers.issue = format!("Select a layer or drop {kind} onto a shape.");
            return changed;
        }
        if kind == "ImageMask"
            && let Some(parent_element) = canvas.at(&parent)
            && !matches!(
                parent_element.kind.as_str(),
                "UILayout" | "ScrollableShape" | "HorizontalScroll"
            )
            && let Some((index, c)) = parent_element
                .children
                .iter_mut()
                .enumerate()
                .find(|(_, c)| c.kind == "ImageMask")
        {
            if let Some(key) = image {
                c.image = key;
                changed = true;
            }
            parent.push(index);
            *view.selected = parent;
            return changed;
        }
        let base = view.frames.get(&parent).copied().unwrap_or(rect);
        let p = drop.map_or(vec2(12., 12.), |p| (p - base.min) / view.scale);
        let mut e = Element {
            image: image.unwrap_or_default(),
            kind: kind.clone(),
            x: p.x,
            y: p.y,
            ..Default::default()
        };
        if matches!(kind.as_str(), "TextSpace" | "Button") {
            e.text = kind.clone();
        }
        if matches!(
            kind.as_str(),
            "EllipseMask" | "VectorMask" | "AspectConstraint"
        ) && let Some(p) = canvas.at(&parent)
        {
            e.x = 0.;
            e.y = 0.;
            e.width = p.width;
            e.height = p.height;
        }
        if kind == "SizeConstraint"
            && let Some(p) = canvas.at(&parent)
        {
            e.max_size = [p.width, p.height];
        }
        if matches!(kind.as_str(), "Star" | "Ring") {
            e.width = 96.;
            e.height = 96.;
        }
        if kind == "TextSpace" {
            e.color = [255; 4];
        }
        if matches!(kind.as_str(), "UILayout" | "ScrollableShape") {
            e.width = 320.;
            e.height = 240.;
        }
        if kind == "ImageMask" && e.image.is_empty() {
            e.image = frame.catalog.images.first().cloned().unwrap_or_default();
        }
        let mut used = std::collections::BTreeSet::new();
        layers::names(&canvas.children, &mut used);
        let mut n = 1;
        while used.contains(&format!("{kind}{n}")) {
            n += 1;
        }
        e.id = format!("{kind}{n}");
        let list = canvas.list(&parent).unwrap();
        let index = list.len();
        list.push(e);
        if let Err(err) = canvas.validate() {
            canvas.list(&parent).unwrap().remove(index);
            layers.issue = err.to_string();
            return changed;
        }
        parent.push(index);
        *view.selected = parent;
        changed = true;
    }
    changed
}

fn library(ui: &mut Ui, height: f32) -> Option<Kind> {
    let mut add = None;
    ui.set_min_width(306.);
    let key = ui.scope_id().with("node-filter");
    let mut query = ui
        .data_mut(|d| d.get_temp::<String>(key))
        .unwrap_or_default();
    ui.add(
        egui::TextEdit::singleline(&mut query)
            .hint_text("Search nodes")
            .desired_width(295.),
    );
    ui.data_mut(|d| d.insert_temp(key, query.clone()));
    let filter = query.to_lowercase().replace(' ', "");
    egui::ScrollArea::vertical()
        .max_height(height)
        .show(ui, |ui| {
            for (group, color) in [
                ("Inputs", GOLD),
                ("Generators", TEAL),
                ("Compositing and filters", PINK),
                ("Math and channels", BLUE),
            ] {
                let mut nodes = node_image::KINDS
                    .iter()
                    .copied()
                    .filter(|k| {
                        accent(*k) == color && format!("{k:?}").to_lowercase().contains(&filter)
                    })
                    .peekable();
                if nodes.peek().is_none() {
                    continue;
                }
                ui.colored_label(color, group);
                ui.horizontal_wrapped(|ui| {
                    for kind in nodes {
                        if tile(ui, &format!("{kind:?}"), color).clicked() {
                            add = Some(kind);
                            ui.close();
                        }
                    }
                });
            }
        });
    add
}
fn accent(k: Kind) -> C {
    use Kind::*;
    match k {
        Image | UV | Color | Value | Time => GOLD,
        Simplex | Perlin | Voronoi | Fbm | Turbulence | RidgedNoise | CurlNoise | Polar | Twirl
        | Mirror | Repeat | Kaleidoscope | Bricks | Hexagon | Tiles | Stripes | Weave | Noise
        | TileNoise | Cells | Wave | Rings | Checker | Circle | Square | Gradient => TEAL,
        Sample | Flow | Distort | Blur | GaussianBlur | Sharpen | EdgeDetect | Dilate | Erode
        | ErodeAlpha | DilateAlpha | HeightNormal | Over | Screen | Overlay | Remap | Switch
        | Ramp | Mix | Combine | Opacity | Transform => PINK,
        _ => BLUE,
    }
}
impl ImageEditor {
    fn show(
        &mut self,
        ui: &mut Ui,
        left: Rect,
        work: Rect,
        frame: &Frame<'_>,
        _commands: &mut Vec<UiCommand>,
    ) {
        let time = ui.input(|i| i.time);
        let old = self.graph.clone();
        if !ui.input(|i| i.pointer.primary_down()) {
            self.dragging = false;
        }
        if !ui.ctx().egui_wants_keyboard_input() {
            ui.input(|i| {
                let key = |s| frame.prefs.pressed(i, s);
                if key("Space") {
                    self.paused = !self.paused;
                }
                if key("Home") {
                    self.pan = Vec2::ZERO;
                    self.zoom = 1.;
                }
                if key("F")
                    && let Some(n) = self.graph.nodes.iter().find(|n| n.id == self.selected)
                {
                    self.pan =
                        work.size() * 0.5 - (Vec2::from(n.position) + vec2(86., 40.)) * self.zoom;
                }
                if key("Ctrl+A") {
                    self.selection.multiple = self.graph.nodes.iter().map(|n| n.id).collect();
                }
                if key("Escape") {
                    self.wire = None;
                    self.selection.multiple.clear();
                }
            });
        }
        let mut remove = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.strong("Preview");
                if let Some(texture) = &self.preview {
                    ui.image((texture.id(), vec2(188., 188.)));
                } else {
                    ui.allocate_space(vec2(188., 188.));
                }
                ui.horizontal(|ui| {
                    ui.toggle_value(&mut self.paused, "Pause");
                    ui.label(format!("Output  #{}", self.graph.output));
                });
                if !self.error.is_empty() {
                    ui.colored_label(C::LIGHT_RED, &self.error);
                }
                ui.horizontal(|ui| {
                    let undo = ui
                        .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                        .clicked();
                    let redo = ui
                        .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                        .clicked();
                    let (back, forward) = if ui.ctx().egui_wants_keyboard_input() {
                        (false, false)
                    } else {
                        ui.input(|i| {
                            (
                                frame.prefs.pressed(i, "Ctrl+Z"),
                                frame.prefs.pressed(i, "Ctrl+Y")
                                    || frame.prefs.pressed(i, "Ctrl+Shift+Z"),
                            )
                        })
                    };
                    let restore = if undo || back {
                        self.undo.pop().inspect(|_| {
                            self.redo.push(old.clone());
                        })
                    } else if redo || forward {
                        self.redo.pop().inspect(|_| {
                            self.undo.push(old.clone());
                        })
                    } else {
                        None
                    };
                    if let Some(graph) = restore {
                        self.selected = graph.output;
                        self.graph = graph;
                        self.wire = None;
                        self.last = -1.;
                    }
                });
                egui::containers::menu::MenuButton::new("Node library")
                    .config(
                        egui::containers::menu::MenuConfig::default()
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                    )
                    .ui(ui, |ui| {
                        if let Some(kind) = library(ui, 380.) {
                            let at = (work.size() * 0.5 - self.pan) / self.zoom - vec2(80., 38.)
                                + Vec2::splat(12. * (self.graph.nodes.len() % 5) as f32);
                            self.selection.execute(
                                &mut self.graph,
                                &mut self.selected,
                                tools::Action::Insert(kind, work.center()),
                                at,
                            );
                        }
                    });
                ui.separator();
                if let Some(n) = self.graph.nodes.iter_mut().find(|n| n.id == self.selected) {
                    ui.colored_label(accent(n.kind), format!("{:?}   #{}", n.kind, n.id));
                    ui.horizontal(|ui| {
                        if ui.button("Set output").clicked() {
                            self.graph.output = n.id;
                        }
                        remove = ui.button("Delete").clicked();
                    });
                    use Kind::*;
                    if matches!(n.kind, Color | Ramp) {
                        ui.horizontal(|ui| {
                            // Round-tripping through the picker can change floats even when idle.
                            let mut rgba = n.color;
                            if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
                                n.color = rgba;
                            }
                            ui.label(if n.kind == Ramp { "Start" } else { "Color" });
                        });
                    }
                    if n.kind == Ramp {
                        ui.horizontal(|ui| {
                            // Round-tripping through the picker can change floats even when idle.
                            let mut rgba = n.end;
                            if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
                                n.end = rgba;
                            }
                            ui.label("End");
                        });
                    }
                    if n.kind == Image {
                        egui::ComboBox::from_id_salt("source")
                            .selected_text(if n.image.is_empty() {
                                "Choose image"
                            } else {
                                &n.image
                            })
                            .show_ui(ui, |ui| {
                                for key in frame
                                    .catalog
                                    .images
                                    .iter()
                                    .filter(|k| !k.ends_with(".ahimage"))
                                {
                                    ui.selectable_value(&mut n.image, key.clone(), key);
                                }
                            });
                    }
                    let field = |ui: &mut Ui, name: &str, v: &mut f32| {
                        ui.add(
                            egui::DragValue::new(v)
                                .speed(0.02)
                                .prefix(format!("{name}  ")),
                        );
                    };
                    if n.kind == Transform {
                        let mut degrees = n.value.to_degrees();
                        if ui
                            .add(
                                egui::DragValue::new(&mut degrees)
                                    .speed(0.5)
                                    .prefix("Rotation ")
                                    .suffix("°"),
                            )
                            .changed()
                        {
                            n.value = degrees.to_radians();
                        }
                    } else if matches!(
                        n.kind,
                        Wave | Circle
                            | Square
                            | Mix
                            | Value
                            | Contrast
                            | Threshold
                            | Brightness
                            | Combine
                            | Add
                            | Multiply
                            | Subtract
                            | Divide
                            | Power
                            | Min
                            | Max
                            | Opacity
                            | Twirl
                            | Distort
                            | Flow
                            | Modulo
                            | HueShift
                            | Saturation
                            | Levels
                            | Curves
                            | Blur
                            | GaussianBlur
                            | Sharpen
                            | EdgeDetect
                            | Dilate
                            | Erode
                            | ErodeAlpha
                            | DilateAlpha
                            | HeightNormal
                            | Bricks
                            | Hexagon
                            | Tiles
                            | Stripes
                            | Weave
                            | Switch
                            | Compare
                    ) {
                        field(ui, "Value", &mut n.value);
                    }
                    if n.kind == Swizzle {
                        ui.label("Channels · rgba");
                        ui.add(
                            egui::TextEdit::singleline(&mut n.channels)
                                .char_limit(4)
                                .hint_text("bgra"),
                        );
                    }
                    if matches!(
                        n.kind,
                        Simplex
                            | Perlin
                            | Voronoi
                            | Fbm
                            | Turbulence
                            | RidgedNoise
                            | CurlNoise
                            | Twirl
                            | Mirror
                            | Repeat
                            | Kaleidoscope
                            | Bricks
                            | Hexagon
                            | Tiles
                            | Stripes
                            | Weave
                            | Posterize
                            | Noise
                            | TileNoise
                            | Cells
                            | Checker
                            | Wave
                            | Rings
                            | Transform
                            | Sine
                    ) {
                        field(ui, "Scale", &mut n.scale);
                    }
                    if matches!(
                        n.kind,
                        Simplex
                            | Perlin
                            | Voronoi
                            | Fbm
                            | Turbulence
                            | RidgedNoise
                            | CurlNoise
                            | Twirl
                            | Mirror
                            | Repeat
                            | Kaleidoscope
                            | Bricks
                            | Hexagon
                            | Tiles
                            | Stripes
                            | Weave
                            | HueShift
                            | Flow
                            | Noise
                            | TileNoise
                            | Cells
                            | Checker
                            | Wave
                            | Rings
                            | Transform
                            | Sine
                            | Gradient
                            | Time
                            | Value
                            | Image
                    ) {
                        field(ui, "Speed", &mut n.speed);
                    }
                    match n.kind {
                        Fbm | Turbulence | RidgedNoise => {
                            ui.add(egui::Slider::new(&mut n.octaves, 1..=10).text("Octaves"));
                            ui.add(
                                egui::Slider::new(&mut n.persistence, 0.0..=1.).text("Persistence"),
                            );
                        }
                        Voronoi | Cells => {
                            ui.add(egui::Slider::new(&mut n.jitter, 0.0..=1.).text("Jitter"));
                        }
                        Circle | Square => {
                            ui.add(egui::Slider::new(&mut n.feather, 0.0..=1.).text("Feather"));
                        }
                        Bricks => field(ui, "Stagger", &mut n.stagger),
                        _ => {}
                    }
                    if matches!(
                        n.kind,
                        Image
                            | Transform
                            | Noise
                            | TileNoise
                            | Fbm
                            | Turbulence
                            | RidgedNoise
                            | Simplex
                            | Perlin
                            | Voronoi
                            | Cells
                            | Circle
                            | Square
                            | Checker
                            | Rings
                            | Gradient
                            | Wave
                            | Bricks
                            | Stripes
                            | Tiles
                            | Hexagon
                            | Weave
                            | Twirl
                            | Kaleidoscope
                            | Mirror
                            | Repeat
                    ) {
                        field(ui, "Offset X", &mut n.offset[0]);
                        field(ui, "Offset Y", &mut n.offset[1]);
                    }
                    field(ui, "Gain", &mut n.gain);
                    field(ui, "Bias", &mut n.bias);
                }
                ui.separator();
                ui.label("Hold P for previews · Drag an input to rewire · Right-click to unlink");
                ui.weak("Drag to select · Middle drag to pan");
            });
        });
        if remove && self.graph.nodes.len() > 1 {
            self.graph.nodes.retain(|n| n.id != self.selected);
            for n in &mut self.graph.nodes {
                for v in &mut n.inputs {
                    if *v == Some(self.selected) {
                        *v = None;
                    }
                }
            }
            if self.graph.output == self.selected {
                self.graph.output = self.graph.nodes[0].id;
            }
            self.selected = self.graph.output;
            self.wire = None;
        }
        let back = ui.interact(work, ui.scope_id().with("pan"), Sense::click_and_drag());
        if back.dragged_by(egui::PointerButton::Middle) {
            self.pan += back.drag_delta();
        }
        if back.clicked() {
            self.wire = None;
        }
        if ui.rect_contains_pointer(work) {
            let zoom = (self.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.003).exp())
                .clamp(0.55, 1.8);
            let cursor = ui.ctx().pointer_hover_pos().unwrap_or(work.center()) - work.min;
            self.pan = cursor - (cursor - self.pan) * (zoom / self.zoom);
            self.zoom = zoom;
        }
        grid(ui, work, self.pan);
        let z = self.zoom;
        let p = ui.painter().with_clip_rect(work);
        let origin = work.min + self.pan;
        let top = |n: &Node| origin + Vec2::from(n.position) * z;
        let out = |n: &Node| top(n) + vec2(172., 18.) * z;
        let input = |n: &Node, i: usize| top(n) + vec2(0., 51. + i as f32 * 26.) * z;
        let cable = |a: Pos2, b: Pos2, c: C| {
            let d = vec2(((b.x - a.x).abs() * 0.5).max(42. * z), 0.);
            p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                [a, a + d, b - d, b],
                false,
                C::TRANSPARENT,
                Stroke::new(2.5 * z, c),
            ));
        };
        for n in &self.graph.nodes {
            for (i, key) in n.inputs.iter().enumerate() {
                if let Some(source) = self.graph.nodes.iter().find(|v| Some(v.id) == *key) {
                    cable(out(source), input(n, i), accent(source.kind));
                }
            }
            if self.wire == Some(n.id)
                && let Some(cursor) = ui.ctx().pointer_hover_pos()
            {
                cable(out(n), cursor, accent(n.kind));
            }
        }
        let peek = !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_down(egui::Key::P));
        if !peek {
            self.previews.clear();
        }
        let mut budget = 3;
        let mut connection = None;
        let mut socket_click = false;
        let mut drag = None;
        let mut select = None;
        let preview_graph = peek.then(|| self.graph.clone());
        for n in &mut self.graph.nodes {
            let id = ui.scope_id().with(("node", n.id));
            let color = accent(n.kind);
            let footer = 42. + 26. * n.ports().len() as f32;
            let r = Rect::from_min_size(
                top(n),
                vec2(172., footer + if peek { 117. } else { 38. }) * z,
            );
            if !r.intersects(work) {
                continue;
            }
            let response = ui.interact(r.intersect(work), id, Sense::click_and_drag());
            if response.clicked() || response.secondary_clicked() || response.drag_started() {
                select = Some((
                    n.id,
                    ui.input(|i| i.modifiers.shift || i.modifiers.command)
                        || (response.secondary_clicked() || response.drag_started())
                            && self.selection.multiple.contains(&n.id),
                ));
            }
            if response.dragged() {
                drag = Some((n.id, response.drag_delta() / z));
            }
            p.rect_filled(r, 7., C::from_rgb(33, 43, 59));
            p.rect_filled(
                Rect::from_min_size(r.min, vec2(r.width(), 35. * z)),
                6.,
                color.gamma_multiply(0.22),
            );
            p.rect_stroke(
                r,
                7.,
                Stroke::new(
                    1.5,
                    if self.selected == n.id || self.selection.multiple.contains(&n.id) {
                        color
                    } else {
                        C::from_rgb(62, 78, 100)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            p.text(
                r.min + vec2(12., 17.) * z,
                Align2::LEFT_CENTER,
                format!(
                    "{:?}   #{}{}",
                    n.kind,
                    n.id,
                    n.group.map(|v| format!("   G{v}")).unwrap_or_default()
                ),
                FontId::proportional(14. * z),
                color,
            );
            if n.id == self.graph.output {
                p.text(
                    r.min + vec2(144., 17.) * z,
                    Align2::CENTER_CENTER,
                    "OUT",
                    FontId::proportional(9. * z),
                    C::WHITE,
                );
            }
            let text = p.with_clip_rect(r.shrink(3.).intersect(work));
            if matches!(n.kind, Kind::Color | Kind::Ramp) {
                for i in 0..24 {
                    let rgba: [u8; 4] = std::array::from_fn(|k| {
                        let t = if n.kind == Kind::Ramp {
                            i as f32 / 23.
                        } else {
                            0.
                        };
                        ((n.color[k] * (1. - t) + n.end[k] * t).clamp(0., 1.) * 255.) as u8
                    });
                    text.rect_filled(
                        Rect::from_min_size(
                            r.min + vec2(10. + i as f32 * 6.2, footer) * z,
                            vec2(6.6, 11.) * z,
                        ),
                        0.,
                        C::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]),
                    );
                }
            } else {
                let detail = match n.kind {
                    Kind::Image => n.image.rsplit('/').next().unwrap_or("").to_string(),
                    Kind::Swizzle => n.channels().to_owned(),
                    Kind::Fbm | Kind::Turbulence | Kind::RidgedNoise => format!(
                        "Scale {:.1} · {} oct · {:.2}",
                        n.scale, n.octaves, n.persistence
                    ),
                    Kind::Voronoi | Kind::Cells => {
                        format!("Scale {:.1}   Jitter {:.2}", n.scale, n.jitter)
                    }
                    Kind::Circle | Kind::Square => {
                        format!("Size {:.2}   Feather {:.2}", n.value, n.feather)
                    }
                    Kind::Bricks => format!(
                        "Scale {:.1}  Joint {:.2}  Shift {:.2}",
                        n.scale, n.value, n.stagger
                    ),
                    Kind::HeightNormal => format!("Strength {:.2}", n.value),
                    Kind::Blur
                    | Kind::GaussianBlur
                    | Kind::Erode
                    | Kind::Dilate
                    | Kind::ErodeAlpha
                    | Kind::DilateAlpha => format!("Radius {:.0} px", n.value.round().max(1.)),
                    Kind::Mix | Kind::Switch => {
                        if n.inputs[2].is_some() {
                            "Linked factor".into()
                        } else {
                            format!("Factor {:.2}", n.value)
                        }
                    }
                    Kind::Noise
                    | Kind::TileNoise
                    | Kind::Perlin
                    | Kind::Simplex
                    | Kind::Rings
                    | Kind::Checker => format!("Scale {:.2}   Speed {:.2}", n.scale, n.speed),
                    Kind::Value | Kind::Time => {
                        format!("Value {:.2}   Speed {:.2}", n.value, n.speed)
                    }
                    Kind::Transform
                    | Kind::Wave
                    | Kind::Stripes
                    | Kind::Twirl
                    | Kind::Sine
                    | Kind::Tiles
                    | Kind::Weave
                    | Kind::Hexagon => format!("Value {:.2}   Scale {:.2}", n.value, n.scale),
                    _ if n.ports().len() == 2 && n.inputs[1].is_none() => {
                        format!("B   {:.2}", n.value)
                    }
                    _ => format!("Offset {:.2}, {:.2}", n.offset[0], n.offset[1]),
                };
                text.text(
                    r.min + vec2(10., footer) * z,
                    Align2::LEFT_TOP,
                    detail,
                    FontId::proportional(11. * z),
                    C::LIGHT_GRAY,
                );
            }
            text.text(
                r.min + vec2(10., footer + 15.) * z,
                Align2::LEFT_TOP,
                format!("Gain {:.2}   Bias {:.2}", n.gain, n.bias),
                FontId::proportional(11. * z),
                C::LIGHT_GRAY,
            );
            if let Some(graph) = &preview_graph {
                if budget > 0 && !self.previews.contains_key(&n.id) {
                    let mut graph = graph.clone();
                    graph.output = n.id;
                    if let Ok(program) = graph.compile(frame.assets) {
                        let image = program.render(time as f32, 48);
                        let data =
                            egui::ColorImage::from_rgba_unmultiplied([48, 48], image.as_raw());
                        self.previews.insert(
                            n.id,
                            ui.ctx().load_texture(
                                format!("node-{}", n.id),
                                data,
                                Default::default(),
                            ),
                        );
                        budget -= 1;
                    }
                }
                if let Some(tex) = self.previews.get(&n.id) {
                    p.image(
                        tex.id(),
                        Rect::from_min_size(
                            r.min + vec2(48., footer + 34.) * z,
                            Vec2::splat(76. * z),
                        ),
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        C::WHITE,
                    );
                }
            }
            let socket = |at: Pos2, i: usize, fill: C| {
                p.circle_filled(at, 7. * z, INK);
                p.circle_stroke(at, 6. * z, Stroke::new(2., fill));
                p.circle_filled(at, 3. * z, fill);
                ui.interact(
                    Rect::from_center_size(at, Vec2::splat(20. * z)).intersect(work),
                    id.with(i),
                    Sense::click_and_drag(),
                )
                .on_hover_cursor(egui::CursorIcon::Crosshair)
            };
            let source = socket(out(n), 4, color);
            if source.clicked() || source.drag_started() {
                self.wire = Some(n.id);
                self.dragging_wire = source.drag_started();
                self.selected = n.id;
            }
            for (i, label) in n.ports().iter().enumerate() {
                let at = input(n, i);
                p.text(
                    at + vec2(14., 0.) * z,
                    Align2::LEFT_CENTER,
                    *label,
                    FontId::proportional(13. * z),
                    C::WHITE,
                );
                let response = socket(at, i, if n.inputs[i].is_some() { TEAL } else { C::GRAY });
                if response.drag_started_by(egui::PointerButton::Primary) {
                    self.wire = n.inputs[i].take();
                    self.dragging_wire = self.wire.is_some();
                }
                if response.secondary_clicked() {
                    socket_click = true;
                    n.inputs[i] = None;
                }
                if (response.clicked()
                    || response.contains_pointer() && ui.input(|i| i.pointer.primary_released()))
                    && let Some(from) = self.wire.take()
                {
                    connection = Some((n.id, i, from));
                }
            }
        }
        if (back.dragged_by(egui::PointerButton::Primary)
            || back.drag_stopped_by(egui::PointerButton::Primary))
            && let Some((a, b)) =
                ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
        {
            let area = Rect::from_two_pos(a, b).intersect(work);
            p.rect_filled(area, 2., BLUE.gamma_multiply(0.16));
            p.rect_stroke(area, 2., (1., BLUE), egui::StrokeKind::Inside);
            let mut hits = Vec::new();
            for node in &self.graph.nodes {
                if area.intersects(Rect::from_min_size(
                    top(node),
                    vec2(172., 46. + 26. * node.ports().len() as f32) * z,
                )) {
                    hits.push(node.id);
                }
            }
            if let Some(id) = hits.last() {
                self.selected = *id;
            }
            self.selection.multiple = hits;
        }
        if let Some((id, extend)) = select {
            self.selected = id;
            self.selection.select(&self.graph, id, extend);
        }
        if let Some((id, delta)) = drag {
            for n in &mut self.graph.nodes {
                if n.id == id || self.selection.multiple.contains(&n.id) {
                    n.position = (Vec2::from(n.position) + delta).into();
                }
            }
        }
        if !socket_click && let Some(action) = tools::menu(ui, work, true, true, frame.prefs) {
            let at = match action {
                tools::Action::Insert(_, position) => (position - origin) / z,
                _ => Vec2::ZERO,
            };
            self.selection
                .execute(&mut self.graph, &mut self.selected, action, at);
        }
        if self.dragging_wire && ui.input(|i| i.pointer.primary_released()) {
            self.dragging_wire = false;
            self.wire = None;
        }
        if let Some((id, i, from)) = connection {
            let n = self.graph.nodes.iter_mut().find(|n| n.id == id).unwrap();
            n.inputs[i] = Some(from);
            if let Err(e) = self.graph.compile(frame.assets) {
                self.error = e.to_string();
                self.graph = old;
                return;
            }
        }
        let changed = self.graph != old;
        if changed || self.last < 0. {
            self.previews.clear();
            if changed && self.last >= 0. {
                let moving = ui.input(|i| i.pointer.primary_down());
                if !moving || !self.dragging {
                    self.dragging = moving;
                    self.undo.push(old);
                    if self.undo.len() > 100 {
                        self.undo.remove(0);
                    }
                }
                self.redo.clear();
            }
            self.program = match self.graph.compile(frame.assets) {
                Ok(p) => {
                    self.error.clear();
                    Some(p)
                }
                Err(e) => {
                    self.error = e.to_string();
                    self.preview = None;
                    None
                }
            };
        }
        if let Some(program) = &self.program
            && (changed
                || self.last < 0.
                || (!self.paused && program.animated && time - self.last > 0.066))
        {
            self.last = time;
            let image = program.render(time as f32, 192);
            let data = egui::ColorImage::from_rgba_unmultiplied([192, 192], image.as_raw());
            if let Some(tex) = &mut self.preview {
                tex.set(data, Default::default());
            } else {
                self.preview = Some(ui.ctx().load_texture("preview", data, Default::default()));
            }
        }
    }
}
