use super::*;
pub const INK: Color32 = Color32::from_rgb(6, 16, 22);
pub const PANEL: Color32 = Color32::from_rgb(11, 28, 35);
pub const LINE: Color32 = Color32::from_rgb(35, 63, 70);
pub fn apply(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(6., 5.);
    style.spacing.button_padding = egui::vec2(8., 4.);
    style.spacing.interact_size.y = 22.;
    let v = &mut style.visuals;
    v.override_text_color = Some(TEXT);
    v.window_fill = PANEL;
    v.window_corner_radius = 14.into();
    v.menu_corner_radius = 10.into();
    v.panel_fill = PANEL;
    v.extreme_bg_color = INK;
    v.faint_bg_color = Color32::from_rgb(20, 46, 53);
    v.selection.bg_fill = Color32::from_rgb(28, 92, 93);
    v.selection.stroke = egui::Stroke::new(1.3, TEAL);
    v.hyperlink_color = TEAL;
    v.window_stroke = (1., LINE).into();
    v.widgets.noninteractive.bg_stroke = (1., LINE).into();
    v.widgets.noninteractive.fg_stroke = (1., Color32::from_rgb(155, 191, 194)).into();
    for (w, c) in [
        (&mut v.widgets.inactive, [21, 45, 54]),
        (&mut v.widgets.hovered, [35, 76, 82]),
        (&mut v.widgets.active, [30, 97, 96]),
        (&mut v.widgets.open, [31, 86, 91]),
    ] {
        w.corner_radius = 8.into();
        w.bg_fill = Color32::from_rgb(c[0], c[1], c[2]);
        w.weak_bg_fill = w.bg_fill;
        w.bg_stroke = egui::Stroke::NONE;
        w.fg_stroke = (1.35, TEXT).into();
    }
    v.widgets.hovered.fg_stroke = (1.6, TEAL).into();
}
pub fn gradient(ui: &egui::Ui, r: Rect, a: Color32, b: Color32) {
    let mut m = egui::Mesh::default();
    for (pos, c) in [
        (r.left_top(), a),
        (r.right_top(), b),
        (r.right_bottom(), b),
        (r.left_bottom(), a),
    ] {
        m.colored_vertex(pos, c);
    }
    m.indices = vec![0, 1, 2, 2, 3, 0];
    ui.painter().add(m);
}
pub fn brand(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(27.), egui::Sense::hover());
    let p = ui.painter();
    let c = r.center();
    for (offset, s, color) in [
        (egui::vec2(-3., 2.), 10., TEAL),
        (egui::vec2(8., -7.), 5., GOLD),
    ] {
        let points = (0..32)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 32.;
                c + offset + egui::vec2(a.cos().powi(3), a.sin().powi(3)) * s
            })
            .collect::<Vec<_>>();
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(c + offset, color);
        for point in points {
            mesh.colored_vertex(point, color);
        }
        for i in 0..32 {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 32);
        }
        p.add(mesh);
    }
    if ui.available_width() > 970. {
        ui.label(
            egui::RichText::new("Aghari")
                .font(egui::FontId::new(
                    19.,
                    egui::FontFamily::Name("Outfit".into()),
                ))
                .color(TEAL),
        );
    }
}
pub fn title(ui: &mut egui::Ui, title: &str) {
    let (icon, tint) = match title {
        "Explorer" => (Icon::Cube, TEAL),
        "Inspector" => (Icon::Inspector, BLUE),
        "Console" => (Icon::Chart, VIOLET),
        "Asset Manager" => (Icon::Folder, GOLD),
        "Terrain" => (Icon::Terrain, TEAL),
        "Lighting" => (Icon::Sun, GOLD),
        _ => (Icon::Material, VIOLET),
    };
    let (r, _) = ui.allocate_exact_size(Vec2::splat(24.), egui::Sense::hover());
    ui.painter().rect_filled(r, 8., tint.gamma_multiply(0.15));
    icons::paint(ui, r.shrink(3.), icon, tint);
}
