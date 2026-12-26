use crate::icons::{self, BLUE, GOLD, Icon, TEAL, VIOLET};
use egui::{Color32 as C, Id, Rect, Ui, Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// Search, filtering and favorites are interactions within the picker.
// The tile handler calls ui.close() when the user commits a selection.
pub fn menu(
    ui: &mut Ui,
    label: impl Into<String>,
    content: impl FnOnce(&mut Ui),
) -> egui::Response {
    use egui::containers::menu::{MenuButton, MenuConfig};
    MenuButton::new(label.into())
        .config(MenuConfig::default().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
        .ui(ui, content)
        .0
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Library {
    stars: BTreeSet<String>,
    recent: BTreeMap<String, Vec<String>>,
}
impl Library {
    pub fn load(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("library"), self));
    }
    pub fn current(ctx: &egui::Context) -> Self {
        ctx.data(|d| d.get_temp(Id::unique("library")))
            .unwrap_or_default()
    }
}
fn category<'a>(kind: &'a str, label: &'a str) -> &'a str {
    match label {
        "Raise" | "Lower" | "Smooth" | "Terrace" | "Flatten" | "Sharpen" | "Noise"
            if kind == "Brush" =>
        {
            "Sculpt"
        }
        "Paint" | "Erase" | "Grass" | "Clear grass" => "Surface",
        "Animator" | "Skeleton" | "Bone" => "Animation",
        "Group" | "Folder" | "Empty" => "Organization",
        "Cube" | "Plane" | "Sphere" | "Cylinder" | "Torus" => "Primitives",
        "Dynamic" | "Capsule Collider" | "Rigid Body" | "Box Collider" | "Sphere Collider" => {
            "Physics"
        }
        "BoxShape" | "VectorShape" | "Ellipse" | "ImageMask" | "Image" | "TextSpace" => "Artwork",
        "TextInput" | "Slider" | "Toggle" | "Button" | "Checkbox" | "Dropdown" => "Controls",
        "UILayout" | "HorizontalScroll" | "ScrollableShape" => "Layout",
        _ if label.starts_with("scene/") => "Scene assets",
        _ if label.contains('/') => label.split('/').next().unwrap_or(kind),
        _ => kind,
    }
}
pub fn icon(label: &str) -> Icon {
    match label {
        "Terrain" | "Grass" | "Clear grass" => Icon::Terrain,
        "Animator" => Icon::Animation,
        "Bone" => Icon::Bone,
        "Skeleton" => Icon::Skeleton,
        "Cylinder" => Icon::Cylinder,
        "BillboardCanvas" => Icon::Billboard,
        "VectorShape" | "VectorMask" => Icon::Curve,
        "InputBinding" => Icon::Keyboard,
        "Slider" | "Progress" => Icon::Slider,
        "Toggle" | "Checkbox" => Icon::Check,
        "Dropdown" => Icon::Dropdown,
        "BooleanGroup" => Icon::Group,
        "SizeConstraint" | "AspectConstraint" => Icon::Scale,
        "EllipseMask" => Icon::Image,
        "Canvas" | "UILayout" | "HorizontalScroll" | "ScrollableShape" => Icon::Canvas,
        "Point Light" | "Directional Light" | "Spot Light" => Icon::Sun,
        "Camera" => Icon::Camera,
        "ParticleSystem" => Icon::Particles,
        "Folder" => Icon::Folder,
        "Group" => Icon::Group,
        "Capsule Collider" => Icon::Capsule,
        "Box Collider" => Icon::Cube,
        "Sphere Collider" | "Dynamic" | "Rigid Body" => Icon::Body,
        "TextSpace" | "TextInput" => Icon::Font,
        "AudioSource" => Icon::Audio,
        "BezierCurve" | "CircularCurve" | "PolylineCurve" => Icon::Curve,
        "Button" | "Image" | "ImageMask" | "Decal" => Icon::Image,
        "None" | "Empty" => Icon::Empty,
        _ if label.ends_with(".mat") => Icon::Material,
        _ if label.ends_with(".wgsl") => Icon::Shader,
        _ if label.ends_with(".ahimage") || label.ends_with(".png") || label.ends_with(".jpg") => {
            Icon::Image
        }
        _ => Icon::Cube,
    }
}
fn preview(ui: &Ui, r: Rect, name: &str, kind: &str, color: C) {
    let p = ui.painter_at(r);
    let c = r.center();
    if let Some(texture) =
        ui.data(|d| d.get_temp::<egui::TextureHandle>(Id::unique(("asset-tile", name))))
    {
        p.image(
            texture.id(),
            Rect::from_center_size(c, vec2(48., 30.)),
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            C::WHITE,
        );
        return;
    }
    if kind == "Brush" {
        for y in -6..=6 {
            let points = (0..23)
                .map(|i| {
                    let x = (i as f32 - 11.) / 11.;
                    let f = (1. - x * x - (y as f32 / 7.).powi(2)).max(0.);
                    let h = match name {
                        "Raise" => f * f,
                        "Lower" => -f * f,
                        "Flatten" => f.min(0.5),
                        "Smooth" => f * 0.4,
                        "Terrace" => (f * 3.).floor() / 3.,
                        "Noise" => f * (x * 21. + y as f32 * 2.).sin(),
                        "Sharpen" => f.powi(6),
                        "Grass" => f * (x * 13.).sin().abs(),
                        "Paint" => f * 0.15,
                        "Erase" => -f * 0.4,
                        _ => 0.,
                    };
                    c + vec2(x * 24. + y as f32 * 0.9, y as f32 * 1.35 - h * 9.)
                })
                .collect::<Vec<_>>();
            p.add(egui::Shape::line(
                points,
                (
                    1.,
                    color.gamma_multiply(if name == "Paint" { 1. } else { 0.65 }),
                ),
            ));
        }
    } else if kind == "Font"
        && (crate::canvas::FONTS.contains(&name)
            || ui.data(|d| {
                d.get_temp::<Vec<String>>(Id::unique("font-keys"))
                    .is_some_and(|keys| keys.iter().any(|k| k == name))
            }))
    {
        p.text(
            c,
            egui::Align2::CENTER_CENTER,
            "Aa",
            egui::FontId::new(19., egui::FontFamily::Name(name.into())),
            color,
        );
    } else if matches!(name, "Plane" | "Sphere" | "Sphere Collider" | "Torus") {
        if name == "Plane" {
            p.add(egui::Shape::convex_polygon(
                vec![
                    c - vec2(16., 0.),
                    c - vec2(0., 7.),
                    c + vec2(16., 0.),
                    c + vec2(0., 7.),
                ],
                color.gamma_multiply(0.25),
                (1.4, color),
            ));
        } else {
            p.circle_stroke(c, 10., (1.7, color));
            if name == "Torus" {
                p.circle_stroke(c, 4., (1.5, color));
            }
        }
    } else {
        icons::paint(ui, r, icon(name), color);
    }
}
pub fn show<'a>(
    ui: &mut Ui,
    kind: &str,
    items: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let id = Id::unique(("picker", kind));
    let mut lib = Library::current(ui.ctx());
    let (mut query, mut mode) = ui
        .data(|d| d.get_temp::<(String, u8)>(id))
        .unwrap_or_default();
    ui.set_min_width(316.);
    ui.set_max_width(316.);
    ui.add(
        egui::TextEdit::singleline(&mut query)
            .hint_text(format!("Search {kind}"))
            .desired_width(302.),
    );
    ui.horizontal(|ui| {
        for (i, label) in ["All", "Favorites", "Recent"].iter().enumerate() {
            ui.selectable_value(&mut mode, i as u8, *label);
        }
    });
    let items = items.into_iter().collect::<Vec<_>>();
    let mut grouped: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let key = |v: &str| format!("{kind}/{v}");
    let filter = query.to_lowercase();
    let recent = lib.recent.get(kind).cloned().unwrap_or_default();
    for &name in &items {
        if !name.to_lowercase().contains(&filter) {
            continue;
        }
        if mode == 1 && !lib.stars.contains(&key(name))
            || mode == 2 && !recent.iter().any(|r| r == name)
        {
            continue;
        }
        grouped
            .entry(if mode == 2 {
                "Recent"
            } else {
                category(kind, name)
            })
            .or_default()
            .push(name);
    }
    let mut result = None;
    egui::ScrollArea::vertical()
        .max_height(422.)
        .id_salt(id)
        .show(ui, |ui| {
            if grouped.is_empty() {
                ui.weak("No matches");
            }
            for (i, (title, mut list)) in grouped.into_iter().enumerate() {
                if mode == 2 {
                    list.sort_by_key(|name| recent.iter().position(|v| v == name));
                }
                let color = [TEAL, BLUE, GOLD, VIOLET][i % 4];
                ui.colored_label(color, title);
                ui.horizontal_wrapped(|ui| {
                    for name in list {
                        let star = lib.stars.contains(&key(name));
                        let (r, response) =
                            ui.allocate_exact_size(vec2(96., 57.), egui::Sense::click_and_drag());
                        ui.painter().rect_filled(
                            r,
                            5.,
                            if response.hovered() {
                                C::from_rgb(51, 72, 99)
                            } else {
                                C::from_rgb(34, 45, 61)
                            },
                        );
                        let center = r.center() - vec2(0., 9.);
                        preview(
                            ui,
                            Rect::from_center_size(center, Vec2::new(80., 31.)),
                            name,
                            kind,
                            color,
                        );
                        let label = name.rsplit('/').next().unwrap_or(name);
                        let short = if label.chars().count() > 14 {
                            format!("{}…", label.chars().take(12).collect::<String>())
                        } else {
                            label.to_owned()
                        };
                        let p = ui.painter_at(r);
                        p.text(
                            r.center() + vec2(0., 15.),
                            egui::Align2::CENTER_CENTER,
                            short,
                            egui::FontId::proportional(11.),
                            C::WHITE,
                        );
                        if star {
                            p.circle_filled(r.right_top() + vec2(-7., 7.), 3., GOLD);
                        }
                        if response.clicked() {
                            result = Some(name);
                        }
                        response.context_menu(|ui| {
                            if ui
                                .button(if star {
                                    "Remove favorite"
                                } else {
                                    "Add favorite"
                                })
                                .clicked()
                            {
                                if star {
                                    lib.stars.remove(&key(name));
                                } else {
                                    lib.stars.insert(key(name));
                                }
                                ui.close();
                            }
                        });
                        response.on_hover_text(format!("{name}\nRight-click for favorites"));
                    }
                });
            }
        });
    if let Some(name) = result {
        let rec = lib.recent.entry(kind.to_owned()).or_default();
        rec.retain(|v| v != name);
        rec.insert(0, name.to_owned());
        rec.truncate(12);
        query.clear();
        ui.close();
    }
    lib.load(ui.ctx());
    ui.data_mut(|d| d.insert_temp(id, (query, mode)));
    result
}
