use crate::geometry::MeshData;
use egui::{Color32, ColorImage, Vec2, vec2};
const W: usize = 160;
const H: usize = 100;

// Orthographic icon rasterization. Keep thumbnail memory independent of scene GPU buffers.
pub fn model(mesh: &MeshData) -> ColorImage {
    let mut image = ColorImage::filled([W, H], Color32::from_rgb(27, 39, 55));
    let mut depth = [f32::INFINITY; W * H];
    let rotation = [0.35, -0.5, 0.];
    let mut bounds = egui::Rect::NOTHING;
    let points = mesh
        .vertices
        .iter()
        .map(|v| {
            let [x, y, z] = crate::ui::rotate_euler(v.position, rotation);
            let p = egui::pos2(x, -y);
            bounds.extend_with(p);
            (p, z)
        })
        .collect::<Vec<_>>();
    let scale = (145. / bounds.width().max(0.00001)).min(90. / bounds.height().max(0.00001));
    let screen = |index: u32| {
        let (p, z) = points[index as usize];
        ((p - bounds.center()) * scale + vec2(80., 50.), z)
    };
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let [(a, z0), (b, z1), (c, z2)] = tri.map(screen);
        let ab = b - a;
        let ac = c - a;
        let area = cross(ab, ac);
        if area.abs() < 0.00001 {
            continue;
        }
        let min = a.min(b).min(c);
        let max = a.max(b).max(c);
        let dz = (z1 - z0) * scale;
        let ez = (z2 - z0) * scale;
        let nx = ab.y * ez - dz * ac.y;
        let ny = dz * ac.x - ab.x * ez;
        let l = ((-0.44 * nx - 0.7 * ny + 0.55 * area) * area.signum() / nx.hypot(ny).hypot(area))
            .max(0.);
        let color = Color32::from_rgb(
            (45. + 130. * l) as u8,
            (91. + 122. * l) as u8,
            (145. + 110. * l) as u8,
        );
        for y in min.y as usize..(max.y.ceil() as usize).min(H) {
            for x in min.x as usize..(max.x.ceil() as usize).min(W) {
                let p = vec2(x as f32 + 0.5, y as f32 + 0.5) - a;
                let u = cross(p, ac) / area;
                let v = cross(ab, p) / area;
                if u < 0. || v < 0. || u + v > 1. {
                    continue;
                }
                let z = z0 + u * (z1 - z0) + v * (z2 - z0);
                let i = y * W + x;
                if z < depth[i] {
                    depth[i] = z;
                    image.pixels_mut()[i] = color;
                }
            }
        }
    }
    image
}
