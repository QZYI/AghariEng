use super::passes::{
    attachment, group, layout, module, pipeline, pipeline_layout, texture, uniform, validate_shader,
};
use super::*;
use crate::node_image::{Kind::*, Program};
use wgpu::{BindingResource as Resource, TextureFormat as Format};

#[test]
fn validate_generated_graphs() -> Result<()> {
    use crate::node_image::{KINDS, Node, Op};
    let ops: Vec<_> = KINDS
        .iter()
        .map(|&kind| Op {
            node: Node {
                kind,
                ..Default::default()
            },
            inputs: [None; 3],
            source: (kind == Image).then(|| image::RgbaImage::new(1, 1)),
        })
        .collect();
    for op in ops {
        validate_shader(&generate(
            PRELUDE,
            &Program {
                ops: vec![op],
                animated: true,
                size: 32,
            },
        ))?;
    }
    validate_shader(&format!("{PRELUDE}\n{MIP}"))?;
    Ok(())
}

#[cfg(test)]
const PRELUDE: &str = include_str!("../shaders/graph.wgsl");
#[cfg(test)]
const MIP: &str = include_str!("../shaders/mip.wgsl");
// Only generated identifiers and validated finite numeric literals enter WGSL.
fn generate(prelude: &str, program: &Program) -> String {
    let mut code = String::from(prelude);
    code.push_str("\n@group(0) @binding(0) var<uniform> time:f32;\n");
    let mut input = 0;
    for op in &program.ops {
        if op.source.is_some() {
            input += 1;
            code += &format!("@group(0) @binding({input}) var img{input}:texture_2d<f32>;\n");
        }
    }
    let last = program.ops.len() - 1;
    let mut roots = std::collections::BTreeSet::from([last]);
    for op in &program.ops {
        if op.node.resamples()
            && let Some(src) = op.inputs[0]
        {
            roots.insert(src);
        }
    }
    for root in roots {
        code += &format!("fn evaluate{root}(coord:vec2f)->vec4f {{\nlet uv=vec4f(coord,0,1);\n");
        for i in program.pass(root) {
            let op = &program.ops[i];
            let n = &op.node;
            let [a, b, c] = op.inputs;
            let port = |id: Option<usize>, fallback: &str| {
                id.map_or_else(|| fallback.to_owned(), |k| format!("v{k}"))
            };
            let rgba = |[r, g, b, a]: [f32; 4]| format!("vec4f({r:?},{g:?},{b:?},{a:?})");
            code += &format!(
            "var v{i}:vec4f; {{let value={:?};let scale={:?};let speed={:?};let phase=time*speed;
        let a={}+vec4f({:?},{:?},0,0);let b={};let t={}.x;
        let p=a.xy*scale+vec2f(phase,0);let r=length(a.xy-0.5);
        let luma=dot(a.rgb,vec3f(0.2126,0.7152,0.0722));v{i}=",
            n.value,
            n.scale,
            n.speed,
            port(a.filter(|_|!n.resamples()), "uv"),n.offset[0],n.offset[1],
            port(b, "gray(value)"),
            port(c, "gray(value)")
        );
            let sampler = a.map_or_else(|| "raw_uv".to_owned(), |id| format!("evaluate{id}"));
            let expr = match n.kind {
                UV => "uv",
                Time => "gray(select(phase,time,speed==0.0))",
                Value => "gray(value+phase)",
                Color => &rgba(n.color),
                Image => {
                    input = program.ops[..=i]
                        .iter()
                        .filter(|o| o.source.is_some())
                        .count();
                    &format!(
                        "textureLoad(img{input},vec2i(fract(a.xy+vec2f(phase,0))*vec2f(textureDimensions(img{input}))),0)"
                    )
                }
                Noise => "gray(noise(p))",
                TileNoise => "gray(tile_noise(a.xy,scale,phase))",
                HeightNormal => &format!(
                    "vec4f(0.5+0.5*normalize(vec3f(value*({sampler}(fract(uv.xy-vec2f(1,0)/{size}.0)).r-{sampler}(fract(uv.xy+vec2f(1,0)/{size}.0)).r),value*({sampler}(fract(uv.xy-vec2f(0,1)/{size}.0)).r-{sampler}(fract(uv.xy+vec2f(0,1)/{size}.0)).r),1.0)),1.0)",
                    size = program.size
                ),
                Simplex => "gray(0.5+0.5*simplex(p))",
                Perlin => "gray(0.5+0.7*perlin(p))",
                Fbm => &format!("gray(fractal(p,0,{},{:?}))", n.octaves, n.persistence),
                Turbulence => &format!("gray(fractal(p,1,{},{:?}))", n.octaves, n.persistence),
                RidgedNoise => &format!("gray(fractal(p,2,{},{:?}))", n.octaves, n.persistence),
                CurlNoise => "curl(p)",
                Polar => "vec4f(0.5+atan2(a.y-0.5,a.x-0.5)/6.283185307,r*2.0,0,1)",
                Twirl => "transform_uv(a.xy,scale*max(value-r,0.0)+phase,1.0,vec2f(0))",
                Kaleidoscope => "fold_uv(a.xy,scale,phase)",
                Repeat => "vec4f(fract(p),0,1)",
                Mirror => "vec4f(1.0-abs(fract(p*0.5)*2.0-1.0),0,1)",
                Distort => "vec4f(a.xy+(b.xy-0.5)*t,0,1)",
                Flow => "vec4f(a.xy+(b.xy-0.5)*(t+phase),0,1)",
                Fraction => "vec4f(fract(a.rgb),a.a)",
                Floor => "vec4f(floor(a.rgb),a.a)",
                Ceil => "vec4f(ceil(a.rgb),a.a)",
                Round => "vec4f(round(a.rgb),a.a)",
                Modulo => {
                    "vec4f(fract(a.rgb/max(abs(b.rgb),vec3f(1e-6)))*max(abs(b.rgb),vec3f(1e-6)),a.a)"
                }
                SquareRoot => "vec4f(sqrt(max(a.rgb,vec3f(0))),a.a)",
                Log => "vec4f(log(max(a.rgb,vec3f(1e-6))),a.a)",
                Exp => "vec4f(exp(clamp(a.rgb,vec3f(-80),vec3f(80))),a.a)",
                Hsv => "hsv(a)",
                HueShift => "hue_shift(a,value+phase)",
                Saturation => "vec4f(mix(vec3f(luma),a.rgb,value),a.a)",
                Levels | Remap => {
                    let lo = if b.is_some() { "b.x" } else { "0.0" };
                    let hi = if c.is_some() { "t" } else { "1.0" };
                    if n.kind == Levels {
                        &format!(
                            "vec4f(pow(saturate((a.rgb-{lo})/max({hi}-{lo},1e-6)),vec3f(max(value,0.001))),a.a)"
                        )
                    } else {
                        &format!("vec4f(mix(vec3f({lo}),vec3f({hi}),a.rgb),a.a)")
                    }
                }
                Curves => {
                    "vec4f(saturate(a.rgb)*(saturate(a.rgb)+2.0*(1.0-saturate(a.rgb))*value),a.a)"
                }
                Posterize => {
                    "vec4f(floor(a.rgb*max(1.0,floor(scale)-1.0)+0.5)/max(1.0,floor(scale)-1.0),a.a)"
                }
                Swizzle => &format!("a.{}", n.channels()),
                Compare => "vec4f(select(vec3f(0),vec3f(1),a.rgb>=b.rgb),a.a)",
                Switch => "select(a,b,t>=0.5)",
                Sample => &format!(
                    "{sampler}(fract({}.xy))",
                    if b.is_some() { "b" } else { "uv" }
                ),
                Blur | GaussianBlur | Sharpen | EdgeDetect | Dilate | Erode | ErodeAlpha
                | DilateAlpha => {
                    let weight = if n.kind == GaussianBlur {
                        "f32((2-abs(x))*(2-abs(y)))/16.0"
                    } else {
                        "(1.0/9.0)"
                    };
                    let result = match n.kind {
                        Dilate => "hi",
                        Erode => "lo",
                        ErodeAlpha => "vec4f(center.rgb,lo.a)",
                        DilateAlpha => "vec4f(center.rgb,hi.a)",
                        Sharpen => "vec4f(2.0*center.rgb-total.rgb,center.a)",
                        EdgeDetect => "vec4f(abs(center.rgb-total.rgb)*4.0,center.a)",
                        _ => "total",
                    };
                    &format!("{sampler}(uv.xy);let center=v{i};var lo=center;var hi=center;var total=vec4f(0);
 for(var y=-1;y<=1;y++){{for(var x=-1;x<=1;x++){{
 let q={sampler}(fract(uv.xy+vec2f(f32(x),f32(y))*max(1.0,round(value))/{}.0));
 lo=min(lo,q);hi=max(hi,q);total+=q*{weight};
 }}}}v{i}={result}",program.size)
                }
                Stripes => "gray(select(0.0,1.0,fract(p.x)<value))",
                Bricks => &format!(
                    "pattern(p+vec2f(floor(p.y)*({:?}-0.5),0),value,1)",
                    n.stagger
                ),
                Tiles => "pattern(p,value,0)",
                Weave => "pattern(p,value,2)",
                Hexagon => "pattern(p,value,3)",
                Voronoi | Cells => &format!("gray(cells(p,{:?}))", n.jitter),
                Checker => "gray(fract(0.5*(floor(p.x)+floor(p.y)))*2.0)",
                Rings => "gray(fract(r*scale+phase))",
                Gradient => "gray(fract(a.x+phase))",
                Wave => "gray(0.5+0.5*sin((p.x+p.y*value)*6.283185307))",
                Circle => &format!("shape_edge(r,value,{:?})", n.feather),
                Square => &format!(
                    "shape_edge(max(abs(a.x-0.5),abs(a.y-0.5)),value,{:?})",
                    n.feather
                ),
                Transform => &format!(
                    "transform_uv(a.xy,value,scale,vec2f(phase+{},{}))",
                    if b.is_some() { "b.x" } else { "0.0" },
                    if c.is_some() { "t" } else { "0.0" }
                ),
                Mix => "mix(a,b,t)",
                Ramp => &format!("mix({},{},saturate(a.x))", rgba(n.color), rgba(n.end)),
                Add => "vec4f(a.rgb+b.rgb,a.a)",
                Subtract => "vec4f(a.rgb-b.rgb,a.a)",
                Multiply => "vec4f(a.rgb*b.rgb,a.a)",
                Divide => "vec4f(select(vec3f(0),a.rgb/b.rgb,abs(b.rgb)>vec3f(1e-6)),a.a)",
                Min => "vec4f(min(a.rgb,b.rgb),a.a)",
                Max => "vec4f(max(a.rgb,b.rgb),a.a)",
                Power => "vec4f(pow(max(a.rgb,vec3f(0)),b.rgb),a.a)",
                Sine => "vec4f(0.5+0.5*sin(a.rgb*scale+phase),a.a)",
                Abs => "vec4f(abs(a.rgb),a.a)",
                Invert => "vec4f(1.0-a.rgb,a.a)",
                Contrast => "vec4f((a.rgb-0.5)*value+0.5,a.a)",
                Brightness => "vec4f(a.rgb+value,a.a)",
                Threshold => "gray(select(0.0,1.0,luma>=value))",
                Grayscale => "vec4f(vec3f(luma),a.a)",
                Red => "gray(a.r)",
                Green => "gray(a.g)",
                Blue => "gray(a.b)",
                Alpha => "gray(a.a)",
                Combine => "vec4f(a.x,b.x,t,1)",
                Screen => "vec4f(1.0-(1.0-a.rgb)*(1.0-b.rgb),a.a)",
                Overlay => {
                    "vec4f(select(1.0-2.0*(1.0-a.rgb)*(1.0-b.rgb),2.0*a.rgb*b.rgb,a.rgb<vec3f(0.5)),a.a)"
                }
                Over => {
                    "vec4f((a.rgb*a.a+b.rgb*b.a*(1.0-a.a))/max(1e-6,a.a+b.a*(1.0-a.a)),a.a+b.a*(1.0-a.a))"
                }
                Opacity => "vec4f(a.rgb,b.r)",
                Clamp => "saturate(a)",
            };
            code += expr;
            code += &format!(
                ";v{i}=vec4f(v{i}.rgb*{:?}+{:?},v{i}.a);}}\n",
                n.gain, n.bias
            );
        }
        code += &format!("return v{root};}}\n");
    }
    code + &format!(
        "@fragment fn evaluate(s:Screen)->@location(0) vec4f {{return evaluate{last}(s.uv);}}"
    )
}

pub(super) struct Animation {
    time: wgpu::Buffer,
    output: wgpu::Texture,
    evaluate: wgpu::RenderPipeline,
    downsample: wgpu::RenderPipeline,
    levels: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
}
impl Animation {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        program: &Program,
        core: &Core,
    ) -> Result<Self> {
        let prelude = core.get("graph");
        let code = generate(prelude, program);
        validate_shader(&code)?;
        let time = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("graph time"),
            contents: &[0; 16],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let mut bindings = vec![uniform()];
        let mut sources = vec![];
        for src in program.ops.iter().filter_map(|op| op.source.as_ref()) {
            bindings.push(texture(false));
            let tex = device.create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("graph input"),
                    size: wgpu::Extent3d {
                        width: src.width(),
                        height: src.height(),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: Format::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                Default::default(),
                src.as_raw(),
            );
            sources.push(tex.create_view(&Default::default()));
        }
        let eval = layout(device, "graph inputs", &bindings);
        let mip = layout(
            device,
            "mip inputs",
            &[
                texture(false),
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ],
        );
        let make = |layout, code: &str, name| {
            pipeline(
                device,
                &pipeline_layout(device, &[Some(layout)]),
                &module(device, code),
                name,
                Format::Rgba8Unorm,
            )
        };
        let evaluate = make(&eval, &code, "evaluate");
        let mip_code = format!("{prelude}\n{}", core.get("mip"));
        validate_shader(&mip_code)?;
        let downsample = make(&mip, &mip_code, "downsample");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("animated graph"),
            size: wgpu::Extent3d {
                width: program.size,
                height: program.size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1 + program.size.ilog2(),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Format::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[Format::Rgba8UnormSrgb],
        });
        let mut levels: Vec<(wgpu::TextureView, wgpu::BindGroup)> = vec![];
        for i in 0..output.mip_level_count() {
            let view = output.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: i,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let bind = if let Some((prev, _)) = levels.last() {
                group(
                    device,
                    &mip,
                    vec![Resource::TextureView(prev), Resource::Sampler(&sampler)],
                )
            } else {
                let mut args = vec![time.as_entire_binding()];
                args.extend(sources.iter().map(Resource::TextureView));
                group(device, &eval, args)
            };
            levels.push((view, bind));
        }
        let result = Self {
            time,
            output,
            evaluate,
            downsample,
            levels,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        result.encode(&mut encoder, queue, 0.);
        queue.submit([encoder.finish()]);
        Ok(result)
    }
    pub fn pixels(&self) -> u32 {
        self.output.width() * self.output.height()
    }
    pub fn view(&self, srgb: bool) -> wgpu::TextureView {
        self.output.create_view(&wgpu::TextureViewDescriptor {
            format: srgb.then_some(Format::Rgba8UnormSrgb),
            ..Default::default()
        })
    }
    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder, queue: &wgpu::Queue, time: f32) {
        queue.write_buffer(&self.time, 0, &time.to_ne_bytes());
        for (i, (view, bind)) in self.levels.iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("animated graph"),
                color_attachments: &[Some(attachment(view))],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(if i == 0 {
                &self.evaluate
            } else {
                &self.downsample
            });
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
