use crate::{
    assets::{AssetManager, decode_image},
    node_image::Program,
};
use anyhow::{Result, ensure};
use egui::{Color32, FontFamily, FontId, Pos2, Rect, Stroke, TextureHandle, Ui, Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
mod design;
mod effects;
pub mod vector;
pub(crate) use design::*;
pub use effects::*;

pub const FONTS: [&str; 16] = [
    "Inter",
    "IBM Plex Mono",
    "Source Serif 4",
    "Golos Text",
    "Roboto",
    "Google Sans",
    "Arimo",
    "Black Ops One",
    "Oswald",
    "Archivo Black",
    "JetBrains Mono",
    "Lora",
    "Outfit",
    "Merriweather",
    "Geist",
    "Fraunces",
];
pub fn fonts(ctx: &egui::Context, custom: Vec<(String, Vec<u8>)>) {
    let mut defs = egui::FontDefinitions::default();
    let files: [&[u8]; 16] = [
        include_bytes!("fonts/inter.ttf"),
        include_bytes!("fonts/ibm-plex-mono.ttf"),
        include_bytes!("fonts/source-serif-4.ttf"),
        include_bytes!("fonts/golos-text.ttf"),
        include_bytes!("fonts/roboto.ttf"),
        include_bytes!("fonts/google-sans.ttf"),
        include_bytes!("fonts/arimo.ttf"),
        include_bytes!("fonts/black-ops-one.ttf"),
        include_bytes!("fonts/oswald.ttf"),
        include_bytes!("fonts/archivo-black.ttf"),
        include_bytes!("fonts/jetbrains-mono.ttf"),
        include_bytes!("fonts/lora.ttf"),
        include_bytes!("fonts/outfit.ttf"),
        include_bytes!("fonts/merriweather.ttf"),
        include_bytes!("fonts/geist.ttf"),
        include_bytes!("fonts/fraunces.ttf"),
    ];
    for (name, file) in FONTS.into_iter().zip(files) {
        defs.font_data
            .insert(name.into(), egui::FontData::from_static(file).into());
        let mut list = defs.families[&FontFamily::Proportional].clone();
        list.insert(0, name.into());
        defs.families.insert(FontFamily::Name(name.into()), list);
    }
    defs.families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, FONTS[0].into());
    defs.families
        .get_mut(&FontFamily::Monospace)
        .unwrap()
        .insert(0, FONTS[1].into());
    let mut keys = vec![];
    for (name, file) in custom {
        defs.font_data
            .insert(name.clone(), egui::FontData::from_owned(file).into());
        let mut list = defs.families[&FontFamily::Proportional].clone();
        list.insert(0, name.clone());
        defs.families
            .insert(FontFamily::Name(name.clone().into()), list);
        keys.push(name);
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("font-keys"), keys));
    ctx.set_fonts(defs);
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Canvas {
    pub width: f32,
    pub height: f32,
    pub children: Vec<Element>,
}
impl Default for Canvas {
    fn default() -> Self {
        Self {
            width: 960.,
            height: 540.,
            children: vec![],
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Element {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub handles: Vec<[[f32; 2]; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contours: Vec<Vec<[f32; 2]>>,
    pub inverse: bool,
    pub operation: String,
    pub effect: Effect,
    pub tint: [u8; 3],
    #[serde(rename = "verticalAlign")]
    pub vertical_align: VerticalAlign,
    #[serde(rename = "strokeMode")]
    pub stroke_mode: StrokeMode,
    pub animation: Option<Box<crate::motion::Clip>>,
    #[serde(rename = "visible")]
    pub visible: bool,
    #[serde(rename = "locked")]
    pub locked: bool,
    #[serde(rename = "disabled")]
    pub disabled: bool,
    #[serde(rename = "hitTest")]
    pub hit_test: bool,
    #[serde(rename = "clip")]
    pub clip: bool,
    #[serde(rename = "zIndex")]
    pub z_index: i32,
    #[serde(rename = "tabIndex")]
    pub tab_index: i32,
    #[serde(rename = "anchor")]
    pub anchor: [f32; 2],
    #[serde(rename = "stretch")]
    pub stretch: [bool; 2],
    #[serde(rename = "pivot")]
    pub pivot: [f32; 2],
    #[serde(rename = "rotation")]
    pub rotation: f32,
    #[serde(rename = "scale")]
    pub scale: [f32; 2],
    #[serde(rename = "wrap")]
    pub wrap: bool,
    #[serde(rename = "padding")]
    pub padding: [f32; 4],
    #[serde(rename = "align")]
    pub align: String,
    #[serde(rename = "justify")]
    pub justify: String,
    #[serde(rename = "grow")]
    pub grow: f32,
    #[serde(rename = "shrink")]
    pub shrink: f32,
    #[serde(rename = "minSize")]
    pub min_size: [f32; 2],
    #[serde(rename = "maxSize")]
    pub max_size: [f32; 2],
    #[serde(rename = "radius")]
    pub radius: [f32; 4],
    #[serde(rename = "opacity")]
    pub opacity: f32,
    #[serde(rename = "blend")]
    pub blend: String,
    #[serde(rename = "fills")]
    pub fills: Vec<Fill>,
    #[serde(rename = "strokes")]
    pub strokes: Vec<Pen>,
    #[serde(rename = "shadows")]
    pub shadows: Vec<Shadow>,
    #[serde(rename = "blur")]
    pub blur: f32,
    #[serde(rename = "weight")]
    pub weight: u16,
    #[serde(rename = "lineHeight")]
    pub line_height: f32,
    #[serde(rename = "letterSpacing")]
    pub letter_spacing: f32,
    #[serde(rename = "textAlign")]
    pub text_align: String,
    #[serde(rename = "textWrap")]
    pub text_wrap: bool,
    #[serde(rename = "overflow")]
    pub overflow: String,
    #[serde(rename = "spans")]
    pub spans: Vec<Span>,
    #[serde(rename = "cursor")]
    pub cursor: String,
    #[serde(rename = "hoverColor")]
    pub hover_color: Option<[u8; 4]>,
    #[serde(rename = "pressedColor")]
    pub pressed_color: Option<[u8; 4]>,
    #[serde(rename = "focusColor")]
    pub focus_color: Option<[u8; 4]>,
    #[serde(rename = "disabledColor")]
    pub disabled_color: Option<[u8; 4]>,
    #[serde(rename = "options")]
    pub options: Vec<String>,
    #[serde(rename = "placeholder")]
    pub placeholder: String,
    pub stroke: [u8; 4],
    #[serde(rename = "strokeWidth")]
    pub stroke_width: f32,
    #[serde(rename = "strokeAlign")]
    pub stroke_align: StrokeAlign,
    #[serde(rename = "miterLimit")]
    pub miter_limit: f32,
    pub id: String,
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub color: [u8; 4],
    pub text: String,
    pub font: String,
    pub size: f32,
    pub image: String,
    pub points: Vec<[f32; 2]>,
    pub horizontal: bool,
    pub gap: f32,
    pub value: f32,
    pub children: Vec<Element>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum StrokeAlign {
    Inner,
    #[default]
    Center,
    Outer,
}

// Offset each edge along the outward normal, independently of winding.
// Fade only the outside contour, never the interior triangulation edges.
fn fringe(
    painter: &egui::Painter,
    mesh: &mut egui::Mesh,
    path: &[Pos2],
    sample: impl Fn(Pos2) -> (Pos2, Color32),
) {
    let n = path.len();
    if n < 3 {
        return;
    }
    let area = (0..n)
        .map(|i| cross(path[i].to_vec2(), path[(i + 1) % n].to_vec2()))
        .sum::<f32>();
    let normal = |v: Vec2| vec2(v.y, -v.x).normalized() * area.signum();
    let base = mesh.vertices.len() as u32;
    for (i, &p) in path.iter().enumerate() {
        let a = normal(p - path[(i + n - 1) % n]);
        let b = normal(path[(i + 1) % n] - p);
        let d = (a + b) / (1. + a.dot(b)).max(0.25) / painter.ctx().pixels_per_point();
        let (uv, color) = sample(p);
        mesh.vertices
            .push(egui::epaint::Vertex { pos: p, uv, color });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p + d,
            uv,
            color: Color32::TRANSPARENT,
        });
        let k = base + 2 * i as u32;
        let j = base + 2 * ((i + 1) % n) as u32;
        mesh.indices.extend([k, k + 1, j, j, k + 1, j + 1]);
    }
}
// Intersect the two rails at each join, beveling long or reversing miters.
fn outline(
    painter: &egui::Painter,
    points: &[Pos2],
    stroke: Stroke,
    align: StrokeAlign,
    limit: f32,
) {
    if stroke.width <= 0. || points.len() < 3 {
        return;
    }
    let mut path = points.to_vec();
    path.dedup_by(|a, b| a.distance_sq(*b) < 1e-8);
    if path.len() > 1 && path[0].distance_sq(*path.last().unwrap()) < 1e-8 {
        path.pop();
    }
    let n = path.len();
    if n < 3 {
        return;
    }
    let area = (0..n)
        .map(|i| cross(path[i].to_vec2(), path[(i + 1) % n].to_vec2()))
        .sum::<f32>();
    if area.abs() < 1e-6 {
        return;
    }
    let offset = match align {
        StrokeAlign::Inner => -1.,
        StrokeAlign::Center => -0.5,
        StrokeAlign::Outer => 0.,
    };
    let mut mesh = egui::Mesh::default();
    let mut rail = |p: Pos2, normal: Vec2| {
        let aa = 0.5 / painter.ctx().pixels_per_point();
        let w = stroke.width;
        let inset = aa.min(w * 0.5);
        let color = stroke.color.gamma_multiply(inset / aa);
        for (d, c) in [
            (-aa, Color32::TRANSPARENT),
            (inset, color),
            (w - inset, color),
            (w + aa, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(p + normal * (offset * w + d), c);
        }
    };
    for i in 0..n {
        let p = path[i];
        let normal = |d: Vec2| vec2(d.y, -d.x).normalized() * area.signum();
        let a = normal(p - path[(i + n - 1) % n]);
        let b = normal(path[(i + 1) % n] - p);
        let join = (a + b) / (1. + a.dot(b)).max(1e-6);
        if a.dot(b) < -0.99999 || join.length_sq() > limit * limit {
            rail(p, a);
            rail(p, b);
        } else {
            rail(p, join);
        }
    }
    let len = mesh.vertices.len() as u32;
    for i in (0..len).step_by(4) {
        for k in i..i + 3 {
            let j = (k + 4) % len;
            mesh.indices.extend([k, k + 1, j, j, k + 1, j + 1]);
        }
    }
    painter.add(mesh);
}

const STORED_KINDS: [&str; 24] = [
    "BoxShape",
    "VectorShape",
    "ImageMask",
    "TextSpace",
    "Button",
    "UILayout",
    "ScrollableShape",
    "Ellipse",
    "Progress",
    "TextInput",
    "Slider",
    "Toggle",
    "Checkbox",
    "Dropdown",
    "HorizontalScroll",
    "Image",
    "Ring",
    "Divider",
    "Star",
    "BooleanGroup",
    "EllipseMask",
    "VectorMask",
    "SizeConstraint",
    "AspectConstraint",
];
pub const KINDS: [&str; 18] = [
    "VectorShape",
    "ImageMask",
    "TextSpace",
    "Button",
    "UILayout",
    "ScrollableShape",
    "Progress",
    "TextInput",
    "Slider",
    "Toggle",
    "Checkbox",
    "Dropdown",
    "HorizontalScroll",
    "Divider",
    "BooleanGroup",
    "VectorMask",
    "SizeConstraint",
    "AspectConstraint",
];
impl Default for Element {
    fn default() -> Self {
        Self {
            effect: Effect::None,
            handles: vec![],
            contours: vec![],
            inverse: false,
            operation: "Union".into(),
            tint: [128, 200, 225],
            vertical_align: VerticalAlign::Center,
            stroke_mode: StrokeMode::Shape,
            animation: None,
            visible: true,
            locked: false,
            disabled: false,
            hit_test: false,
            clip: false,
            z_index: 0,
            tab_index: 0,
            anchor: [0.; 2],
            stretch: [false; 2],
            pivot: [0.5; 2],
            rotation: 0.,
            scale: [1.; 2],
            wrap: false,
            padding: [0.; 4],
            align: "Start".into(),
            justify: "Start".into(),
            grow: 0.,
            shrink: 0.,
            min_size: [0.; 2],
            max_size: [32768.; 2],
            radius: [0.; 4],
            opacity: 1.,
            blend: "Normal".into(),
            fills: vec![],
            strokes: vec![],
            shadows: vec![],
            blur: 0.,
            weight: 400,
            line_height: 0.,
            letter_spacing: 0.,
            text_align: "Center".into(),
            text_wrap: false,
            overflow: "Visible".into(),
            spans: vec![],
            cursor: "Pointer".into(),
            hover_color: None,
            pressed_color: None,
            focus_color: None,
            disabled_color: None,
            options: vec![],
            placeholder: String::new(),
            stroke: [255; 4],
            stroke_width: 0.,
            stroke_align: Default::default(),
            miter_limit: 4.,
            id: String::new(),
            kind: "VectorShape".into(),
            x: 0.,
            y: 0.,
            width: 180.,
            height: 64.,
            color: [47, 117, 220, 255],
            text: String::new(),
            font: FONTS[0].into(),
            size: 22.,
            image: String::new(),
            points: vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
            horizontal: false,
            gap: 10.,
            value: 0.6,
            children: vec![],
        }
    }
}
impl Canvas {
    pub fn validate(&self) -> Result<()> {
        fn visit(children: &[Element], ids: &mut std::collections::HashSet<String>) -> Result<()> {
            for e in children {
                if let Some(c) = &e.animation {
                    c.validate(&crate::motion::HUD)?;
                }
                ensure!(
                    STORED_KINDS.contains(&e.kind.as_str()),
                    "Unknown UI element {}",
                    e.kind
                );
                ensure!(
                    e.id.is_empty() || ids.insert(e.id.clone()),
                    "Duplicate element ID {}",
                    e.id
                );
                ensure!(
                    [e.width, e.height, e.size]
                        .iter()
                        .all(|v| v.is_finite() && *v > 0. && *v <= 32768.)
                        && (0.0..=1.).contains(&e.opacity)
                        && e.blur.is_finite()
                        && e.blur >= 0.
                        && e.min_size
                            .iter()
                            .zip(e.max_size)
                            .all(|(&lo, hi)| lo >= 0. && hi >= lo && hi <= 32768.)
                        && e.scale.iter().all(|v| (0.001..=100.).contains(v))
                        && e.fills.len() <= 16
                        && e.strokes.len() <= 16
                        && e.shadows.len() <= 16
                        && e.strokes.iter().all(|p| (0.0..=1024.).contains(&p.width))
                        && e.points.len() + e.contours.iter().map(Vec::len).sum::<usize>() <= 4096
                        && e.contours
                            .iter()
                            .all(|ring| ring.len() >= 3
                                && ring.iter().flatten().all(|v| v.is_finite()))
                        && (e.handles.is_empty() || e.handles.len() == e.points.len())
                        && e.handles.iter().flatten().flatten().all(|v| v.is_finite())
                        && matches!(e.operation.as_str(), "Union" | "Intersect" | "Subtract")
                        && (0.0..=1024.).contains(&e.stroke_width)
                        && (1.0..=32.).contains(&e.miter_limit)
                        && e.points.iter().flatten().all(|v| v.is_finite()),
                    "Invalid element dimensions or polygon"
                );
                ensure!(
                    !matches!(e.kind.as_str(), "VectorShape" | "VectorMask") || e.points.len() >= 3,
                    "VectorShape needs three points"
                );
                visit(&e.children, ids)?;
            }
            Ok(())
        }
        ensure!(
            [self.width, self.height]
                .iter()
                .all(|v| v.is_finite() && *v >= 1. && *v <= 32768.),
            "Invalid canvas dimensions"
        );
        visit(&self.children, &mut Default::default())
    }
    pub fn at(&mut self, path: &[usize]) -> Option<&mut Element> {
        let (first, rest) = path.split_first()?;
        let mut element = self.children.get_mut(*first)?;
        for index in rest {
            element = element.children.get_mut(*index)?;
        }
        Some(element)
    }
    pub fn list(&mut self, path: &[usize]) -> Option<&mut Vec<Element>> {
        if path.is_empty() {
            Some(&mut self.children)
        } else {
            Some(&mut self.at(path)?.children)
        }
    }
}
type Filter = ((Effect, String, [u8; 3]), TextureHandle);
type Mask = (([usize; 2], f32, StrokeAlign), TextureHandle, usize);
struct Cached {
    source: Option<image::RgbaImage>,
    filtered: Option<Filter>,
    mask: Option<Mask>,
    tex: TextureHandle,
    program: Option<std::sync::Arc<Program>>,
    pending: Option<std::sync::mpsc::Receiver<image::RgbaImage>>,
    last: f64,
}
#[derive(Default)]
pub struct Images {
    cache: HashMap<String, Cached>,
    worker: Option<std::sync::mpsc::SyncSender<RenderJob>>,
}
struct RenderJob {
    program: std::sync::Arc<Program>,
    time: f32,
    size: u32,
    reply: std::sync::mpsc::Sender<image::RgbaImage>,
}
impl Images {
    pub fn cached(&self, key: &str) -> Option<TextureHandle> {
        self.cache.get(key).map(|t| t.tex.clone())
    }
    pub fn get(&mut self, ui: &Ui, assets: &AssetManager, key: &str) -> Result<egui::TextureId> {
        self.image(ui, assets, key, None)
    }
    // Asset tiles use their own Images cache. Never reduce a canvas texture to thumbnail size.
    pub fn thumbnail(
        &mut self,
        ui: &Ui,
        assets: &AssetManager,
        key: &str,
    ) -> Result<egui::TextureId> {
        self.image(ui, assets, key, Some(128))
    }
    fn image(
        &mut self,
        ui: &Ui,
        assets: &AssetManager,
        key: &str,
        limit: Option<u32>,
    ) -> Result<egui::TextureId> {
        let size = |n: u32| limit.map_or(n, |px| px.min(n));
        let t = ui.input(|i| i.time);
        let data = |img: &image::RgbaImage| {
            egui::ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            )
        };
        if !self.cache.contains_key(key) {
            let mut program = None;
            let img = if key.ends_with(".ahimage") {
                let p = assets.graph(key)?.compile(assets)?;
                let img = p.render(t as f32, size(p.size));
                if p.animated {
                    program = Some(std::sync::Arc::new(p))
                }
                img
            } else {
                let img = decode_image(&assets.resolve(key)?)?;
                if let Some(px) = limit
                    && img.width().max(img.height()) > px
                {
                    image::imageops::thumbnail(&img, px, px)
                } else {
                    img
                }
            };
            self.cache.insert(
                key.into(),
                Cached {
                    tex: ui.ctx().load_texture(key, data(&img), Default::default()),
                    source: limit.is_none().then_some(img),
                    filtered: None,
                    mask: None,
                    program,
                    pending: None,
                    last: t,
                },
            );
        }
        let cached = self.cache.get_mut(key).unwrap();
        if let Some(p) = &cached.program {
            use std::sync::mpsc;
            if let Some(rx) = &cached.pending {
                match rx.try_recv() {
                    Ok(img) => {
                        cached.tex.set(data(&img), Default::default());
                        cached.source = limit.is_none().then_some(img);
                        cached.filtered = None;
                        cached.mask = None;
                        cached.pending = None;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        anyhow::bail!("Animated image worker stopped")
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            if cached.pending.is_none()
                && t - cached.last >= if limit.is_some() { 0.1 } else { 1. / 30. }
            {
                if self.worker.is_none() {
                    let (tx, rx) = mpsc::sync_channel::<RenderJob>(8);
                    std::thread::Builder::new()
                        .name("Canvas images".into())
                        .spawn(move || {
                            for job in rx {
                                let _ = job.reply.send(job.program.render(job.time, job.size));
                            }
                        })?;
                    self.worker = Some(tx);
                }
                let (reply, rx) = mpsc::channel();
                let job = RenderJob {
                    program: p.clone(),
                    time: t as f32,
                    size: size(p.size),
                    reply,
                };
                match self.worker.as_ref().unwrap().try_send(job) {
                    Ok(()) => {
                        cached.pending = Some(rx);
                        cached.last = t;
                    }
                    Err(mpsc::TrySendError::Full(_)) => {}
                    Err(mpsc::TrySendError::Disconnected(_)) => {
                        anyhow::bail!("Animated image worker stopped")
                    }
                }
            }
        }
        Ok(cached.tex.id())
    }
}
fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

// Rasterize the actual contours into premultiplied RGBA before filtering.
// Include transparent padding so the blur extends on both sides of the edge.
struct BlurInput<'a> {
    rings: &'a [&'a [Pos2]],
    rect: Rect,
    pivot: Pos2,
    sigma: f32,
    fill: Color32,
    image: Option<&'a Cached>,
}
fn blurred(ui: &Ui, painter: &egui::Painter, id: egui::Id, e: &Element, input: BlurInput<'_>) {
    let BlurInput {
        rings,
        rect,
        pivot,
        sigma,
        fill,
        image,
    } = input;
    let mut bounds = Rect::NOTHING;
    for ring in rings {
        for &p in *ring {
            bounds.extend_with(p);
        }
    }
    if !bounds.is_positive() || !bounds.is_finite() {
        return;
    }
    let sigma = sigma.clamp(0.35, 512.);
    let bounds = bounds.expand((sigma * 3.).ceil() + 1.);
    let scale = (512. / bounds.size().max_elem()).min(8. / sigma).min(1.);
    let [w, h] = [bounds.width(), bounds.height()].map(|v| (v * scale).ceil().max(1.) as u32);
    let id = id.with("layer-blur");
    let sig = egui::Id::unique((
        w,
        h,
        sigma.to_bits(),
        fill.to_array(),
        format!("{:?}{:?}{:?}{:?}", e.fills, e.effect, e.blend, e.tint),
        e.rotation.to_bits(),
        e.image.as_str(),
        image.map(|v| (v.tex.id(), v.last.to_bits())),
        <[f32; 2]>::from(rect.min - bounds.min).map(f32::to_bits),
        <[f32; 2]>::from(rect.size()).map(f32::to_bits),
        rings
            .iter()
            .map(|r| {
                r.iter()
                    .map(|&p| <[f32; 2]>::from(p - bounds.min).map(|v| (v * 16.).round() as i32))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>(),
    ));
    let mut entry = ui.data(|d| d.get_temp::<(egui::Id, TextureHandle)>(id));
    if entry.as_ref().is_none_or(|(old, _)| *old != sig) {
        let mut pixels = image::RgbaImage::new(w, h);
        let mut cuts = Vec::new();
        let inv = egui::emath::Rot2::from_angle(-e.rotation);
        for y in 0..h {
            let sy = bounds.top() + (y as f32 + 0.5) / scale;
            cuts.clear();
            for ring in rings {
                let Some(mut a) = ring.last().copied() else {
                    continue;
                };
                for &b in *ring {
                    if (a.y > sy) != (b.y > sy) {
                        cuts.push(a.x + (sy - a.y) * (b.x - a.x) / (b.y - a.y));
                    }
                    a = b;
                }
            }
            cuts.sort_by(f32::total_cmp);
            for span in cuts.as_chunks::<2>().0 {
                let edge = |x: f32| (((x - bounds.left()) * scale).round() as u32).min(w);
                for x in edge(span[0])..edge(span[1]) {
                    let p = egui::pos2(bounds.left() + (x as f32 + 0.5) / scale, sy);
                    let uv = (pivot + inv * (p - pivot) - rect.min)
                        / rect.size().max(Vec2::splat(0.001));
                    let mut c = if let Some(source) = image.and_then(|v| v.source.as_ref()) {
                        let [r, g, b, a] = source
                            .get_pixel(
                                ((uv.x * source.width() as f32) as u32).min(source.width() - 1),
                                ((uv.y * source.height() as f32) as u32).min(source.height() - 1),
                            )
                            .0;
                        e.colorize(Color32::from_rgba_unmultiplied(r, g, b, a), true)
                    } else if e.fills.is_empty() {
                        fill
                    } else {
                        Color32::TRANSPARENT
                    };
                    for f in &e.fills {
                        let d = uv - Vec2::splat(0.5);
                        let axis = Vec2::angled(f.angle);
                        let t = if f.radial {
                            d.length() * 2.
                        } else {
                            0.5 + d.dot(axis) / (axis.x.abs() + axis.y.abs())
                        };
                        let top = e.colorize(
                            rgba(f.color)
                                .lerp_to_gamma(rgba(f.end.unwrap_or(f.color)), t.clamp(0., 1.)),
                            true,
                        );
                        let under = c.gamma_multiply(1. - top.a() as f32 / 255.);
                        let out = std::array::from_fn(|i| {
                            top.to_array()[i].saturating_add(under.to_array()[i])
                        });
                        let [r, g, b, a] = out;
                        c = Color32::from_rgba_premultiplied(r, g, b, a);
                    }
                    pixels.put_pixel(x, y, image::Rgba(c.to_array()));
                }
            }
        }
        let pixels = image::imageops::blur(&pixels, sigma * scale);
        let data =
            egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixels.as_raw());
        let tex = ui
            .ctx()
            .load_texture("Layer blur", data, Default::default());
        ui.data_mut(|d| d.insert_temp(id, (sig, tex.clone())));
        entry = Some((sig, tex));
    }
    painter.image(
        entry.unwrap().1.id(),
        bounds,
        Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
        Color32::WHITE,
    );
}

fn polygon(points: &[Pos2]) -> Vec<u32> {
    if points.len() == 4
        && (0..4).all(|i| {
            cross(
                points[(i + 1) % 4] - points[i],
                points[(i + 2) % 4] - points[(i + 1) % 4],
            ) > 0.
        })
    {
        return vec![0, 1, 2, 0, 2, 3];
    }
    let xy = points
        .iter()
        .flat_map(|p| [p.x as f64, p.y as f64])
        .collect::<Vec<_>>();
    earcutr::earcut(&xy, &[], 2)
        .expect("paired XY coordinates")
        .into_iter()
        .map(|v| v as u32)
        .collect()
}
pub struct View<'a> {
    pub images: &'a mut Images,
    pub assets: &'a AssetManager,
    pub editing: bool,
    pub tool: vector::Tool,
    pub selected: &'a mut Vec<usize>,
    pub click: Option<String>,
    pub changes: Vec<(String, serde_json::Value)>,
    pub changed: bool,
    pub moved: bool,
    pub bounds: HashMap<Vec<usize>, Rect>,
    pub frames: HashMap<Vec<usize>, Rect>,
    pub scale: f32,
}
fn constraints(e: &Element, extra: Vec2) -> Rect {
    let mut origin = vec2(e.x, e.y);
    let mut size = vec2(e.width, e.height);
    for axis in 0..2 {
        if e.stretch[axis] {
            size[axis] += extra[axis];
        } else {
            origin[axis] += extra[axis] * e.anchor[axis];
        }
        size[axis] = size[axis].clamp(
            e.min_size[axis].max(0.),
            e.max_size[axis].max(e.min_size[axis]).max(0.),
        );
    }
    Rect::from_min_size(origin.to_pos2(), size)
}
impl Element {
    fn interactive(&self) -> bool {
        self.hit_test
            || matches!(
                self.kind.as_str(),
                "TextInput" | "Slider" | "Toggle" | "Checkbox" | "Dropdown" | "Button"
            )
    }
}
impl View<'_> {
    pub fn paint(&mut self, ui: &mut Ui, area: Rect, canvas: &mut Canvas) -> Rect {
        self.scale = (area.width() / canvas.width)
            .min(area.height() / canvas.height)
            .max(0.001);
        let rect = Rect::from_center_size(
            area.center(),
            vec2(canvas.width, canvas.height) * self.scale,
        );
        if self.editing {
            ui.painter()
                .rect_filled(rect, 0., Color32::from_rgb(23, 51, 58));
        }
        let mut order = (0..canvas.children.len()).collect::<Vec<_>>();
        order.sort_by_key(|&i| canvas.children[i].z_index);
        let mut focusable = Vec::new();
        if !self.editing {
            fn visit(list: &[Element], path: &mut Vec<usize>, ids: &mut Vec<(i32, Vec<usize>)>) {
                for (i, e) in list.iter().enumerate() {
                    if !e.visible || e.disabled {
                        continue;
                    }
                    path.push(i);
                    if e.interactive() && e.tab_index >= 0 {
                        ids.push((e.tab_index, path.clone()));
                    }
                    visit(&e.children, path, ids);
                    path.pop();
                }
            }
            visit(&canvas.children, &mut vec![], &mut focusable);
            focusable.sort_by_key(|(index, _)| *index);
            let dir = ui.input_mut(|input| {
                let mut dir = 0;
                input.events.retain(|e| {
                    if let egui::Event::Key {
                        key: egui::Key::Tab,
                        pressed: true,
                        modifiers,
                        ..
                    } = e
                    {
                        dir = if modifiers.shift { -1 } else { 1 };
                        false
                    } else {
                        true
                    }
                });
                dir
            });
            if dir != 0 && !focusable.is_empty() {
                let ids = focusable
                    .iter()
                    .map(|(_, path)| ui.scope_id().with(path))
                    .collect::<Vec<_>>();
                ui.memory_mut(|m| {
                    let index = ids
                        .iter()
                        .position(|&id| m.has_focus(id))
                        .map_or(if dir > 0 { -1 } else { 0 }, |i| i as i32);
                    m.request_focus(ids[(index + dir).rem_euclid(ids.len() as i32) as usize]);
                });
            }
        }
        let extra = (area.size() - rect.size()) / self.scale;
        for i in order {
            let e = &mut canvas.children[i];
            let anchored = e.anchor != [0.; 2] || e.stretch != [false; 2];
            let origin = if anchored { area.min } else { rect.min };
            let target = if anchored {
                Some(constraints(e, extra))
            } else {
                None
            };
            self.element(
                ui,
                origin,
                ui.clip_rect().intersect(area),
                e,
                vec![i],
                target,
            );
        }
        if self.editing
            && ui.is_enabled()
            && let Some(&rect) = self.frames.get(self.selected)
            && let Some(e) = canvas.at(self.selected)
            && !e.locked
            && !matches!(e.kind.as_str(), "SizeConstraint" | "AspectConstraint")
        {
            // Paint and hit-test the handles last, even if a later sibling overlaps them.
            let painter = ui.painter_at(ui.clip_rect());
            let s = self.scale;
            let rot = egui::emath::Rot2::from_angle(e.rotation);
            let pivot = rect.min + Vec2::from(e.pivot) * rect.size();
            let id = ui.scope_id().with(&self.selected);
            let handle = |p: Pos2, k: usize| {
                let r = ui.interact(
                    Rect::from_center_size(p, Vec2::splat(14.)),
                    id.with(k),
                    egui::Sense::drag(),
                );
                if !ui.input(|i| i.pointer.primary_down()) || r.dragged() {
                    painter.rect_filled(
                        Rect::from_center_size(p, Vec2::splat(8.)),
                        1.,
                        crate::icons::BLUE,
                    );
                    painter.rect_stroke(
                        Rect::from_center_size(p, Vec2::splat(9.)),
                        1.,
                        (1., Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                }
                r.on_hover_text(match k {
                    300 => "Rotate about pivot",
                    301 => "Pivot",
                    302 => "Corner radius",
                    303 => "Left padding",
                    304 => "Layout gap",
                    _ => "Drag to resize",
                })
                .drag_delta()
                    / s
            };
            let rotate = |point| pivot + rot * (point - pivot);
            let spin = rotate(rect.center_top() - vec2(0., 24.));
            painter.line_segment([rotate(rect.center_top()), spin], (1., Color32::LIGHT_BLUE));
            let rd = handle(spin, 300);
            if rd != Vec2::ZERO
                && let Some(cursor) = ui.ctx().pointer_interact_pos()
            {
                let diff = (cursor - pivot).angle() - (cursor - rd * s - pivot).angle();
                e.rotation = (e.rotation + diff).rem_euclid(std::f32::consts::TAU);
                self.changed = true;
            }
            let pd = handle(pivot, 301);
            if pd != Vec2::ZERO {
                e.pivot = (Vec2::from(e.pivot) + pd / vec2(e.width, e.height))
                    .clamp(Vec2::ZERO, Vec2::splat(1.))
                    .into();
                self.changed = true;
            }
            if e.kind == "UILayout" {
                let d = handle(rect.left_center() + vec2(e.padding[3] * s, 0.), 303);
                if d.x != 0. {
                    e.padding[3] = (e.padding[3] + d.x).max(0.);
                    self.changed = true;
                }
                let axis = usize::from(!e.horizontal);
                let mut pos = rect.min + vec2(e.padding[3], e.padding[0]) * s + Vec2::splat(10.);
                pos[axis] += e.gap * s;
                let d = handle(pos, 304);
                if d[axis] != 0. {
                    e.gap = (e.gap + d[axis]).max(0.);
                    self.changed = true;
                }
            } else if matches!(e.kind.as_str(), "BoxShape" | "Button" | "Image") {
                let d = rot.inverse()
                    * handle(
                        rotate(rect.left_top() + Vec2::splat(12. + e.radius[0] * s * 0.5)),
                        302,
                    );
                if d != Vec2::ZERO {
                    e.radius =
                        [(e.radius[0] + d.x + d.y).clamp(0., e.width.min(e.height) * 0.5); 4];
                    self.changed = true;
                }
            }
            if matches!(e.kind.as_str(), "VectorShape" | "VectorMask")
                && matches!(self.tool, vector::Tool::Points | vector::Tool::Bend)
            {
                self.changed |= vector::edit(ui, id, e, rect, pivot, &painter, self.tool);
            } else {
                for (index, dirs) in [
                    [-1., -1.],
                    [0., -1.],
                    [1., -1.],
                    [1., 0.],
                    [1., 1.],
                    [0., 1.],
                    [-1., 1.],
                    [-1., 0.],
                ]
                .into_iter()
                .enumerate()
                {
                    if e.kind == "UILayout" && index == 7 {
                        continue;
                    }
                    let dir = Vec2::from(dirs);
                    let d = rot.inverse()
                        * handle(rotate(rect.center() + rect.size() * dir * 0.5), index)
                        / Vec2::from(e.scale);
                    if d != Vec2::ZERO {
                        let w = (e.width + dir.x * d.x).clamp(4., 16384.);
                        let h = (e.height + dir.y * d.y).clamp(4., 16384.);
                        if dir.x < 0. {
                            e.x += e.width - w;
                        }
                        if dir.y < 0. {
                            e.y += e.height - h;
                        }
                        e.width = w;
                        e.height = h;
                        self.changed = true;
                    }
                }
            }
        }
        rect
    }
    fn element(
        &mut self,
        ui: &mut Ui,
        origin: Pos2,
        clip: Rect,
        e: &mut Element,
        path: Vec<usize>,
        frame: Option<Rect>,
    ) {
        if !e.visible {
            return;
        }
        let s = self.scale;
        let layout = frame.is_some();
        let mut frame = frame.unwrap_or_else(|| constraints(e, Vec2::ZERO));
        for c in e.children.iter().filter(|c| c.visible) {
            match c.kind.as_str() {
                "SizeConstraint" => {
                    frame.max = frame.min + frame.size().clamp(c.min_size.into(), c.max_size.into())
                }
                "AspectConstraint" => {
                    let ratio = c.width / c.height;
                    let w = frame.width().min(frame.height() * ratio);
                    frame = Rect::from_center_size(frame.center(), vec2(w, w / ratio));
                }
                _ => {}
            }
        }
        let base = origin + frame.min.to_vec2() * s;
        let pivot = base + Vec2::from(e.pivot) * frame.size() * s;
        let size = frame.size() * Vec2::from(e.scale) * s;
        let rect = Rect::from_min_size(pivot - Vec2::from(e.pivot) * size, size);
        let rot = egui::emath::Rot2::from_angle(e.rotation);
        let vector = matches!(
            e.kind.as_str(),
            "VectorShape" | "VectorMask" | "BooleanGroup"
        );
        let vector_path = vector.then(|| vector::path(e, rect));
        let geometry = vector_path.as_ref().map(|points| {
            let regions = vector::regions(e, rect, pivot, points);
            let rotated = points
                .iter()
                .map(|&p| pivot + rot * (p - pivot))
                .collect::<Vec<_>>();
            let rings = regions.as_ref().map_or_else(
                || vec![rotated.as_slice()],
                |v| v.iter().flatten().map(Vec::as_slice).collect(),
            );
            let bounds = rings
                .iter()
                .flat_map(|r| r.iter())
                .fold(Rect::NOTHING, |mut b, &p| {
                    b.extend_with(p);
                    b
                });
            let pad = if self.editing { 4.0 } else { 0.0 }
                + e.strokes
                    .iter()
                    .map(|p| p.width)
                    .fold(e.stroke_width, f32::max)
                    * s
                    * 0.5;
            let hit = ui
                .input(|i| i.pointer.press_origin().or_else(|| i.pointer.hover_pos()))
                .is_some_and(|p| vector::hit(&rings, p, pad));
            (bounds.expand(pad), hit, regions)
        });
        let bounds = geometry.as_ref().map_or(rect, |g| g.0);
        self.bounds.insert(path.clone(), bounds);
        self.frames.insert(path.clone(), rect);
        if matches!(e.kind.as_str(), "SizeConstraint" | "AspectConstraint") {
            return;
        }
        let mut painter = ui.painter().with_clip_rect(clip);
        painter.set_opacity(e.opacity);
        let id = ui.scope_id().with(&path);
        let selected = self.editing && ui.is_enabled() && *self.selected == path;
        let mut fill =
            Color32::from_rgba_unmultiplied(e.color[0], e.color[1], e.color[2], e.color[3]);
        let enabled = !e.disabled;
        let mut focused = false;
        if geometry.as_ref().is_none_or(|g| {
            g.1 || ui.ctx().is_being_dragged(id)
                || ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.pointer.hover_pos().is_none())
        }) && ((self.editing && !e.locked)
            || (!self.editing
                && enabled
                && e.interactive()
                && !matches!(e.kind.as_str(), "TextInput" | "Dropdown")))
        {
            let response = ui.interact(bounds.intersect(clip), id, egui::Sense::click_and_drag());
            focused = response.has_focus();
            if self.editing {
                if response.clicked() || response.drag_started() || response.secondary_clicked() {
                    self.selected.clone_from(&path);
                }
                if response.double_clicked() && vector {
                    self.tool = vector::Tool::Points;
                }
                if response.dragged() && !layout && (!vector || self.tool == vector::Tool::Move) {
                    let delta = response.drag_delta() / s;
                    e.x += delta.x;
                    e.y += delta.y;
                    self.moved = true;
                    self.changed = true;
                }
            } else {
                if response.clicked() {
                    response.request_focus();
                }
                if e.kind == "Slider" {
                    let mut value = e.value;
                    if (response.clicked() || response.dragged())
                        && let Some(p) = response.interact_pointer_pos()
                    {
                        value = (p.x - rect.left()) / rect.width().max(1.);
                    }
                    if focused {
                        value += ui.input(|i| {
                            (i.key_pressed(egui::Key::ArrowRight) as i32
                                - i.key_pressed(egui::Key::ArrowLeft) as i32)
                                as f32
                        }) * 0.05;
                    }
                    value = value.clamp(0., 1.);
                    if value != e.value {
                        e.value = value;
                        self.changes.push((e.id.clone(), value.into()));
                    }
                } else if response.clicked() {
                    self.click = Some(e.id.clone());
                }
                if response.is_pointer_button_down_on() {
                    fill = e.pressed_color.map_or(fill.gamma_multiply(0.65), rgba);
                } else if response.hovered() {
                    fill = e.hover_color.map_or(fill.gamma_multiply(0.85), rgba);
                    ui.ctx().set_cursor_icon(match e.cursor.as_str() {
                        "Text" => egui::CursorIcon::Text,
                        "Grab" => egui::CursorIcon::Grab,
                        "Crosshair" => egui::CursorIcon::Crosshair,
                        "Default" => egui::CursorIcon::Default,
                        _ => egui::CursorIcon::PointingHand,
                    });
                }
            }
        }
        if e.disabled {
            fill = e.disabled_color.map_or(fill.gamma_multiply(0.45), rgba);
        }
        fill = e.colorize(fill, true);
        if e.kind == "Divider" {
            painter.line_segment(
                [
                    pivot + rot * (rect.left_center() - pivot),
                    pivot + rot * (rect.right_center() - pivot),
                ],
                Stroke::new(rect.height(), fill),
            );
        }
        if e.kind == "Ring" {
            let radius = rect.size().min_elem() * 0.43;
            let thickness = (radius * 0.19).max(0.1);
            painter.circle_stroke(
                rect.center(),
                radius,
                (thickness, Color32::from_white_alpha(34)),
            );
            let steps = (radius * 2.).clamp(24., 256.) as usize;
            let path = (0..=steps)
                .map(|i| {
                    rect.center()
                        + Vec2::angled(
                            e.rotation
                                + std::f32::consts::TAU
                                    * (i as f32 / steps as f32 * e.value.clamp(0., 1.) - 0.25),
                        ) * radius
                })
                .collect();
            painter.add(egui::Shape::line(path, (thickness, fill)));
        }
        let segments = (4. * rect.size().max_elem().sqrt()).ceil().clamp(48., 256.) as u32;
        let mut points = match e.kind.as_str() {
            "Star" => (0..10)
                .map(|i| {
                    rect.center()
                        + Vec2::angled(std::f32::consts::TAU * (i as f32 / 10. - 0.25))
                            * rect.size()
                            * if i % 2 == 0 { 0.5 } else { 0.23 }
                })
                .collect(),
            "VectorShape" | "VectorMask" => vector_path.unwrap(),
            "Ellipse" | "EllipseMask" => (0..segments)
                .map(|i| {
                    rect.center()
                        + Vec2::angled(i as f32 * std::f32::consts::TAU / segments as f32)
                            * rect.size()
                            * 0.5
                })
                .collect(),
            _ => corners(
                rect,
                if e.radius == [0.; 4] && e.kind == "Button" {
                    [5.; 4]
                } else {
                    e.radius
                },
                s,
            ),
        };
        let regions = geometry.map_or_else(|| vector::regions(e, rect, pivot, &points), |g| g.2);
        for p in &mut points {
            *p = pivot + rot * (*p - pivot);
        }
        let compound = regions.as_ref().map(vector::triangles);
        let rings = regions.as_ref().map_or_else(
            || vec![points.as_slice()],
            |v| v.iter().flatten().map(Vec::as_slice).collect::<Vec<_>>(),
        );
        for &points in &rings {
            for effect in e.shadows.iter().filter(|v| !v.inner) {
                shadow(&painter, points, effect, s);
            }
        }
        let image_container = !matches!(
            e.kind.as_str(),
            "UILayout" | "ScrollableShape" | "HorizontalScroll"
        );
        let key = e
            .children
            .iter()
            .find(|c| image_container && c.visible && c.kind == "ImageMask")
            .map_or(e.image.as_str(), |c| c.image.as_str());
        // UVs follow the actual, unrotated curve bounds. Handles can
        // pull an edge far beyond the element's original layout box.
        let image_rect = if !key.is_empty()
            && (!e.points.is_empty() || !e.contours.is_empty() || e.kind == "BooleanGroup")
        {
            let mut extent = Rect::NOTHING;
            for ring in &rings {
                for &p in *ring {
                    extent.extend_with(pivot + rot.inverse() * (p - pivot));
                }
            }
            if extent.is_positive() && extent.is_finite() {
                extent
            } else {
                rect
            }
        } else {
            rect
        };
        let use_blur = e.blur > 0.
            && (!key.is_empty()
                || !e.fills.is_empty()
                || matches!(
                    e.kind.as_str(),
                    "VectorShape"
                        | "BooleanGroup"
                        | "Ellipse"
                        | "Star"
                        | "BoxShape"
                        | "Button"
                        | "ImageMask"
                        | "Image"
                ));
        if use_blur && (key.is_empty() || self.images.get(ui, self.assets, key).is_ok()) {
            blurred(
                ui,
                &painter,
                id,
                e,
                BlurInput {
                    rings: &rings,
                    rect: image_rect,
                    pivot,
                    sigma: e.blur * s * 0.5,
                    fill,
                    image: self.images.cache.get(key),
                },
            );
        } else if !key.is_empty()
            || (e.fills.is_empty()
                && matches!(
                    e.kind.as_str(),
                    "BooleanGroup"
                        | "BoxShape"
                        | "VectorShape"
                        | "Ellipse"
                        | "Button"
                        | "Image"
                        | "ImageMask"
                        | "Star"
                ))
        {
            let mut mesh = egui::Mesh::default();
            let texture = if key.is_empty() {
                None
            } else {
                self.images.get(ui, self.assets, key).ok()
            };
            if let Some(tex) = texture {
                mesh.texture_id =
                    if e.effect == Effect::None && matches!(e.blend.as_str(), "Normal" | "Add") {
                        tex
                    } else {
                        self.images.styled(ui, key, e)
                    };
            }
            let sample = |p: Pos2| {
                (
                    if texture.is_some() {
                        ((pivot + rot.inverse() * (p - pivot) - image_rect.min)
                            / image_rect.size().max(Vec2::splat(0.001)))
                        .to_pos2()
                    } else {
                        egui::epaint::WHITE_UV
                    },
                    if texture.is_some() {
                        if e.blend == "Add" {
                            Color32::WHITE.additive()
                        } else {
                            Color32::WHITE
                        }
                    } else {
                        fill
                    },
                )
            };
            for &pos in compound.as_ref().map_or(&points, |m| &m.0) {
                let (uv, color) = sample(pos);
                mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
            }
            mesh.indices = compound
                .as_ref()
                .map_or_else(|| polygon(&points), |m| m.1.clone());
            for ring in &rings {
                fringe(&painter, &mut mesh, ring, sample);
            }
            painter.add(mesh);
            if texture.is_some() && e.pixel_pen() {
                self.images
                    .pixel_outline(&painter, key, e, image_rect, pivot, s);
            }
            if !key.is_empty() && texture.is_none() {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Missing image",
                    FontId::proportional(12.),
                    Color32::LIGHT_RED,
                );
            }
        }
        for f in e.fills.iter().filter(|_| !use_blur) {
            fill_mesh(&painter, &points, rect, pivot, e, f, compound.as_ref());
        }
        for &points in &rings {
            for effect in e.shadows.iter().filter(|v| v.inner) {
                shadow(&painter, points, effect, s);
            }
            for style in &e.strokes {
                pen(&painter, points, style, s, e.miter_limit);
            }
            if focused && !self.editing {
                outline(
                    &painter,
                    points,
                    Stroke::new(2., e.focus_color.map_or(Color32::WHITE, rgba)),
                    StrokeAlign::Outer,
                    4.,
                );
            }
        }
        if matches!(e.kind.as_str(), "Progress" | "Slider") {
            painter.rect_filled(rect, 3., Color32::from_gray(46));
            painter.rect_filled(
                Rect::from_min_size(rect.min, rect.size() * vec2(e.value.clamp(0., 1.), 1.)),
                3.,
                fill,
            );
        }
        if e.kind == "Slider" {
            painter.circle_filled(
                rect.min + rect.size() * vec2(e.value.clamp(0., 1.), 0.5),
                rect.height() * 0.43,
                Color32::WHITE,
            );
        }
        if matches!(e.kind.as_str(), "Toggle" | "Checkbox") {
            let h = rect.height().min(rect.width());
            let toggle = e.kind == "Toggle";
            let track = Rect::from_min_size(
                rect.min,
                vec2(
                    if toggle {
                        (h * 1.75).min(rect.width())
                    } else {
                        h
                    },
                    h,
                ),
            );
            painter.rect_filled(
                track,
                if toggle { h / 2. } else { 3. },
                if e.value >= 0.5 {
                    fill
                } else {
                    Color32::from_gray(64)
                },
            );
            if toggle {
                painter.circle_filled(
                    egui::pos2(
                        if e.value >= 0.5 {
                            track.right() - h * 0.5
                        } else {
                            track.left() + h * 0.5
                        },
                        track.center().y,
                    ),
                    h * 0.38,
                    Color32::WHITE,
                );
            } else if e.value >= 0.5 {
                painter.add(egui::Shape::line(
                    vec![
                        rect.min + vec2(0.18, 0.52) * h,
                        rect.min + vec2(0.42, 0.76) * h,
                        rect.min + vec2(0.83, 0.24) * h,
                    ],
                    Stroke::new(h * 0.1, Color32::WHITE),
                ));
            }
        }
        if matches!(e.kind.as_str(), "TextInput" | "Dropdown") {
            {
                let mut controls = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(id));
                controls.set_clip_rect(clip);
                if self.editing {
                    controls.disable();
                    controls.set_opacity(1.);
                }
                controls.add_enabled_ui(enabled, |ui| {
                    if e.kind == "TextInput" {
                        if ui
                            .put(
                                rect,
                                egui::TextEdit::singleline(&mut e.text)
                                    .id(if self.editing { id.with("preview") } else { id })
                                    .hint_text(&e.placeholder)
                                    .font(FontId::proportional(s * e.size)),
                            )
                            .changed()
                        {
                            self.changes.push((e.id.clone(), e.text.clone().into()));
                        }
                    } else {
                        let mut index = e.value.max(0.) as usize;
                        let combo = egui::ComboBox::from_id_salt(id)
                            .width(rect.width())
                            .selected_text(e.options.get(index).unwrap_or(&e.placeholder))
                            .show_ui(ui, |ui| {
                                for (i, option) in e.options.iter().enumerate() {
                                    if ui.selectable_value(&mut index, i, option).clicked() {
                                        self.changes.push((e.id.clone(), (i as f32).into()));
                                    }
                                }
                            });
                        if ui.memory(|m| m.has_focus(id)) {
                            combo.response.request_focus();
                        }
                    }
                });
            }
        } else if !e.text.is_empty() || !e.spans.is_empty() {
            text(
                ui,
                &painter,
                e,
                rect,
                pivot,
                s,
                if e.kind == "TextSpace" {
                    fill
                } else {
                    Color32::WHITE
                },
            );
        }
        let scroll = matches!(e.kind.as_str(), "ScrollableShape" | "HorizontalScroll");
        let row = e.kind == "UILayout";
        let mut cursor = rect.min;
        if scroll {
            let axis = usize::from(e.kind != "HorizontalScroll");
            let max = (e
                .children
                .iter()
                .map(|c| [c.x + c.width, c.y + c.height][axis])
                .fold(0., f32::max)
                - frame.size()[axis])
                .max(0.);
            let mut amount = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or_default();
            if ui.rect_contains_pointer(rect.intersect(clip)) && !self.editing {
                let d = ui.input(|i| i.smooth_scroll_delta);
                amount -= (if axis == 0 && d.x != 0. { d.x } else { d.y }) / s;
            }
            amount = amount.clamp(0., max);
            ui.data_mut(|d| d.insert_temp(id, amount));
            cursor[axis] -= amount * s;
            if max > 0. {
                let mut size = Vec2::splat(4.);
                let mut p = rect.max - size;
                size[axis] = rect.size()[axis] * frame.size()[axis] / (max + frame.size()[axis]);
                p[axis] = rect.min[axis] + (rect.size()[axis] - size[axis]) * amount / max;
                painter.rect_filled(Rect::from_min_size(p, size), 2., Color32::LIGHT_BLUE);
            }
        }
        for &points in &rings {
            if !e.pixel_pen() {
                let [r, g, b, a] = e.stroke;
                outline(
                    &painter,
                    points,
                    Stroke::new(
                        s * e.stroke_width,
                        Color32::from_rgba_unmultiplied(r, g, b, a),
                    ),
                    e.stroke_align,
                    e.miter_limit,
                );
            }
            if self.editing && (selected || row || scroll) {
                outline(
                    &painter,
                    points,
                    Stroke::new(
                        1.5,
                        if selected {
                            Color32::LIGHT_BLUE
                        } else {
                            Color32::GRAY
                        },
                    ),
                    StrokeAlign::Outer,
                    4.,
                );
            }
        }
        let frames = row.then(|| design::layout(e, frame.size()));
        let mut order = (0..e.children.len()).collect::<Vec<_>>();
        order.sort_by_key(|&i| e.children[i].z_index);
        let extra = frame.size() - vec2(e.width, e.height);
        for i in order {
            let c = &mut e.children[i];
            if image_container && c.kind == "ImageMask" {
                continue;
            }
            let mut child = path.clone();
            child.push(i);
            if (e.kind == "BooleanGroup" && vector::operand(c)
                || matches!(c.kind.as_str(), "VectorMask" | "EllipseMask"))
                && !(self.editing && self.selected.starts_with(&child))
            {
                continue;
            }
            let target = frames
                .as_ref()
                .and_then(|f| f[i])
                .or_else(|| (extra != Vec2::ZERO).then(|| constraints(c, extra)));
            self.element(
                ui,
                cursor,
                if scroll || e.clip {
                    clip.intersect(rect)
                } else {
                    clip
                },
                c,
                child,
                target,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn concave() {
        assert_eq!(
            super::polygon(
                &[[0., 0.], [1., 0.], [0.4, 0.5], [1., 1.], [0., 1.]].map(egui::Pos2::from)
            )
            .len(),
            9
        );
    }
}
