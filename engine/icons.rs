use egui::{Color32 as C, Rect, Stroke, Ui, Vec2, vec2};
pub const BLUE: C = C::from_rgb(109, 176, 255);
pub const TEAL: C = C::from_rgb(95, 222, 191);
pub const GOLD: C = C::from_rgb(254, 193, 111);
pub const VIOLET: C = C::from_rgb(198, 151, 255);
pub const RED: C = C::from_rgb(250, 123, 136);
pub const TEXT: C = C::from_rgb(213, 226, 240);
#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Play,
    Stop,
    Move,
    Rotate,
    Scale,
    Inspector,
    Sun,
    Chart,
    Viewport,
    Save,
    Cube,
    Camera,
    Group,
    Canvas,
    Body,
    Empty,
    Plus,
    Folder,
    Import,
    Image,
    Material,
    Shader,
    Local,
    World,
    Trash,
    Copy,
    Font,
    Terrain,
    Curve,
    Audio,
    Eye,
    Lock,
    Check,
    Dropdown,
    Slider,
    Particles,
    Animation,
    Bone,
    Skeleton,
    Keyboard,
    Capsule,
    Cylinder,
    Billboard,
    Raise,
    Lower,
    Flat,
    Wave,
    Steps,
    Union,
    Subtract,
    Intersect,
    Separate,
}
pub fn button(ui: &mut Ui, kind: Icon, hint: &str, on: bool, color: C) -> bool {
    let (r, response) = ui.allocate_exact_size(Vec2::splat(27.), egui::Sense::click());
    let t = if ui.style().animation_time > 0. {
        ui.ctx()
            .animate_bool(response.id.with("hover"), response.hovered())
    } else {
        0.
    };
    let r = r.expand(t * 1.25);
    if on || response.hovered() || matches!(kind, Icon::Play | Icon::Stop) {
        ui.painter().rect_filled(
            r,
            9.,
            if matches!(kind, Icon::Play | Icon::Stop) {
                color.gamma_multiply(0.22)
            } else if on {
                C::from_rgb(27, 107, 105)
            } else {
                C::from_rgb(32, 67, 75)
            },
        );
    }
    paint(ui, r, kind, if on { C::WHITE } else { color });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint)
        .clicked()
}
pub fn mark(ui: &mut Ui, kind: Icon, color: C) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(19.), egui::Sense::hover());
    paint(ui, r, kind, color)
}
pub fn paint(ui: &Ui, r: Rect, kind: Icon, color: C) {
    // The sprite uses only absolute M and implicit line segments. Parse once.
    type Sprite = std::collections::HashMap<&'static str, Vec<Vec<Vec2>>>;
    static ICONS: std::sync::OnceLock<Sprite> = std::sync::OnceLock::new();
    let paths = ICONS.get_or_init(|| {
        include_str!("icons.svg")
            .lines()
            .filter_map(|line| {
                let name = line.split_once("id=\"")?.1.split_once('"')?.0;
                let data = line.split_once("path d=\"")?.1.split_once('"')?.0;
                Some((
                    name,
                    data.split('M')
                        .skip(1)
                        .map(|path| {
                            path.split_whitespace()
                                .map(|point| {
                                    let (x, y) = point.split_once(',').unwrap();
                                    vec2(
                                        x.parse::<f32>().unwrap() - 10.,
                                        y.parse::<f32>().unwrap() - 10.,
                                    )
                                })
                                .collect()
                        })
                        .collect(),
                ))
            })
            .collect()
    });
    let scale = (r.size().min_elem() / 20.).min(1.);
    for path in &paths[format!("{kind:?}").as_str()] {
        ui.painter().add(egui::Shape::line(
            path.iter().map(|&v| r.center() + v * scale).collect(),
            Stroke::new(1.55 * scale, color),
        ));
    }
}
