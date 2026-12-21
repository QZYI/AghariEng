use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Effect {
    #[default]
    None,
    Grayscale,
    Sepia,
    Invert,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum StrokeMode {
    #[default]
    Shape,
    Pixels,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum VerticalAlign {
    Top,
    #[default]
    Center,
    Bottom,
}

impl Element {
    pub(super) fn colorize(&self, c: Color32, blend: bool) -> Color32 {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        let [r, g, b] = [r, g, b].map(|x| x as f32 / 255.);
        let mut out = match self.effect {
            Effect::None => [r, g, b],
            Effect::Grayscale => [0.2126 * r + 0.7152 * g + 0.0722 * b; 3],
            Effect::Invert => [1. - r, 1. - g, 1. - b],
            Effect::Sepia => [
                0.393 * r + 0.769 * g + 0.189 * b,
                0.349 * r + 0.686 * g + 0.168 * b,
                0.272 * r + 0.534 * g + 0.131 * b,
            ],
        };
        if blend {
            for (dst, tint) in out.iter_mut().zip(self.tint) {
                let x = *dst;
                let y = tint as f32 / 255.;
                *dst = match self.blend.as_str() {
                    "Multiply" => x * y,
                    "Screen" => 1. - (1. - x) * (1. - y),
                    "Difference" => (x - y).abs(),
                    "Overlay" => {
                        if x < 0.5 {
                            2. * x * y
                        } else {
                            1. - 2. * (1. - x) * (1. - y)
                        }
                    }
                    _ => x,
                };
            }
        }
        let [r, g, b] = out.map(|x| (255. * x.clamp(0., 1.)).round() as u8);
        let c = Color32::from_rgba_unmultiplied(r, g, b, a);
        if blend && self.blend == "Add" {
            c.additive()
        } else {
            c
        }
    }
    pub(super) fn pixel_pen(&self) -> bool {
        self.stroke_mode == StrokeMode::Pixels
            && (self.kind == "TextSpace"
                || !self.image.is_empty()
                || self.children.iter().any(|e| e.kind == "ImageMask"))
    }
}

// Two chamfer sweeps compute distance to the opposite alpha class, including holes.
// Work in design space so zooming doesn't invalidate the cached stroke.
fn contour(
    img: &image::RgbaImage,
    size: [usize; 2],
    radius: f32,
    align: StrokeAlign,
) -> (egui::ColorImage, usize) {
    let pad = radius.ceil() as usize + 2;
    let [w, h] = size.map(|n| n + pad * 2);
    let mut inside = vec![false; w * h];
    for y in 0..size[1] {
        for x in 0..size[0] {
            inside[(y + pad) * w + x + pad] = img.get_pixel(
                (x * img.width() as usize / size[0]) as u32,
                (y * img.height() as usize / size[1]) as u32,
            )[3] >= 128;
        }
    }
    let mut dist = vec![f32::INFINITY; w * h];
    for reverse in [false, true] {
        for i in 0..w * h {
            let j = if reverse { w * h - 1 - i } else { i };
            if j < w || j >= w * (h - 1) || j % w == 0 || j % w == w - 1 {
                continue;
            }
            for offset in [1, w - 1, w, w + 1] {
                let neighbor = if reverse { j + offset } else { j - offset };
                let d = if offset == 1 || offset == w {
                    1.
                } else {
                    std::f32::consts::SQRT_2
                };
                dist[j] = dist[j].min(if inside[j] == inside[neighbor] {
                    dist[neighbor] + d
                } else {
                    0.5 * d
                });
            }
        }
    }
    let pixels = dist
        .iter()
        .zip(inside)
        .map(|(&d, inward)| {
            let width = match align {
                StrokeAlign::Center => radius * 0.5,
                StrokeAlign::Inner if inward => radius,
                StrokeAlign::Outer if !inward => radius,
                _ => 0.,
            };
            Color32::from_white_alpha(((width + 0.5 - d).clamp(0., 1.) * 255.) as u8)
        })
        .collect();
    (egui::ColorImage::new([w, h], pixels), pad)
}
impl Images {
    pub(super) fn styled(&mut self, ui: &Ui, key: &str, e: &Element) -> egui::TextureId {
        let entry = self.cache.get_mut(key).unwrap();
        if e.effect == Effect::None && matches!(e.blend.as_str(), "Normal" | "Add") {
            return entry.tex.id();
        }
        let signature = (e.effect, e.blend.clone(), e.tint);
        if entry.filtered.as_ref().is_none_or(|(s, _)| *s != signature) {
            let source = entry.source.as_ref().unwrap();
            let mut data = egui::ColorImage::from_rgba_unmultiplied(
                [source.width() as usize, source.height() as usize],
                source.as_raw(),
            );
            for c in data.pixels_mut() {
                *c = e.colorize(*c, true);
            }
            entry.filtered = Some((
                signature,
                ui.ctx()
                    .load_texture("filtered image", data, Default::default()),
            ));
        }
        entry.filtered.as_ref().unwrap().1.id()
    }
    pub(super) fn pixel_outline(
        &mut self,
        p: &egui::Painter,
        key: &str,
        e: &Element,
        rect: Rect,
        pivot: Pos2,
        s: f32,
    ) {
        if e.stroke_width <= 0. {
            return;
        }
        let entry = self.cache.get_mut(key).unwrap();
        let dim = rect.size() / s;
        let factor = (1024. / (dim.max_elem() + 2. * e.stroke_width)).min(2.);
        let size = [dim.x, dim.y].map(|x| (x * factor).round().max(1.) as usize);
        let radius = e.stroke_width * factor;
        let signature = (size, radius, e.stroke_align);
        if entry.mask.as_ref().is_none_or(|(k, _, _)| *k != signature) {
            let (image, pad) =
                contour(entry.source.as_ref().unwrap(), size, radius, e.stroke_align);
            entry.mask = Some((
                signature,
                p.ctx()
                    .load_texture("pixel outline", image, Default::default()),
                pad,
            ));
        }
        let (_, tex, pad) = entry.mask.as_ref().unwrap();
        let mut mesh = egui::Mesh::with_texture(tex.id());
        mesh.add_rect_with_uv(
            rect.expand(*pad as f32 * s / factor),
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
            rgba(e.stroke),
        );
        mesh.rotate(egui::emath::Rot2::from_angle(e.rotation), pivot);
        p.add(mesh);
    }
}
#[test]
fn pixel_stroke_follows_alpha_not_quad() {
    let mut im = image::RgbaImage::new(5, 5);
    im.put_pixel(2, 2, image::Rgba([255; 4]));
    let (mask, pad) = contour(&im, [5, 5], 1., StrokeAlign::Outer);
    assert_eq!(mask[(pad + 2, pad + 2)].a(), 0);
    assert_eq!(mask[(pad + 2, pad + 1)].a(), 255);
    assert_eq!(mask[(pad, pad)].a(), 0);
}
