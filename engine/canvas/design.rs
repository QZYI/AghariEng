use super::*;
use egui::{Color32 as C, Painter, emath::Rot2};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fill {
    pub color: [u8; 4],
    #[serde(default)]
    pub end: Option<[u8; 4]>,
    #[serde(default)]
    pub radial: bool,
    #[serde(default)]
    pub angle: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    pub color: [u8; 4],
    #[serde(default)]
    pub offset: [f32; 2],
    #[serde(default)]
    pub blur: f32,
    #[serde(default)]
    pub inner: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pen {
    pub color: [u8; 4],
    pub width: f32,
    #[serde(default)]
    pub align: StrokeAlign,
    #[serde(default)]
    pub dash: [f32; 2],
    #[serde(default)]
    pub join: String,
    #[serde(default)]
    pub cap: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Span {
    pub text: String,
    pub color: Option<[u8; 4]>,
    pub size: Option<f32>,
    pub font: Option<String>,
    pub weight: Option<u16>,
}
pub fn rgba([r, g, b, a]: [u8; 4]) -> C {
    C::from_rgba_unmultiplied(r, g, b, a)
}
pub fn corners(rect: Rect, radii: [f32; 4], s: f32) -> Vec<Pos2> {
    let mut result = Vec::new();
    for (i, p) in [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
    .into_iter()
    .enumerate()
    {
        let r = (radii[i] * s).clamp(0., rect.size().min_elem().max(0.) * 0.5);
        if r == 0. {
            result.push(p);
            continue;
        }
        let start = (i as f32 + 2.) * std::f32::consts::FRAC_PI_2;
        let center = p + vec2(
            (rect.center().x - p.x).signum(),
            (rect.center().y - p.y).signum(),
        ) * r;
        let segments = (2. * r.sqrt()).ceil().clamp(8., 64.) as i32;
        for j in 0..=segments {
            result.push(
                center
                    + Vec2::angled(
                        start + j as f32 * std::f32::consts::FRAC_PI_2 / segments as f32,
                    ) * r,
            );
        }
    }
    result.dedup_by(|a, b| a.distance_sq(*b) < 1e-6);
    if result.len() > 1 && result[0].distance_sq(*result.last().unwrap()) < 1e-6 {
        result.pop();
    }
    result
}
pub fn layout(parent: &Element, size: Vec2) -> Vec<Option<Rect>> {
    use taffy::prelude::*;
    let mut out = vec![None; parent.children.len()];
    let mut tree = TaffyTree::<()>::new();
    tree.disable_rounding();
    let mut ids = Vec::new();
    let mut slots = Vec::new();
    let dims = |[w, h]: [f32; 2]| Size {
        width: length(w),
        height: length(h),
    };
    for (i, c) in parent
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| c.visible && c.kind != "ImageMask")
    {
        let mut preferred = dims([c.width, c.height]);
        if parent.align == "Stretch" {
            if parent.horizontal {
                preferred.height = auto();
            } else {
                preferred.width = auto();
            }
        }
        let id = tree
            .new_leaf(Style {
                size: preferred,
                min_size: Size {
                    width: length(c.min_size[0]),
                    height: length(c.min_size[1]),
                },
                max_size: Size {
                    width: length(c.max_size[0]),
                    height: length(c.max_size[1]),
                },
                flex_grow: c.grow.max(0.),
                flex_shrink: c.shrink.max(0.),
                ..Default::default()
            })
            .expect("new leaf");
        slots.push(i);
        ids.push(id);
    }
    let [top, right, bottom, left] = parent.padding.map(|n| length(n.max(0.)));
    let root = tree
        .new_with_children(
            Style {
                size: dims(size.into()),
                padding: taffy::Rect {
                    left,
                    right,
                    top,
                    bottom,
                },
                gap: Size {
                    width: length(parent.gap),
                    height: length(parent.gap),
                },
                flex_direction: if parent.horizontal {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                },
                flex_wrap: if parent.wrap {
                    FlexWrap::Wrap
                } else {
                    FlexWrap::NoWrap
                },
                align_items: match parent.align.as_str() {
                    "End" => AlignItems::FLEX_END,
                    "Center" => AlignItems::CENTER,
                    "Stretch" => AlignItems::STRETCH,
                    _ => AlignItems::FLEX_START,
                },
                justify_content: match parent.justify.as_str() {
                    "Center" => JustifyContent::CENTER,
                    "End" => JustifyContent::FLEX_END,
                    "SpaceBetween" => JustifyContent::SPACE_BETWEEN,
                    "SpaceAround" => JustifyContent::SPACE_AROUND,
                    _ => JustifyContent::FLEX_START,
                },
                ..Default::default()
            },
            &ids,
        )
        .expect("flex root");
    tree.compute_layout(root, Size::MAX_CONTENT)
        .expect("fresh flex tree");
    for (i, id) in slots.into_iter().zip(ids) {
        let t = tree.layout(id).expect("computed layout");
        out[i] = Some(egui::Rect::from_min_size(
            egui::pos2(t.location.x, t.location.y),
            vec2(t.size.width, t.size.height),
        ));
    }
    out
}
pub fn fill_mesh(
    p: &Painter,
    path: &[Pos2],
    rect: Rect,
    pivot: Pos2,
    e: &Element,
    fill: &Fill,
    compound: Option<&(Vec<Pos2>, Vec<u32>)>,
) {
    let mut m = egui::Mesh::default();
    let a = rgba(fill.color);
    let b = rgba(fill.end.unwrap_or(fill.color));
    let axis = Vec2::angled(fill.angle);
    let inv = Rot2::from_angle(-e.rotation);
    let color = |pos: Pos2| {
        let uv =
            (pivot + inv * (pos - pivot) - rect.center()) / rect.size().max(Vec2::splat(0.001));
        let t = if fill.radial {
            uv.length() * 2.
        } else {
            0.5 + uv.dot(axis) / (axis.x.abs() + axis.y.abs())
        };
        let c = a.lerp_to_gamma(b, t.clamp(0., 1.));
        e.colorize(c, true)
    };
    let path = compound.map_or(path, |m| m.0.as_slice());
    let triangles = compound.map_or_else(|| polygon(path), |m| m.1.clone());
    let n = if fill.radial && fill.end.is_some() {
        12
    } else {
        1
    };
    for [i, j, k] in triangles.as_chunks::<3>().0 {
        let [a, b, c] = [*i, *j, *k].map(|i| path[i as usize]);
        for row in 0..=n {
            let width = n - row + 1;
            for x in 0..width {
                let pos = a + ((b - a) * x as f32 + (c - a) * row as f32) / n as f32;
                let id = m.vertices.len() as u32;
                m.colored_vertex(pos, color(pos));
                if x + 1 < width {
                    m.add_triangle(id, id + 1, id + width);
                }
                if x + 2 < width {
                    m.add_triangle(id + 1, id + width + 1, id + width);
                }
            }
        }
    }
    if compound.is_none() {
        fringe(p, &mut m, path, |pos| (egui::epaint::WHITE_UV, color(pos)));
    }
    p.add(m);
}
pub fn shadow(p: &Painter, path: &[Pos2], effect: &Shadow, s: f32) {
    let shifted = path
        .iter()
        .map(|&v| v + Vec2::from(effect.offset) * s)
        .collect::<Vec<_>>();
    let n = (effect.blur * s).clamp(1., 16.).ceil() as usize;
    let color = rgba(effect.color).gamma_multiply(1. / n as f32);
    if !effect.inner {
        let mut mesh = egui::Mesh::default();
        for &v in &shifted {
            mesh.colored_vertex(v, rgba(effect.color));
        }
        mesh.indices = polygon(&shifted);
        fringe(p, &mut mesh, &shifted, |_| {
            (egui::epaint::WHITE_UV, rgba(effect.color))
        });
        p.add(mesh);
    }
    for i in 1..=n {
        outline(
            p,
            &shifted,
            Stroke::new(effect.blur.max(1.) * s * i as f32 / n as f32, color),
            if effect.inner {
                StrokeAlign::Inner
            } else {
                StrokeAlign::Outer
            },
            3.,
        );
    }
}
pub fn pen(p: &Painter, points: &[Pos2], pen: &Pen, s: f32, limit: f32) {
    let color = rgba(pen.color);
    let stroke = Stroke::new(pen.width * s, color);
    if pen.dash[0] > 0. && pen.dash[1] > 0. && points.len() >= 3 {
        let area = (0..points.len())
            .map(|i| {
                cross(
                    points[i].to_vec2(),
                    points[(i + 1) % points.len()].to_vec2(),
                )
            })
            .sum::<f32>();
        let offset = match pen.align {
            StrokeAlign::Inner => -0.5,
            StrokeAlign::Center => 0.,
            StrokeAlign::Outer => 0.5,
        };
        let [dash, gap] = pen.dash.map(|v| (v * s).max(0.75));
        let mut phase = 0.;
        let mut budget = 4096;
        for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
            let dir = (b - a).normalized();
            let origin = a + vec2(dir.y, -dir.x) * area.signum() * offset * stroke.width;
            let len = a.distance(b);
            let mut start = -phase;
            while start < len && budget > 0 {
                budget -= 1;
                if start + dash > 0. {
                    let mut line = [
                        origin + dir * start.max(0.),
                        origin + dir * (start + dash).min(len),
                    ];
                    if pen.cap == "Square" {
                        line[0] -= dir * stroke.width * 0.5;
                        line[1] += dir * stroke.width * 0.5;
                    }
                    p.line_segment(line, stroke);
                    if pen.cap == "Round" {
                        for end in line {
                            p.circle_filled(end, stroke.width * 0.5, color);
                        }
                    }
                }
                start += dash + gap;
            }
            phase = (phase + len) % (dash + gap);
        }
    } else {
        outline(
            p,
            points,
            stroke,
            pen.align,
            if matches!(pen.join.as_str(), "Bevel" | "Round") {
                1.
            } else {
                limit
            },
        );
        if pen.join == "Round" && pen.align == StrokeAlign::Center {
            for &v in points {
                p.circle_filled(v, stroke.width * 0.5, color);
            }
        }
    }
}
pub fn text(ui: &Ui, p: &Painter, e: &Element, rect: Rect, pivot: Pos2, s: f32, color: C) {
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    if e.text_wrap || e.overflow == "Ellipsis" {
        job.wrap.max_width = rect.width().max(1.);
    }
    if e.overflow == "Ellipsis" {
        job.wrap.max_rows = if e.text_wrap {
            (rect.height() / (s * e.line_height.max(e.size)))
                .floor()
                .max(1.) as usize
        } else {
            1
        };
    }
    let fonts = ui
        .data(|d| d.get_temp::<Vec<String>>(egui::Id::unique("font-keys")))
        .unwrap_or_default();
    let mut append = |text: &str, font: &str, size: f32, weight: u16, color: C| {
        let name = if FONTS.contains(&font) || fonts.iter().any(|f| f == font) {
            font
        } else {
            FONTS[0]
        };
        let format = TextFormat {
            font_id: FontId::new((size * s).clamp(1., 512.), FontFamily::Name(name.into())),
            color,
            line_height: (e.line_height > 0.).then_some(e.line_height * s),
            extra_letter_spacing: (e.letter_spacing + (weight as f32 - 400.).max(0.) / 1000.) * s,
            ..Default::default()
        };
        job.append(text, 0., format);
    };
    append(&e.text, &e.font, e.size, e.weight, color);
    for span in &e.spans {
        append(
            &span.text,
            span.font.as_deref().unwrap_or(&e.font),
            span.size.unwrap_or(e.size),
            span.weight.unwrap_or(e.weight),
            span.color.map_or(color, rgba),
        );
    }
    let galley = p.layout_job(job);
    let left = match e.text_align.as_str() {
        "Left" => rect.left(),
        "Right" => rect.right() - galley.size().x,
        _ => rect.center().x - galley.size().x * 0.5,
    };
    let top = match e.vertical_align {
        VerticalAlign::Top => rect.top(),
        VerticalAlign::Center => rect.center().y - galley.size().y * 0.5,
        VerticalAlign::Bottom => rect.bottom() - galley.size().y,
    };
    let pos = egui::pos2(left, top);
    let pos = pivot + Rot2::from_angle(e.rotation) * (pos - pivot);
    let mut painter = p.clone();
    if e.overflow != "Visible" {
        painter.set_clip_rect(rect.intersect(p.clip_rect()));
    }
    let shape = egui::epaint::TextShape::new(pos, galley, color).with_angle(e.rotation);
    if e.stroke_mode == StrokeMode::Pixels && e.stroke_width > 0. && e.kind == "TextSpace" {
        let width = s * e.stroke_width;
        let count = (width * 6.).clamp(8., 64.) as usize;
        for i in 0..count {
            let mut layer = shape.clone().with_override_text_color(rgba(e.stroke));
            layer.pos += Vec2::angled(i as f32 * std::f32::consts::TAU / count as f32) * width;
            painter.add(layer);
        }
    }
    if e.weight >= 600 {
        let mut bold = shape.clone();
        bold.pos.x += (e.weight as f32 - 400.) * s / 500.;
        painter.add(bold);
    }
    painter.add(shape);
}

#[test]
fn flex_respects_padding_grow_and_axis() {
    let e = Element {
        horizontal: true,
        gap: 10.,
        padding: [5.; 4],
        children: vec![
            Element {
                width: 20.,
                height: 20.,
                grow: 1.,
                ..Default::default()
            },
            Element {
                width: 40.,
                height: 20.,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let boxes = layout(&e, vec2(180., 40.));
    assert_eq!(boxes[0].unwrap().width(), 120.);
    assert_eq!(boxes[1].unwrap().left_top(), egui::pos2(135., 5.));
}
