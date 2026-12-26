use super::*;
use egui::{Pos2, emath::Rot2};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::{simplify::SimplifyShape, single::SingleFloatOverlay},
};
type Shapes = Vec<Vec<Vec<[f32; 2]>>>;
pub type Regions = Vec<Vec<Vec<Pos2>>>;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Tool {
    #[default]
    Move,
    Points,
    Bend,
    Pencil,
    Rectangle,
    Oval,
    Text,
}

pub fn preset(e: &mut Element, name: &str) {
    e.handles.clear();
    e.contours.clear();
    e.points = match name {
        "Oval" | "Ring" => {
            let k = 0.2761424;
            e.handles = vec![
                [[-k, 0.], [k, 0.]],
                [[0., -k], [0., k]],
                [[k, 0.], [-k, 0.]],
                [[0., k], [0., -k]],
            ];
            if name == "Ring" {
                e.contours.push(
                    (0..48)
                        .map(|i| {
                            (Vec2::splat(0.5)
                                + Vec2::angled(i as f32 * std::f32::consts::TAU / 48.) * 0.32)
                                .into()
                        })
                        .collect(),
                );
            }
            vec![[0.5, 0.], [1., 0.5], [0.5, 1.], [0., 0.5]]
        }
        "Star" => (0..10)
            .map(|i| {
                (Vec2::splat(0.5)
                    + Vec2::angled(std::f32::consts::TAU * (i as f32 / 10. - 0.25))
                        * if i % 2 == 0 { 0.5 } else { 0.22 })
                .into()
            })
            .collect(),
        _ => vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
    };
}
fn distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    p.distance(a + d * ((p - a).dot(d) / d.length_sq().max(1e-8)).clamp(0., 1.))
}
pub fn hit(rings: &[&[Pos2]], p: Pos2, padding: f32) -> bool {
    let mut inside = false;
    for ring in rings {
        let Some(mut a) = ring.last().copied() else {
            continue;
        };
        for &b in *ring {
            if distance(p, a, b) <= padding {
                return true;
            }
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
            a = b;
        }
    }
    inside
}
// Iterative Douglas-Peucker on a closed loop, split at the farthest anchor.
pub fn simplify(points: &[Pos2], tolerance: f32) -> Vec<Pos2> {
    if points.len() < 4 {
        return points.to_vec();
    }
    let n = points.len();
    let far = (1..n)
        .max_by(|&a, &b| {
            points[a]
                .distance_sq(points[0])
                .total_cmp(&points[b].distance_sq(points[0]))
        })
        .unwrap();
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    let mut stack = vec![(0, far), (far, n)];
    while let Some((a, b)) = stack.pop() {
        if let Some((i, d)) = (a + 1..b)
            .map(|i| (i, distance(points[i], points[a], points[b % n])))
            .max_by(|x, y| x.1.total_cmp(&y.1))
            && d > tolerance
        {
            keep[i] = true;
            stack.extend([(a, i), (i, b)]);
        }
    }
    let out = points
        .iter()
        .zip(keep)
        .filter_map(|(&p, k)| k.then_some(p))
        .collect::<Vec<_>>();
    if out.len() < 3 { points.to_vec() } else { out }
}

fn cubic(e: &Element, i: usize) -> [Pos2; 4] {
    let j = (i + 1) % e.points.len();
    let a = Pos2::from(e.points[i]);
    let b = Pos2::from(e.points[j]);
    let arm = |k: usize, n: usize| e.handles.get(k).map_or(Vec2::ZERO, |h| Vec2::from(h[n]));
    [a, a + arm(i, 1), b + arm(j, 0), b]
}
fn sample([a, b, c, d]: [Pos2; 4], t: f32) -> Pos2 {
    let ab = a.lerp(b, t);
    let bc = b.lerp(c, t);
    let cd = c.lerp(d, t);
    ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
}
fn steps([a, b, c, d]: [Pos2; 4], size: Vec2) -> usize {
    if a == b && c == d {
        return 1;
    }
    let curvature = (((a - b) + (c - b)) * size)
        .length()
        .max((((b - c) + (d - c)) * size).length());
    (curvature.sqrt() * 1.8).ceil().clamp(4., 96.) as usize
}
pub fn path(e: &Element, r: Rect) -> Vec<Pos2> {
    let mut pts = vec![];
    for i in 0..e.points.len() {
        let c = cubic(e, i);
        let n = steps(c, r.size());
        for j in 0..n {
            pts.push(r.min + sample(c, j as f32 / n as f32).to_vec2() * r.size());
        }
    }
    pts
}
pub fn split(e: &mut Element, i: usize, t: f32) {
    let j = (i + 1) % e.points.len();
    let [a, b, c, d] = cubic(e, i);
    let ab = a.lerp(b, t);
    let bc = b.lerp(c, t);
    let cd = c.lerp(d, t);
    let left = ab.lerp(bc, t);
    let right = bc.lerp(cd, t);
    let p = left.lerp(right, t);
    e.handles.resize(e.points.len(), Default::default());
    e.handles[i][1] = (ab - a).into();
    e.handles[j][0] = (cd - d).into();
    let straight = a == b && c == d;
    e.handles.insert(
        i + 1,
        if straight {
            Default::default()
        } else {
            [(left - p).into(), (right - p).into()]
        },
    );
    e.points.insert(
        i + 1,
        if straight {
            a.lerp(d, t).into()
        } else {
            p.into()
        },
    );
}
pub fn edit(
    ui: &Ui,
    id: egui::Id,
    e: &mut Element,
    r: Rect,
    pivot: Pos2,
    painter: &egui::Painter,
    tool: Tool,
) -> bool {
    let rot = Rot2::from_angle(e.rotation);
    let screen = |p: Pos2| pivot + rot * (r.min + r.size() * p.to_vec2() - pivot);
    let size = r.size().max(Vec2::splat(0.001));
    let local = |v: Vec2| rot.inverse() * v / size;
    let (click, pointer, alt) = ui.input(|i| {
        (
            i.pointer.button_clicked(egui::PointerButton::Primary),
            i.pointer.interact_pos(),
            i.modifiers.alt,
        )
    });
    if tool == Tool::Points
        && e.points.len() + e.contours.iter().map(Vec::len).sum::<usize>() < 4096
        && let Some(p) = pointer.filter(|p| ui.clip_rect().contains(*p))
    {
        let mut nearest = (8., 0, 0.);
        let at_anchor = e.points.iter().any(|&a| screen(a.into()).distance(p) <= 6.);
        for i in 0..e.points.len() {
            let c = cubic(e, i);
            let n = steps(c, size);
            let mut a = screen(c[0]);
            for k in 1..=n {
                let b = screen(sample(c, k as f32 / n as f32));
                let v = b - a;
                let u = ((p - a).dot(v) / v.length_sq().max(0.0001)).clamp(0., 1.);
                let dist = p.distance(a + v * u);
                if dist < nearest.0 {
                    nearest = (dist, i, (k as f32 - 1. + u) / n as f32);
                }
                a = b;
            }
        }
        if !at_anchor && nearest.0 < 8. && (0.001..0.999).contains(&nearest.2) {
            painter.circle_stroke(p, 5., (1.5, crate::icons::TEAL));
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if click {
                split(e, nearest.1, nearest.2);
                return true;
            }
        }
    }
    let mut changed = false;
    for i in 0..e.points.len() {
        let anchor = screen(e.points[i].into());
        let dot = ui
            .interact(
                Rect::from_center_size(anchor, Vec2::splat(12.)),
                id.with(("anchor", i)),
                egui::Sense::click_and_drag(),
            )
            .on_hover_text("Drag to move · Alt-drag for tangents · Double-click to straighten");
        if dot.double_clicked()
            && let Some(h) = e.handles.get_mut(i)
        {
            *h = Default::default();
            changed = true;
        }
        if dot.dragged() {
            if (tool == Tool::Bend || alt)
                && let Some(p) = pointer
            {
                let d = local(p - anchor);
                e.handles.resize(e.points.len(), Default::default());
                e.handles[i] = [(-d).into(), d.into()];
            } else {
                e.points[i] = (Vec2::from(e.points[i]) + local(dot.drag_delta())).into();
            }
            changed = true;
        }
        let blue = crate::icons::BLUE;
        if let Some(h) = e.handles.get_mut(i) {
            for side in 0..2 {
                let arm = Vec2::from(h[side]);
                if arm == Vec2::ZERO {
                    continue;
                }
                let p = anchor + rot * (arm * r.size());
                painter.line_segment([anchor, p], (1., blue));
                let drag = ui
                    .interact(
                        Rect::from_center_size(p, Vec2::splat(12.)),
                        id.with(("tangent", i, side)),
                        egui::Sense::drag(),
                    )
                    .on_hover_text("Drag tangent · Alt breaks symmetry");
                painter.rect_filled(Rect::from_center_size(p, Vec2::splat(7.)), 1., blue);
                if drag.dragged() {
                    let d = arm + local(drag.drag_delta());
                    h[side] = d.into();
                    if !alt {
                        h[1 - side] = (-d).into();
                    }
                    changed = true;
                }
            }
        }
        painter.circle(
            anchor,
            4.5,
            if tool == Tool::Bend || alt {
                crate::icons::GOLD
            } else {
                crate::icons::TEAL
            },
            (1., Color32::BLACK),
        );
    }
    changed
}
pub fn operand(e: &Element) -> bool {
    matches!(
        e.kind.as_str(),
        "BoxShape" | "Ellipse" | "Star" | "VectorShape" | "BooleanGroup"
    )
}
fn shape(e: &Element) -> Shapes {
    let size = vec2(e.width, e.height);
    let r = Rect::from_min_size(Pos2::ZERO, size);
    let circle =
        |i: usize, n: usize| Vec2::angled(std::f32::consts::TAU * (i as f32 / n as f32 - 0.25));
    let mut regions = match e.kind.as_str() {
        "BooleanGroup" => group(e),
        "Star" => vec![vec![
            (0..10)
                .map(|i| {
                    (r.center() + circle(i, 10) * size * if i % 2 == 0 { 0.5 } else { 0.23 }).into()
                })
                .collect(),
        ]],
        "Ellipse" | "EllipseMask" => {
            let n = (4. * size.max_elem().sqrt()).ceil().clamp(32., 256.) as usize;
            vec![vec![
                (0..n)
                    .map(|i| (r.center() + circle(i, n) * size * 0.5).into())
                    .collect(),
            ]]
        }
        "VectorShape" | "VectorMask" => {
            let mut paths = vec![
                path(e, r)
                    .into_iter()
                    .map(<[f32; 2]>::from)
                    .collect::<Vec<_>>(),
            ];
            paths.extend(e.contours.iter().map(|ring| {
                ring.iter()
                    .map(|&p| (Vec2::from(p) * size).into())
                    .collect()
            }));
            paths.simplify_shape(FillRule::EvenOdd)
        }
        _ => vec![vec![
            corners(r, e.radius, 1.)
                .into_iter()
                .map(Into::into)
                .collect(),
        ]],
    };
    let pivot = Vec2::from(e.pivot) * size;
    for p in regions.iter_mut().flatten().flatten() {
        *p = (vec2(e.x, e.y)
            + pivot
            + Rot2::from_angle(e.rotation) * ((Vec2::from(*p) - pivot) * Vec2::from(e.scale)))
        .into();
    }
    regions
}
fn group(e: &Element) -> Shapes {
    let mut children = e
        .children
        .iter()
        .filter(|c| c.visible && operand(c))
        .map(shape);
    let Some(mut out) = children.next() else {
        return vec![];
    };
    for b in children {
        let rule = match e.operation.as_str() {
            "Subtract" => OverlayRule::Difference,
            "Intersect" => OverlayRule::Intersect,
            _ => OverlayRule::Union,
        };
        out = out.overlay(&b, rule, FillRule::EvenOdd);
    }
    out
}
pub fn flatten(e: &mut Element) -> bool {
    let mut rings = group(e)
        .into_iter()
        .flatten()
        .map(|ring| {
            ring.into_iter()
                .map(|[x, y]| [x / e.width, y / e.height])
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    if rings.is_empty() || rings.iter().map(Vec::len).sum::<usize>() > 4096 {
        return false;
    }
    e.points = rings.remove(0);
    e.contours = rings;
    e.handles.clear();
    e.kind = "VectorShape".into();
    e.children.retain(|c| !operand(c));
    true
}
pub fn regions(e: &Element, r: Rect, pivot: Pos2, base: &[Pos2]) -> Option<Regions> {
    let mut masks = e
        .children
        .iter()
        .filter(|c| c.visible && matches!(c.kind.as_str(), "EllipseMask" | "VectorMask"))
        .peekable();
    if e.kind != "BooleanGroup" && e.contours.is_empty() && masks.peek().is_none() {
        return None;
    }
    let size = vec2(e.width, e.height);
    let mut out = if e.kind == "BooleanGroup" {
        group(e)
    } else {
        let mut paths = vec![
            base.iter()
                .map(|&p| ((p - r.min) / r.size().max(Vec2::splat(0.001)) * size).into())
                .collect::<Vec<[f32; 2]>>(),
        ];
        paths.extend(e.contours.iter().map(|ring| {
            ring.iter()
                .map(|&p| (Vec2::from(p) * size).into())
                .collect()
        }));
        paths.simplify_shape(FillRule::EvenOdd)
    };
    for mask in masks {
        out = out.overlay(
            &shape(mask),
            if mask.inverse {
                OverlayRule::Difference
            } else {
                OverlayRule::Intersect
            },
            FillRule::EvenOdd,
        );
    }
    let rot = Rot2::from_angle(e.rotation);
    Some(
        out.into_iter()
            .map(|island| {
                island
                    .into_iter()
                    .map(|ring| {
                        ring.into_iter()
                            .map(|p| {
                                pivot + rot * (r.min + Vec2::from(p) / size * r.size() - pivot)
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect(),
    )
}
pub fn triangles(regions: &Regions) -> (Vec<Pos2>, Vec<u32>) {
    let mut pts = Vec::new();
    let mut ids = Vec::new();
    for island in regions {
        let start = pts.len();
        let mut holes = vec![];
        for ring in island {
            if pts.len() != start {
                holes.push(pts.len() - start);
            }
            pts.extend_from_slice(ring);
        }
        let xy = pts[start..]
            .iter()
            .flat_map(|p| [p.x as f64, p.y as f64])
            .collect::<Vec<_>>();
        if let Ok(tris) = earcutr::earcut(&xy, &holes, 2) {
            ids.extend(tris.into_iter().map(|i| (start + i) as u32));
        }
    }
    (pts, ids)
}
#[test]
fn hit_respects_holes_and_overshoot() {
    let mut e = Element::default();
    preset(&mut e, "Ring");
    let r = Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.));
    let shape = regions(&e, r, r.center(), &path(&e, r)).unwrap();
    let rings = shape
        .iter()
        .flatten()
        .map(Vec::as_slice)
        .collect::<Vec<_>>();
    assert!(!hit(&rings, r.center(), 0.));
    assert!(hit(&rings, egui::pos2(5., 50.), 0.));
    preset(&mut e, "Rectangle");
    e.handles.resize(4, Default::default());
    e.handles[0][1] = [0., -1.];
    e.handles[1][0] = [0., -1.];
    assert!(hit(&[&path(&e, r)], egui::pos2(50., -50.), 0.));
    let line = [
        r.left_top(),
        r.center_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ];
    assert_eq!(simplify(&line, 1.).len(), 4);
}
#[test]
fn split_preserves_cubic() {
    let mut e = Element::default();
    e.handles.resize(e.points.len(), Default::default());
    e.handles[0][1] = [0.1, 0.8];
    let c = cubic(&e, 0);
    split(&mut e, 0, 0.4);
    for j in 0..=20 {
        let t = j as f32 / 20.;
        let (i, u) = if t < 0.4 {
            (0, t / 0.4)
        } else {
            (1, (t - 0.4) / 0.6)
        };
        assert!(sample(c, t).distance(sample(cubic(&e, i), u)) < 1e-5);
    }
}
#[test]
fn cutout_survives_flatten() {
    let mut e = Element {
        kind: "BooleanGroup".into(),
        operation: "Subtract".into(),
        children: vec![
            Element::default(),
            Element {
                x: 10.,
                y: 10.,
                width: 20.,
                height: 20.,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    assert!(flatten(&mut e));
    assert_eq!(e.contours.len(), 1);
    assert!(e.children.is_empty());
    let r = Rect::from_min_size(Pos2::ZERO, vec2(e.width, e.height));
    let islands = regions(&e, r, r.center(), &path(&e, r)).unwrap();
    assert_eq!(triangles(&islands).1.len(), 24);
}
