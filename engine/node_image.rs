use crate::assets::{AssetManager, decode_image};
use anyhow::{Context, Result, bail, ensure};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub type Graphs = BTreeMap<String, Graph>;
type Pixel = [f32; 4];
macro_rules! kinds { ($($(#[$attr:meta])* $kind:ident),*)=>{
    #[derive(Debug,Clone,Copy,PartialEq,Serialize,Deserialize)]
    pub enum Kind {$($(#[$attr])* $kind),*}
    pub const KINDS:&[Kind]=&[$(Kind::$kind),*];
}}
kinds!(
    UV,
    Time,
    Color,
    Value,
    Image,
    Noise,
    TileNoise,
    HeightNormal,
    Cells,
    Checker,
    Rings,
    Gradient,
    Wave,
    Circle,
    Square,
    Transform,
    Mix,
    Add,
    Subtract,
    Multiply,
    Divide,
    Min,
    Max,
    Power,
    Sine,
    Abs,
    Invert,
    Contrast,
    Brightness,
    Threshold,
    Grayscale,
    Ramp,
    Red,
    Green,
    Blue,
    Alpha,
    Combine,
    Opacity,
    Clamp,
    Simplex,
    Perlin,
    Voronoi,
    #[serde(rename = "FBM")]
    Fbm,
    Turbulence,
    RidgedNoise,
    CurlNoise,
    Polar,
    Twirl,
    Mirror,
    Repeat,
    Kaleidoscope,
    Distort,
    Flow,
    Fraction,
    Floor,
    Ceil,
    Round,
    Modulo,
    SquareRoot,
    Log,
    Exp,
    #[serde(rename = "HSV")]
    Hsv,
    HueShift,
    Saturation,
    Levels,
    Curves,
    Posterize,
    Blur,
    GaussianBlur,
    Sharpen,
    EdgeDetect,
    Dilate,
    Erode,
    ErodeAlpha,
    DilateAlpha,
    Over,
    Screen,
    Overlay,
    Bricks,
    Hexagon,
    Tiles,
    Stripes,
    Weave,
    Sample,
    Remap,
    Switch,
    Compare,
    Swizzle
);
use Kind::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Node {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    pub id: u32,
    pub kind: Kind,
    pub position: [f32; 2],
    pub inputs: [Option<u32>; 3],
    pub value: f32,
    pub scale: f32,
    pub speed: f32,
    pub gain: f32,
    pub bias: f32,
    pub octaves: u32,
    pub persistence: f32,
    pub jitter: f32,
    pub offset: [f32; 2],
    pub feather: f32,
    pub stagger: f32,
    pub color: Pixel,
    pub end: Pixel,
    pub image: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub channels: String,
}
impl Default for Node {
    fn default() -> Self {
        Self {
            id: 0,
            group: None,
            kind: Noise,
            position: [35., 60.],
            inputs: [None; 3],
            value: 0.5,
            scale: 6.,
            speed: 0.,
            gain: 1.,
            bias: 0.,
            octaves: 6,
            persistence: 0.5,
            jitter: 1.,
            offset: [0.; 2],
            feather: 0.,
            stagger: 0.5,
            color: [0.02, 0.12, 0.36, 1.],
            end: [0.2, 0.96, 0.85, 1.],
            image: String::new(),
            channels: String::new(),
        }
    }
}
impl Node {
    pub fn channels(&self) -> &str {
        if self.channels.is_empty() {
            "bgra"
        } else {
            &self.channels
        }
    }
    pub fn resamples(&self) -> bool {
        matches!(
            self.kind,
            Sample
                | HeightNormal
                | Blur
                | GaussianBlur
                | Sharpen
                | EdgeDetect
                | Dilate
                | Erode
                | ErodeAlpha
                | DilateAlpha
        )
    }
    pub fn ports(&self) -> &'static [&'static str] {
        match self.kind {
            UV | Time | Color | Value => &[],
            Simplex | Perlin | Voronoi | Fbm | Turbulence | RidgedNoise | CurlNoise | Polar
            | Twirl | Mirror | Repeat | Kaleidoscope | Bricks | Hexagon | Tiles | Stripes
            | Weave | Image | Noise | TileNoise | Cells | Checker | Rings | Gradient | Wave
            | Circle | Square => &["UV"],
            Transform => &["UV", "Offset X", "Offset Y"],
            Distort | Flow => &["UV", "Vector", "Factor"],
            Sample => &["Input", "UV"],
            Levels | Remap => &["Input", "Low", "High"],
            Switch | Mix => &["A", "B", "Factor"],
            Combine => &["Red", "Green", "Blue"],
            Add | Subtract | Multiply | Divide | Min | Max | Power | Modulo | Compare | Opacity
            | Over | Screen | Overlay => &["A", "B"],
            _ => &["Input"],
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Graph {
    pub size: u32,
    pub output: u32,
    pub nodes: Vec<Node>,
}
impl Default for Graph {
    fn default() -> Self {
        Self {
            size: 256,
            output: 1,
            nodes: vec![
                Node::default(),
                Node {
                    id: 1,
                    kind: Ramp,
                    position: [270., 100.],
                    inputs: [Some(0), None, None],
                    ..Default::default()
                },
            ],
        }
    }
}
pub(crate) struct Op {
    pub node: Node,
    pub inputs: [Option<usize>; 3],
    pub source: Option<RgbaImage>,
}
pub struct Program {
    pub(crate) ops: Vec<Op>,
    pub animated: bool,
    pub size: u32,
}
impl Graph {
    pub fn compile(&self, assets: &AssetManager) -> Result<Program> {
        ensure!(
            (1..=2048).contains(&self.size) && (1..=128).contains(&self.nodes.len()),
            "Use 1–128 nodes and a size from 1 to 2048"
        );
        let mut ids = HashMap::new();
        for n in &self.nodes {
            ensure!(
                n.channels.is_empty()
                    || (n.channels.len() == 4 && n.channels.bytes().all(|c| b"rgba".contains(&c))),
                "Swizzle needs four channels from rgba"
            );
            ensure!(
                ids.insert(n.id, n).is_none() && n.id < u32::MAX,
                "Duplicate or invalid node ID"
            );
            ensure!(
                n.position
                    .iter()
                    .chain(&n.color)
                    .chain(&n.end)
                    .chain(&n.offset)
                    .chain([&n.scale, &n.speed, &n.value, &n.gain, &n.bias, &n.stagger])
                    .all(|x| x.is_finite())
                    && (1..=10).contains(&n.octaves)
                    && [n.persistence, n.jitter, n.feather]
                        .iter()
                        .all(|v| (0.0..=1.).contains(v)),
                "Invalid node parameter"
            );
            ensure!(
                n.inputs[n.ports().len()..].iter().all(Option::is_none),
                "Unexpected socket"
            );
        }
        fn visit(
            id: u32,
            ids: &HashMap<u32, &Node>,
            order: &mut Vec<u32>,
            stack: &mut Vec<u32>,
        ) -> Result<()> {
            if order.contains(&id) {
                return Ok(());
            }
            ensure!(!stack.contains(&id), "Connection would create a cycle");
            stack.push(id);
            for input in ids
                .get(&id)
                .context("Missing node")?
                .inputs
                .iter()
                .flatten()
            {
                visit(*input, ids, order, stack)?;
            }
            order.push(id);
            stack.pop();
            Ok(())
        }
        let mut order = vec![];
        visit(self.output, &ids, &mut order, &mut vec![])?;
        let used = order.len();
        for n in &self.nodes {
            visit(n.id, &ids, &mut order, &mut vec![])?;
        }
        let mut ops = vec![];
        let mut animated = false;
        for id in &order[..used] {
            let n = ids[id];
            let source = if n.kind == Image {
                if n.image.is_empty() {
                    bail!("Choose an image source")
                }
                Some(decode_image(&assets.resolve(&n.image)?)?)
            } else {
                None
            };
            animated |= n.kind == Time || n.speed != 0.;
            ops.push(Op {
                node: n.clone(),
                source,
                inputs: n
                    .inputs
                    .map(|v| v.and_then(|k| order.iter().position(|&x| x == k))),
            });
        }
        let program = Program {
            ops,
            animated,
            size: self.size,
        };
        // Count each pass invocation. A shared subtree can run twice if it
        // supplies both the source and the coordinates of a Sample node.
        let mut costs = Vec::<usize>::new();
        for root in 0..program.ops.len() {
            let mut cost = 1;
            for index in program.pass(root) {
                let op = &program.ops[index];
                if op.node.resamples()
                    && let Some(input) = op.inputs[0]
                {
                    let taps = if op.node.kind == Sample { 1 } else { 10 };
                    cost += taps * costs[input];
                }
            }
            ensure!(
                cost <= 1500,
                "Too many nested samples. Limit successive filters to three or bake a branch."
            );
            costs.push(cost);
        }
        Ok(program)
    }
}
fn hash(x: f32, y: f32) -> f32 {
    let mut v =
        (x as i32 as u32).wrapping_mul(2654435761) ^ (y as i32 as u32).wrapping_mul(2246822519);
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
    (v ^ (v >> 16)) as f32 / u32::MAX as f32
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn noise(x: f32, y: f32) -> f32 {
    let smooth = |t: f32| t * t * (3. - 2. * t);
    let u = smooth(x - x.floor());
    let v = smooth(y - y.floor());
    let line = |j| mix(hash(x.floor(), j), hash(x.floor() + 1., j), u);
    mix(line(y.floor()), line(y.floor() + 1.), v)
}

fn gradient(x: f32, y: f32, u: f32, v: f32) -> f32 {
    let (s, c) = (hash(x, y) * std::f32::consts::TAU).sin_cos();
    c * u + s * v
}
fn perlin(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let fade = |a: f32| a * a * a * (a * (a * 6. - 15.) + 10.);
    let row = |k: f32| {
        mix(
            gradient(i, j + k, u, v - k),
            gradient(i + 1., j + k, u - 1., v - k),
            fade(u),
        )
    };
    mix(row(0.), row(1.), fade(v))
}
fn simplex(x: f32, y: f32) -> f32 {
    let f = (x + y) * 0.3660254;
    let (i, j) = ((x + f).floor(), (y + f).floor());
    let g = 0.21132487;
    let corner = |a: f32, b: f32| {
        let k = (a + b) * g;
        let (u, v) = (x - a + k, y - b + k);
        (0.5 - u * u - v * v).max(0.).powi(4) * gradient(a, b, u, v)
    };
    let h = (x - i > y - j) as u8 as f32;
    70. * (corner(i, j) + corner(i + h, j + 1. - h) + corner(i + 1., j + 1.))
}
fn hsv(h: f32, s: f32, v: f32, alpha: f32) -> Pixel {
    let channel = |k: f32| {
        v * mix(
            1.,
            (((h * 6. + k).rem_euclid(6.) - 3.).abs() - 1.).clamp(0., 1.),
            s,
        )
    };
    [channel(0.), channel(4.), channel(2.), alpha]
}
fn gray(v: f32) -> Pixel {
    [v, v, v, 1.]
}
impl Program {
    // Each filter evaluates its upstream graph at other coordinates. Keep
    // shared arithmetic in topological order within each sampling pass.
    pub fn pass(&self, root: usize) -> Vec<usize> {
        let mut used = vec![false; self.ops.len()];
        used[root] = true;
        for i in (0..=root).rev() {
            if !used[i] {
                continue;
            }
            let op = &self.ops[i];
            for j in op
                .inputs
                .iter()
                .skip(usize::from(op.node.resamples()))
                .flatten()
            {
                used[*j] = true;
            }
        }
        (0..=root).filter(|&i| used[i]).collect()
    }
    pub fn render(&self, time: f32, size: u32) -> RgbaImage {
        let passes: Vec<_> = (0..self.ops.len()).map(|i| self.pass(i)).collect();
        RgbaImage::from_fn(size, size, |x, y| {
            let uv = [
                (x as f32 + 0.5) / size as f32,
                (y as f32 + 0.5) / size as f32,
                0.,
                1.,
            ];
            let pixel = self.evaluate(&passes, self.ops.len() - 1, uv, time, 1. / size as f32);
            image::Rgba(pixel.map(|x| (255. * x.clamp(0., 1.) + 0.5) as u8))
        })
    }
    fn evaluate(
        &self,
        passes: &[Vec<usize>],
        root: usize,
        uv: Pixel,
        time: f32,
        step: f32,
    ) -> Pixel {
        let mut values = [[0.; 4]; 128];
        for &index in &passes[root] {
            let op = &self.ops[index];
            let n = &op.node;
            let [a, b, c] = op.inputs;
            let sample = |u: f32, v: f32| {
                let q = [u.rem_euclid(1.), v.rem_euclid(1.), 0., 1.];
                a.map_or(q, |i| self.evaluate(passes, i, q, time, step))
            };
            let mut a = a.map_or(uv, |i| values[i]);
            a[0] += n.offset[0];
            a[1] += n.offset[1];
            let b = b.map_or(gray(n.value), |i| values[i]);
            let t = c.map_or(n.value, |i| values[i][0]);
            let phase = n.speed * time;
            let x = a[0] * n.scale + phase;
            let y = a[1] * n.scale;
            let luma = a[0] * 0.2126 + a[1] * 0.7152 + a[2] * 0.0722;
            let rgb =
                |f: &dyn Fn(f32, f32) -> f32| [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), a[3]];
            let r = (a[0] - 0.5).hypot(a[1] - 0.5);
            let shape = |d: f32| {
                gray(if n.feather == 0. {
                    (d <= n.value) as u8 as f32
                } else {
                    ((n.value - d) / n.feather + 0.5).clamp(0., 1.)
                })
            };
            values[index] = match n.kind {
                UV => uv,
                Time => gray(time * if n.speed == 0. { 1. } else { n.speed }),
                Value => gray(n.value + phase),
                Color => n.color,
                Image => {
                    let src = op.source.as_ref().unwrap();
                    let at = |u: f32, w: u32| ((u.rem_euclid(1.) * w as f32) as u32).min(w - 1);
                    src.get_pixel(at(a[0] + phase, src.width()), at(a[1], src.height()))
                        .0
                        .map(|x| x as f32 / 255.)
                }
                Noise => gray(noise(x, y)),
                TileNoise => {
                    let period = n.scale.round().max(1.);
                    let (x, y) = (a[0] * period + phase, a[1] * period);
                    let h = |i: f32, j: f32| {
                        hash(
                            (x.floor() + i).rem_euclid(period),
                            (y.floor() + j).rem_euclid(period),
                        )
                    };
                    let smooth = |t: f32| t * t * (3. - 2. * t);
                    let u = smooth(x - x.floor());
                    gray(mix(
                        mix(h(0., 0.), h(1., 0.), u),
                        mix(h(0., 1.), h(1., 1.), u),
                        smooth(y - y.floor()),
                    ))
                }
                HeightNormal => {
                    let [u, v, ..] = uv;
                    let x = (sample(u - step, v)[0] - sample(u + step, v)[0]) * n.value;
                    let y = (sample(u, v - step)[0] - sample(u, v + step)[0]) * n.value;
                    let k = 0.5 / (1. + x * x + y * y).sqrt();
                    [0.5 + x * k, 0.5 + y * k, 0.5 + k, 1.]
                }
                Voronoi | Cells => {
                    let mut d = 2f32;
                    for i in -1..=1 {
                        for j in -1..=1 {
                            let u = x.floor() + i as f32;
                            let v = y.floor() + j as f32;
                            d = d.min(
                                (x - u - mix(0.5, hash(u, v), n.jitter))
                                    .hypot(y - v - mix(0.5, hash(v + 41., u), n.jitter)),
                            );
                        }
                    }
                    gray(d)
                }
                Checker => gray((x.floor() + y.floor()).rem_euclid(2.)),
                Rings => gray((r * n.scale + phase).rem_euclid(1.)),
                Gradient => gray((a[0] + phase).rem_euclid(1.)),
                Wave => gray(0.5 + 0.5 * ((x + y * n.value) * std::f32::consts::TAU).sin()),
                Circle => shape(r),
                Square => shape((a[0] - 0.5).abs().max((a[1] - 0.5).abs())),
                Transform => {
                    let (s, c) = n.value.sin_cos();
                    let u = (a[0] - 0.5) * n.scale;
                    let v = (a[1] - 0.5) * n.scale;
                    [
                        u * c - v * s + 0.5 + phase + b[0] * op.inputs[1].is_some() as u8 as f32,
                        u * s + v * c + 0.5 + if op.inputs[2].is_some() { t } else { 0. },
                        0.,
                        1.,
                    ]
                }
                Mix => std::array::from_fn(|i| mix(a[i], b[i], t)),
                Ramp => std::array::from_fn(|i| mix(n.color[i], n.end[i], a[0].clamp(0., 1.))),
                Add => rgb(&|x, y| x + y),
                Subtract => rgb(&|x, y| x - y),
                Multiply => rgb(&|x, y| x * y),
                Divide => rgb(&|x, y| if y.abs() > 1e-6 { x / y } else { 0. }),
                Min => rgb(&f32::min),
                Max => rgb(&f32::max),
                Power => rgb(&|x, y| x.max(0.).powf(y)),
                Sine => rgb(&|x, _| 0.5 + 0.5 * (x * n.scale + phase).sin()),
                Abs => rgb(&|x, _| x.abs()),
                Invert => rgb(&|x, _| 1. - x),
                Contrast => rgb(&|x, _| (x - 0.5) * n.value + 0.5),
                Brightness => rgb(&|x, _| x + n.value),
                Threshold => gray((luma >= n.value) as u8 as f32),
                Grayscale => [luma, luma, luma, a[3]],
                Red => gray(a[0]),
                Green => gray(a[1]),
                Blue => gray(a[2]),
                Alpha => gray(a[3]),
                Combine => [a[0], b[0], t, 1.],
                Screen => rgb(&|a, b| 1. - (1. - a) * (1. - b)),
                Overlay => rgb(&|a, b| {
                    if a < 0.5 {
                        2. * a * b
                    } else {
                        1. - 2. * (1. - a) * (1. - b)
                    }
                }),
                Over => {
                    let alpha = a[3] + b[3] * (1. - a[3]);
                    std::array::from_fn(|i| {
                        if i == 3 {
                            alpha
                        } else {
                            (a[i] * a[3] + b[i] * b[3] * (1. - a[3])) / alpha.max(1e-6)
                        }
                    })
                }
                Opacity => [a[0], a[1], a[2], b[0]],
                Simplex => gray(0.5 + 0.5 * simplex(x, y)),
                Perlin => gray(0.5 + 0.7 * perlin(x, y)),
                Fbm | Turbulence | RidgedNoise => {
                    let mut sum = 0.;
                    let mut amplitude = 0.5;
                    for k in 0..n.octaves {
                        let freq = (1 << k) as f32;
                        let v = perlin(x * freq, y * freq) * 1.4;
                        sum += match n.kind {
                            Fbm => v * 0.5 + 0.5,
                            Turbulence => v.abs(),
                            _ => (1. - v.abs()).powi(2),
                        } * amplitude;
                        amplitude *= n.persistence;
                    }
                    gray(sum)
                }
                CurlNoise => [
                    0.5 + 20. * (perlin(x, y + 0.01) - perlin(x, y - 0.01)),
                    0.5 - 20. * (perlin(x + 0.01, y) - perlin(x - 0.01, y)),
                    0.,
                    1.,
                ],
                Polar => [
                    0.5 + (a[1] - 0.5).atan2(a[0] - 0.5) / std::f32::consts::TAU,
                    r * 2.,
                    0.,
                    1.,
                ],
                Twirl | Kaleidoscope => {
                    let theta = (a[1] - 0.5).atan2(a[0] - 0.5);
                    let wedge = std::f32::consts::TAU / n.scale.abs().max(1.);
                    let angle = if n.kind == Twirl {
                        theta + n.scale * (n.value - r).max(0.) + phase
                    } else {
                        ((theta + phase).rem_euclid(wedge) - wedge * 0.5).abs()
                    };
                    [0.5 + r * angle.cos(), 0.5 + r * angle.sin(), 0., 1.]
                }
                Repeat => [x.rem_euclid(1.), y.rem_euclid(1.), 0., 1.],
                Mirror => [
                    1. - (x.rem_euclid(2.) - 1.).abs(),
                    1. - (y.rem_euclid(2.) - 1.).abs(),
                    0.,
                    1.,
                ],
                Distort | Flow => {
                    let k = if n.kind == Flow { t + phase } else { t };
                    [a[0] + (b[0] - 0.5) * k, a[1] + (b[1] - 0.5) * k, 0., 1.]
                }
                Fraction => rgb(&|v, _| v.rem_euclid(1.)),
                Floor => rgb(&|v, _| v.floor()),
                Ceil => rgb(&|v, _| v.ceil()),
                Round => rgb(&|v, _| v.round_ties_even()),
                Modulo => rgb(&|v, w| v.rem_euclid(w.abs().max(1e-6))),
                SquareRoot => rgb(&|v, _| v.max(0.).sqrt()),
                Log => rgb(&|v, _| v.max(1e-6).ln()),
                Exp => rgb(&|v, _| v.clamp(-80., 80.).exp()),
                Hsv => hsv(a[0], a[1], a[2], a[3]),
                HueShift => {
                    let [red, g, blue, _] = a;
                    let mx = red.max(g).max(blue);
                    let d = (mx - red.min(g).min(blue)).max(1e-6);
                    let h = if mx == red {
                        (g - blue) / d
                    } else if mx == g {
                        2. + (blue - red) / d
                    } else {
                        4. + (red - g) / d
                    };
                    hsv(h / 6. + n.value + phase, d / mx.max(1e-6), mx, a[3])
                }
                Saturation => rgb(&|v, _| mix(luma, v, n.value)),
                Levels | Remap => {
                    let low = if op.inputs[1].is_some() { b[0] } else { 0. };
                    let high = if op.inputs[2].is_some() { t } else { 1. };
                    if n.kind == Remap {
                        rgb(&|v, _| mix(low, high, v))
                    } else {
                        rgb(&|v, _| {
                            ((v - low) / (high - low).max(1e-6))
                                .clamp(0., 1.)
                                .powf(n.value.max(0.001))
                        })
                    }
                }
                Curves => rgb(&|v, _| {
                    let k = v.clamp(0., 1.);
                    k * k + 2. * k * (1. - k) * n.value
                }),
                Posterize => {
                    let count = (n.scale.floor() - 1.).max(1.);
                    rgb(&|v, _| (v * count + 0.5).floor() / count)
                }
                Swizzle => {
                    let sw = n.channels().as_bytes();
                    std::array::from_fn(|i| a[b"rgba".iter().position(|v| *v == sw[i]).unwrap()])
                }
                Compare => rgb(&|v, w| (v >= w) as u8 as f32),
                Switch => {
                    if t >= 0.5 {
                        b
                    } else {
                        a
                    }
                }
                Sample => {
                    if op.inputs[1].is_some() {
                        sample(b[0], b[1])
                    } else {
                        sample(uv[0], uv[1])
                    }
                }
                Blur | GaussianBlur | Sharpen | EdgeDetect | Dilate | Erode | ErodeAlpha
                | DilateAlpha => {
                    let mut result = sample(uv[0], uv[1]);
                    let center = result;
                    let mut sum = [0.; 4];
                    for j in -1i32..=1 {
                        for i in -1i32..=1 {
                            let d = step * n.value.round().max(1.);
                            let px = if i == 0 && j == 0 {
                                center
                            } else {
                                sample(uv[0] + d * i as f32, uv[1] + d * j as f32)
                            };
                            let weight = if n.kind == GaussianBlur {
                                ((2 - i.abs()) * (2 - j.abs())) as f32 / 16.
                            } else {
                                1. / 9.
                            };
                            for k in 0..4 {
                                sum[k] += px[k] * weight;
                                if n.kind == Dilate || (k == 3 && n.kind == DilateAlpha) {
                                    result[k] = result[k].max(px[k]);
                                }
                                if n.kind == Erode || (k == 3 && n.kind == ErodeAlpha) {
                                    result[k] = result[k].min(px[k]);
                                }
                            }
                        }
                    }
                    match n.kind {
                        Blur | GaussianBlur => sum,
                        Sharpen | EdgeDetect => std::array::from_fn(|k| {
                            if k == 3 {
                                center[k]
                            } else if n.kind == Sharpen {
                                2. * center[k] - sum[k]
                            } else {
                                (center[k] - sum[k]).abs() * 4.
                            }
                        }),
                        _ => result,
                    }
                }
                Stripes => gray((x.rem_euclid(1.) < n.value) as u8 as f32),
                Bricks | Tiles | Weave | Hexagon => {
                    let (u, v) = (
                        (x.rem_euclid(1.) - 0.5).abs(),
                        (y.rem_euclid(1.) - 0.5).abs(),
                    );
                    let dist = match n.kind {
                        Bricks => ((x + y.floor() * n.stagger).rem_euclid(1.) - 0.5)
                            .abs()
                            .max(v),
                        Weave => {
                            if (x.floor() + y.floor()).rem_euclid(2.) == 0. {
                                u
                            } else {
                                v
                            }
                        }
                        Hexagon => {
                            let hex = |a: f32, b: f32| a.max(a * 0.5 + b * 0.8660254);
                            let w = ((y * 0.57735026).rem_euclid(1.) - 0.5).abs() * 1.7320508;
                            hex(u, w).min(hex(0.5 - u, 0.8660254 - w))
                        }
                        _ => u.max(v),
                    };
                    gray((dist < 0.5 - 0.12 * n.value) as u8 as f32)
                }
                Clamp => a.map(|v| v.clamp(0., 1.)),
            };
            for v in &mut values[index][..3] {
                *v = *v * n.gain + n.bias;
            }
        }
        values[root]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alpha_filters_preserve_rgb_and_over_composites_straight_alpha() -> Result<()> {
        let assets = AssetManager::project("")?;
        let mut graph = Graph::default();
        graph.nodes[0].kind = Color;
        graph.nodes[0].color = [1., 0., 0., 0.5];
        graph.nodes[1].kind = Over;
        graph.nodes[1].inputs = [Some(0), Some(2), None];
        graph.nodes.push(Node {
            id: 2,
            kind: Color,
            color: [0., 0., 1., 1.],
            ..Default::default()
        });
        let image = graph.compile(&assets)?.render(0., 2);
        assert_eq!(image[(0, 0)].0, [128, 0, 128, 255]);
        graph.nodes[1].kind = ErodeAlpha;
        graph.nodes[1].inputs[1] = None;
        graph.nodes[0].kind = Opacity;
        graph.nodes[0].inputs[1] = Some(2);
        graph.nodes[2].kind = Stripes;
        graph.nodes[2].scale = 1.;
        let image = graph.compile(&assets)?.render(0., 4);
        assert_eq!(image[(1, 0)].0, [96, 32, 0, 0]);
        graph.nodes[1].kind = DilateAlpha;
        assert_eq!(
            graph.compile(&assets)?.render(0., 4)[(2, 0)].0,
            [159, 32, 0, 255]
        );
        Ok(())
    }
    #[test]
    fn sampling_filters_and_channels() -> Result<()> {
        let assets = AssetManager::project("")?;
        let mut graph = Graph::default();
        graph.nodes[0].kind = Stripes;
        graph.nodes[0].scale = 2.;
        graph.nodes[1].kind = GaussianBlur;
        let pixels = graph.compile(&assets)?.render(0., 8);
        assert_eq!(pixels[(0, 0)].0, [191, 191, 191, 255]);
        graph.nodes[1].kind = Dilate;
        assert!(
            graph
                .compile(&assets)?
                .render(0., 8)
                .pixels()
                .all(|p| p[0] == 255)
        );
        graph.nodes[1].kind = Erode;
        assert!(
            graph
                .compile(&assets)?
                .render(0., 8)
                .pixels()
                .all(|p| p[0] == 0)
        );
        graph.nodes[1].kind = Swizzle;
        graph.nodes[1].channels = "rg;!".into();
        assert!(graph.compile(&assets).is_err());
        Ok(())
    }
    #[test]
    fn repeated_sampling_is_bounded() -> Result<()> {
        let assets = AssetManager::project("")?;
        let mut graph = Graph::default();
        for id in 2..16 {
            let mut sample = graph.nodes[1].clone();
            sample.id = id;
            sample.kind = Sample;
            sample.inputs = [Some(id - 1), Some(id - 1), None];
            graph.nodes.push(sample);
            graph.output = id;
        }
        assert!(
            graph
                .compile(&assets)
                .err()
                .unwrap()
                .to_string()
                .contains("nested samples")
        );
        Ok(())
    }
    #[test]
    fn node_parameters_edit_the_output_and_reject_invalid_ranges() -> Result<()> {
        let mut graph = Graph::default();
        let assets = AssetManager::project("")?;
        graph.output = 0;
        graph.nodes[0].kind = Voronoi;
        let initial = graph.compile(&assets)?.render(0., 16);
        graph.nodes[0].jitter = 0.;
        assert_ne!(initial, graph.compile(&assets)?.render(0., 16));
        graph.nodes[0].gain = 0.;
        graph.nodes[0].bias = 1.;
        assert!(
            graph
                .compile(&assets)?
                .render(0., 16)
                .pixels()
                .all(|p| p[0] == 255)
        );
        graph.nodes[0].octaves = 0;
        assert!(graph.compile(&assets).is_err());
        Ok(())
    }
    #[test]
    fn animated_graph_and_invalid_links() -> Result<()> {
        let mut graph = Graph::default();
        let assets = AssetManager::project("")?;
        graph.nodes[0].speed = 1.;
        let p = graph.compile(&assets)?;
        assert!(p.animated);
        assert_ne!(p.render(0., 8), p.render(0.3, 8));
        graph.nodes[0].inputs[0] = Some(1);
        assert!(graph.compile(&assets).is_err());
        graph.nodes[0].inputs[0] = Some(7);
        assert!(graph.compile(&assets).is_err());
        Ok(())
    }
}
