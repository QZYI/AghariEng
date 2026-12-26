use super::*;
use crate::{
    assets::{AssetManager, decode_image},
    material::{MAPS, Material, Surface},
};
use wgpu::{
    BindingResource as Resource, BindingType as Binding, ShaderStages as Stages,
    TextureFormat as Format,
};

pub(super) const HDR: Format = Format::Rgba16Float;
#[cfg(test)]
const COMMON: &str = include_str!("../shaders/common.wgsl");
#[cfg(test)]
const FULLSCREEN: &str = include_str!("../shaders/fullscreen.wgsl");
const DEFAULT_HOOK: &str =
    "fn shade(color:vec3f, world:vec3f, normal:vec3f, uv:vec2f, time:f32)->vec3f{return color;}";

pub struct GpuMaterial {
    pub(super) feed: bool,
    pub(super) overlay: Option<Variant>,
    pub shadow: Option<wgpu::RenderPipeline>,
    animated: HashMap<String, animation::Animation>,
    pub(super) density: u32,
    pub surface: Surface,
    pub(super) blades: Option<Variant>,
    pub mirror: Option<wgpu::RenderPipeline>,
    pub(super) group: wgpu::BindGroup,
    params: wgpu::Buffer,
    pub(super) pipeline: Option<Variant>,
}

pub(super) fn texture(depth: bool) -> Binding {
    Binding::Texture {
        sample_type: if depth {
            wgpu::TextureSampleType::Depth
        } else {
            wgpu::TextureSampleType::Float { filterable: true }
        },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}
pub(super) fn uniform() -> Binding {
    Binding::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}
pub(super) fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[Binding],
) -> wgpu::BindGroupLayout {
    let entries = entries
        .iter()
        .enumerate()
        .map(|(i, ty)| wgpu::BindGroupLayoutEntry {
            binding: i as u32,
            visibility: Stages::VERTEX_FRAGMENT,
            ty: *ty,
            count: None,
        })
        .collect::<Vec<_>>();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}
pub(super) fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: Vec<Resource<'_>>,
) -> wgpu::BindGroup {
    let entries = resources
        .into_iter()
        .enumerate()
        .map(|(i, resource)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource,
        })
        .collect::<Vec<_>>();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}
pub(super) fn target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: Format,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("lighting target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
        .create_view(&Default::default())
}
pub(super) fn pipeline_layout(
    device: &wgpu::Device,
    layouts: &[Option<&wgpu::BindGroupLayout>],
) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: layouts,
        immediate_size: 0,
    })
}

pub(super) fn module(device: &wgpu::Device, source: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Aghari lighting"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

#[derive(Clone)]
struct ShaderSet {
    code: String,
    surface: Surface,
    overlay: Option<Variant>,
    custom: Variant,
    blades: Option<Variant>,
    mirror: Option<wgpu::RenderPipeline>,
    shadow: Option<wgpu::RenderPipeline>,
}
#[derive(Clone)]
pub(super) struct Variant {
    base: wgpu::RenderPipeline,
    multi: wgpu::RenderPipeline,
}
impl Variant {
    pub fn get(&self, ms: bool) -> &wgpu::RenderPipeline {
        if ms { &self.multi } else { &self.base }
    }
}
fn variants(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment: &str,
    format: Format,
) -> Variant {
    Variant {
        base: pipeline(device, layout, shader, fragment, format),
        multi: make_pipeline(device, layout, shader, fragment, format, 4),
    }
}
pub(super) fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment: &str,
    format: Format,
) -> wgpu::RenderPipeline {
    make_pipeline(device, layout, shader, fragment, format, 1)
}
fn make_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment: &str,
    format: Format,
    samples: u32,
) -> wgpu::RenderPipeline {
    let background = fragment == "background";
    let resolve = fragment == "resolve_depth";
    let shadow = matches!(fragment, "shadow" | "fs_shadow");
    let overlay = fragment == "fs_overlay";
    let wire = fragment == "fs_wireframe";
    let mesh = shadow || fragment.starts_with("fs_");
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<UploadVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    })];
    let targets = [Some(wgpu::ColorTargetState {
        format,
        blend: overlay.then_some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: if overlay {
            wgpu::ColorWrites::COLOR
        } else {
            wgpu::ColorWrites::ALL
        },
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(if shadow {
                "vs_shadow"
            } else if overlay {
                "vs_overlay"
            } else if fragment == "fs_mirror" {
                "vs_mirror"
            } else if fragment == "fs_grass" {
                "vs_grass"
            } else if mesh {
                "vs_main"
            } else {
                "fullscreen"
            }),
            compilation_options: Default::default(),
            buffers: if mesh && fragment != "fs_grass" {
                &buffers
            } else {
                &[]
            },
        },
        primitive: wgpu::PrimitiveState {
            topology: if wire {
                wgpu::PrimitiveTopology::LineList
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            ..Default::default()
        },
        depth_stencil: (mesh || resolve || background).then_some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(!wire && !overlay && !background),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: if overlay {
                wgpu::DepthBiasState {
                    constant: -2,
                    slope_scale: 0.,
                    clamp: 0.,
                }
            } else if shadow {
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.75,
                    clamp: 0.,
                }
            } else {
                Default::default()
            },
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: (fragment != "shadow").then_some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: if resolve || shadow { &[] } else { &targets },
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) struct Multi {
    pub color: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    pub input: wgpu::BindGroup,
}
pub(super) struct Targets {
    pub multi: Option<Multi>,
    // Allocated on demand and released with the viewport on resize.
    screen: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    pub color: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    pub water: wgpu::BindGroup,
    pub floor: wgpu::TextureView,
    pub floor_depth: wgpu::TextureView,
    pub mirror: wgpu::TextureView,
    pub mirror_depth: wgpu::TextureView,
    atmosphere: wgpu::TextureView,
    bloom: wgpu::TextureView,
    input: wgpu::BindGroup,
    pub effects: wgpu::BindGroup,
}
pub(super) struct Passes {
    pub core: Core,
    pub resolve: wgpu::RenderPipeline,
    resolve_layout: wgpu::BindGroupLayout,
    pub(super) material_layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::PipelineLayout,
    main_layout: wgpu::PipelineLayout,
    water_layout: wgpu::PipelineLayout,
    pub overlay_inputs: wgpu::BindGroupLayout,
    overlay_layout: wgpu::PipelineLayout,
    pub overlay: Variant,
    grass_layout: wgpu::PipelineLayout,
    water_inputs: wgpu::BindGroupLayout,
    pub roots: wgpu::BindGroupLayout,
    pub(super) blades: Variant,
    pub(super) water: Variant,
    pub mirror: wgpu::RenderPipeline,
    pub mirror_sky: wgpu::RenderPipeline,
    input_layout: wgpu::BindGroupLayout,
    effect_layout: wgpu::BindGroupLayout,
    pub shadow: wgpu::TextureView,
    pub shadows: wgpu::BindGroup,
    pub depth: wgpu::RenderPipeline,
    pub(super) solid: Variant,
    pub(super) wire: Variant,
    pub background: Variant,
    sky: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    compose: wgpu::RenderPipeline,
    compose_linear: wgpu::RenderPipeline,
    scale: wgpu::RenderPipeline,
    effect: Option<ScreenEffect>,
    animation_cursor: usize,
    pub materials: HashMap<String, GpuMaterial>,
    shader_cache: std::cell::RefCell<std::collections::VecDeque<ShaderSet>>,
    runtime_sources: HashMap<String, Material>,
    runtime_errors: HashMap<String, String>,
    pub default: GpuMaterial,
}

impl Passes {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &wgpu::BindGroupLayout,
        format: Format,
    ) -> Result<Self> {
        let filtering = Binding::Sampler(wgpu::SamplerBindingType::Filtering);
        let mut bindings = vec![
            Binding::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(304),
            },
            filtering,
        ];
        bindings.extend(MAPS.iter().map(|_| texture(false)));
        let material_layout = layout(device, "PBR", &bindings);
        let shadow_layout = layout(
            device,
            "sun shadows",
            &[
                texture(true),
                Binding::Sampler(wgpu::SamplerBindingType::Comparison),
            ],
        );
        let shadow = target(device, 2048, 2048, DEPTH_FORMAT);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadows = group(
            device,
            &shadow_layout,
            vec![Resource::TextureView(&shadow), Resource::Sampler(&sampler)],
        );
        let main_layout = pipeline_layout(
            device,
            &[Some(scene), Some(&material_layout), Some(&shadow_layout)],
        );
        let depth_layout = pipeline_layout(device, &[Some(scene), Some(&material_layout)]);
        let core = Core::load()?;
        let mesh = compose_mesh(&core, DEFAULT_HOOK);
        validate_shader(&mesh).context("Core mesh, grass, overlay or water override")?;
        let shader = module(device, &mesh);
        let depth = pipeline(device, &depth_layout, &shader, "fs_shadow", HDR);
        let solid = variants(device, &main_layout, &shader, "fs_main", HDR);
        let wire = variants(device, &main_layout, &shader, "fs_wireframe", HDR);
        let source = format!(
            "{}\n{}\n{}",
            core.get("common"),
            core.get("fullscreen"),
            core.get("post")
        );
        validate_shader(&source).context("Core post override")?;
        let post = module(device, &source);
        let water_inputs = layout(
            device,
            "refraction and reflection",
            &[texture(false), texture(true), texture(false), filtering],
        );
        let surface_layout = |extra| {
            pipeline_layout(
                device,
                &[
                    Some(scene),
                    Some(&material_layout),
                    Some(&shadow_layout),
                    Some(extra),
                ],
            )
        };
        let overlay_inputs = layout(
            device,
            "paint and decals",
            &[uniform(), texture(false), filtering],
        );
        let overlay_layout = surface_layout(&overlay_inputs);
        let overlay = variants(device, &overlay_layout, &shader, "fs_overlay", HDR);
        let water_layout = surface_layout(&water_inputs);
        let water = variants(device, &water_layout, &shader, "fs_water", HDR);
        let mirror = pipeline(device, &main_layout, &shader, "fs_mirror", HDR);
        let mirror_sky = pipeline(
            device,
            &pipeline_layout(device, &[Some(scene)]),
            &post,
            "mirror_sky",
            HDR,
        );
        let storage = Binding::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let roots = layout(
            device,
            "grass scatter",
            &[storage, storage, texture(false), storage],
        );
        let grass_layout = surface_layout(&roots);
        let blades = variants(device, &grass_layout, &shader, "fs_grass", HDR);
        let input_layout = layout(
            device,
            "HDR inputs",
            &[uniform(), texture(false), texture(true), filtering],
        );
        let effect_layout = layout(
            device,
            "lighting inputs",
            &[texture(false), texture(false), filtering],
        );
        let low = pipeline_layout(device, &[Some(&input_layout)]);
        let full = pipeline_layout(device, &[Some(&input_layout), Some(&effect_layout)]);
        let background = variants(
            device,
            &pipeline_layout(device, &[Some(scene), Some(&effect_layout)]),
            &post,
            "background",
            HDR,
        );
        let sky = pipeline(device, &low, &post, "atmosphere", HDR);
        let glow = pipeline(device, &low, &post, "bright", HDR);
        let compose = pipeline(device, &full, &post, "compose", format);
        let scale = pipeline(
            device,
            &low,
            &module(device, &compose_screen(&core, SCALE_SCREEN)),
            "apply_effect",
            format,
        );
        let (group, params) = material_group(
            device,
            queue,
            &material_layout,
            &Material::default(),
            None,
            &mut HashMap::new(),
            &mut 0,
        )?;
        let default = GpuMaterial {
            feed: false,
            group,
            params,
            animated: HashMap::new(),
            density: 0,
            overlay: None,
            surface: Surface::Standard,
            blades: None,
            mirror: None,
            pipeline: None,
            shadow: None,
        };
        let resolve_layout = layout(
            device,
            "Depth resolve",
            &[Binding::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: true,
            }],
        );
        let resolve = pipeline(
            device,
            &pipeline_layout(device, &[Some(&resolve_layout)]),
            &module(device, core.get("resolve")),
            "resolve_depth",
            HDR,
        );
        Ok(Self {
            core,
            resolve,
            resolve_layout,
            material_layout,
            depth_layout,
            main_layout,
            water_inputs,
            water_layout,
            overlay,
            overlay_inputs,
            overlay_layout,
            grass_layout,
            water,
            mirror,
            mirror_sky,
            roots,
            blades,
            input_layout,
            effect_layout,
            shadow,
            shadows,
            depth,
            solid,
            wire,
            background,
            sky,
            glow,
            compose,
            compose_linear: pipeline(device, &full, &post, "compose_linear", HDR),
            scale,
            effect: None,
            animation_cursor: 0,
            materials: HashMap::new(),
            shader_cache: Default::default(),
            runtime_sources: Default::default(),
            runtime_errors: Default::default(),
            default,
        })
    }

    pub fn multi(&self, device: &wgpu::Device, width: u32, height: u32) -> Multi {
        let view = |format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("4x MSAA"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 4,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let depth = view(DEPTH_FORMAT);
        let color = view(HDR);
        let input = group(
            device,
            &self.resolve_layout,
            vec![Resource::TextureView(&depth)],
        );
        Multi {
            depth,
            color,
            input,
        }
    }
    pub fn targets(&self, device: &wgpu::Device, frame: &wgpu::Buffer, w: u32, h: u32) -> Targets {
        let color = target(device, w, h, HDR);
        let depth = target(device, w, h, DEPTH_FORMAT);
        let atmosphere = target(device, w.div_ceil(3), h.div_ceil(3), HDR);
        let bloom = target(device, w.div_ceil(4), h.div_ceil(4), HDR);
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let input = group(
            device,
            &self.input_layout,
            vec![
                frame.as_entire_binding(),
                Resource::TextureView(&color),
                Resource::TextureView(&depth),
                Resource::Sampler(&linear),
            ],
        );
        let effects = group(
            device,
            &self.effect_layout,
            vec![
                Resource::TextureView(&atmosphere),
                Resource::TextureView(&bloom),
                Resource::Sampler(&linear),
            ],
        );
        let floor = target(device, w, h, HDR);
        let floor_depth = target(device, w, h, DEPTH_FORMAT);
        let mirror = target(device, w.div_ceil(3), h.div_ceil(3), HDR);
        let mirror_depth = target(device, w.div_ceil(3), h.div_ceil(3), DEPTH_FORMAT);
        let water = group(
            device,
            &self.water_inputs,
            vec![
                Resource::TextureView(&floor),
                Resource::TextureView(&floor_depth),
                Resource::TextureView(&mirror),
                Resource::Sampler(&linear),
            ],
        );
        Targets {
            screen: None,
            multi: None,
            floor,
            floor_depth,
            mirror,
            mirror_depth,
            water,
            color,
            depth,
            atmosphere,
            bloom,
            input,
            effects,
        }
    }

    pub fn atmosphere(&self, encoder: &mut wgpu::CommandEncoder, t: &Targets) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Atmosphere"),
            color_attachments: &[Some(attachment(&t.atmosphere))],
            ..Default::default()
        });
        pass.set_pipeline(&self.sky);
        pass.set_bind_group(0, &t.input, &[]);
        pass.draw(0..3, 0..1);
    }
    pub fn finish(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        t: &Targets,
        view: &wgpu::TextureView,
        v: &RenderViewport,
    ) {
        let (output, compose) = match &t.screen {
            Some((linear, _)) => (linear, &self.compose_linear),
            None => (view, &self.compose),
        };
        for (output, pipeline, full) in [(&t.bloom, &self.glow, false), (output, compose, true)] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("atmosphere and post"),
                color_attachments: &[Some(attachment(output))],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &t.input, &[]);
            if full {
                pass.set_bind_group(1, &t.effects, &[]);
            }
            if full && t.screen.is_none() {
                pass.set_viewport(
                    v.x as f32,
                    v.y as f32,
                    v.width as f32,
                    v.height as f32,
                    0.,
                    1.,
                );
            }
            pass.draw(0..3, 0..1);
        }
        if let Some((_, input)) = &t.screen {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Scale and post-process scene"),
                color_attachments: &[Some(attachment(view))],
                ..Default::default()
            });
            pass.set_pipeline(
                self.effect
                    .as_ref()
                    .map_or(&self.scale, |effect| &effect.pipeline),
            );
            pass.set_bind_group(0, input, &[]);
            pass.set_viewport(
                v.x as f32,
                v.y as f32,
                v.width as f32,
                v.height as f32,
                0.,
                1.,
            );
            pass.draw(0..3, 0..1);
        }
    }
}

const SCALE_SCREEN: &str = "fn postProcess(uv:vec2f, size:vec2f, time:f32, params:vec4f) -> vec3f {
    return screenSample(uv);
}";

struct ScreenEffect {
    source: String,
    params: [f32; 4],
    pipeline: wgpu::RenderPipeline,
}

#[cfg(test)]
fn screen_shader(source: &str) -> String {
    compose_screen(&Core::default(), source)
}
fn compose_screen(core: &Core, source: &str) -> String {
    format!(
        "{source}\n{}\n{}\n{}",
        core.get("common"),
        core.get("fullscreen"),
        core.get("screen")
    )
}

impl Renderer {
    pub fn clear_post_process(&mut self) {
        self.passes.effect = None;
    }

    pub fn set_post_process(&mut self, source: Option<String>, params: [f32; 4]) -> Result<()> {
        let Some(source) = source else {
            self.clear_post_process();
            return Ok(());
        };
        if let Some(active) = &mut self.passes.effect
            && active.source == source
        {
            active.params = params;
            return Ok(());
        }
        let code = compose_screen(&self.passes.core, &source);
        validate_shader(&code).context(
            "Expected fn postProcess(uv:vec2f, size:vec2f, time:f32, params:vec4f) -> vec3f",
        )?;
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = pipeline_layout(&self.device, &[Some(&self.passes.input_layout)]);
        let pipeline = pipeline(
            &self.device,
            &layout,
            &module(&self.device, &code),
            "apply_effect",
            self.config.format,
        );
        if let Some(error) = pollster::block_on(scope.pop()) {
            bail!("Screen shader: {error}");
        }
        self.passes.effect = Some(ScreenEffect {
            source,
            params,
            pipeline,
        });
        Ok(())
    }

    pub(super) fn prepare_post_process(&mut self, uniforms: &mut FrameUniforms, scaling: bool) {
        if let Some(effect) = &self.passes.effect {
            uniforms.post = effect.params;
        } else if !scaling {
            self.targets.screen = None;
            return;
        }
        // Keep composition and its depth derivatives at the scene's pixel density.
        self.targets.screen.get_or_insert_with(|| {
            let [w, h] = self.target_size;
            let color = target(&self.device, w, h, HDR);
            let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            let input = group(
                &self.device,
                &self.passes.input_layout,
                vec![
                    self.frame_uniforms.as_entire_binding(),
                    Resource::TextureView(&color),
                    Resource::TextureView(&self.targets.depth),
                    Resource::Sampler(&sampler),
                ],
            );
            (color, input)
        });
    }
}

pub(super) fn attachment(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        },
    }
}

pub(crate) fn check_material_source(code: &str) -> Result<()> {
    if code.trim_start().starts_with("// @module") {
        let entries = validate_shader(code)?;
        anyhow::ensure!(
            ["vs_main", "fs_main"]
                .iter()
                .all(|n| entries.iter().any(|e| e == n)),
            "A module needs vs_main and fs_main"
        );
    } else {
        // Keep inline line numbers relative to the editor. WGSL permits forward references.
        validate_shader(&mesh_shader(code))?;
    }
    Ok(())
}
fn mesh_shader(hook: &str) -> String {
    compose_mesh(&Core::default(), hook)
}
fn compose_mesh(core: &Core, hook: &str) -> String {
    let deform = if hook.trim_start().starts_with("// @deform") {
        ""
    } else {
        "fn deform(p:vec3f,n:vec3f,uv:vec2f,t:f32)->vec3f{return p;}"
    };
    let adapter = if hook.trim_start().starts_with("// @surface") {
        DEFAULT_HOOK
    } else {
        "fn material_surface(color:vec3f,v:Varyings,n:vec3f,eye:vec3f,t:f32)->vec3f{return shade(color,v.world,n,v.uv,t);}"
    };
    format!(
        "{hook}\n{}\n{deform}\n{adapter}\n{}\n{}\n{}\n{}",
        core.get("common"),
        core.get("mesh"),
        core.get("overlay"),
        core.get("water"),
        core.get("grass")
    )
}

impl Renderer {
    pub fn prewarm(&self, assets: &AssetManager, shaders: &[String]) -> Result<()> {
        for name in shaders {
            let code = std::fs::read_to_string(assets.resolve(name)?)?;
            if code.lines().take(4).any(|l| l.trim() == "// @prewarm") {
                self.prepare_material(
                    assets,
                    name,
                    &Material {
                        source: Some(code),
                        ..Default::default()
                    },
                )?;
            }
        }
        Ok(())
    }
    pub fn prepare_material(
        &self,
        assets: &AssetManager,
        name: &str,
        mat: &Material,
    ) -> Result<GpuMaterial> {
        let mut overlay = None;
        let (custom, blades, mirror, shadow) = if mat.source.is_some() || mat.shader.is_some() {
            let code = match (&mat.source, &mat.shader) {
                (Some(_), Some(_)) => bail!("Choose either inline WGSL or a shader file"),
                (Some(s), None) => s.clone(),
                (None, Some(path)) => std::fs::read_to_string(assets.resolve(path)?)?,
                _ => unreachable!(),
            };
            // Uniform buffers belong to individual materials. Pipeline objects
            // depend only on source and surface within this renderer.
            let hit = self
                .passes
                .shader_cache
                .borrow()
                .iter()
                .find(|p| p.surface == mat.surface && p.code == code)
                .cloned();
            if let Some(p) = hit {
                overlay = p.overlay;
                (Some(p.custom), p.blades, p.mirror, p.shadow)
            } else {
                let full = code.trim_start().starts_with("// @module");
                if full && mat.surface != Surface::Standard {
                    bail!("Full modules require Standard surface")
                }
                let source = if full {
                    code.clone()
                } else {
                    compose_mesh(&self.passes.core, &code)
                };
                let entries =
                    validate_shader(&source).with_context(|| format!("Shader for {name}"))?;
                let has = |entry: &str| entries.iter().any(|e| e == entry);
                if full && (!has("vs_main") || !has("fs_main")) {
                    bail!("Shader for {name} needs vs_main and fs_main")
                }
                if full && has("vs_mirror") != has("fs_mirror") {
                    bail!("Supply both mirror entry points")
                }
                let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
                let shader = module(&self.device, &source);
                if !full && matches!(mat.surface, Surface::Standard | Surface::Grass) {
                    overlay = Some(variants(
                        &self.device,
                        &self.passes.overlay_layout,
                        &shader,
                        "fs_overlay",
                        HDR,
                    ));
                }
                let custom = variants(
                    &self.device,
                    if mat.surface == Surface::Water {
                        &self.passes.water_layout
                    } else {
                        &self.passes.main_layout
                    },
                    &shader,
                    if mat.surface == Surface::Water {
                        "fs_water"
                    } else {
                        "fs_main"
                    },
                    HDR,
                );
                let blades = (mat.surface == Surface::Grass).then(|| {
                    variants(
                        &self.device,
                        &self.passes.grass_layout,
                        &shader,
                        "fs_grass",
                        HDR,
                    )
                });
                let shadow = has("vs_shadow").then(|| {
                    pipeline(
                        &self.device,
                        &self.passes.depth_layout,
                        &shader,
                        if has("fs_shadow") {
                            "fs_shadow"
                        } else {
                            "shadow"
                        },
                        HDR,
                    )
                });
                let mirror = (mat.surface != Surface::Water && has("vs_mirror")).then(|| {
                    pipeline(
                        &self.device,
                        &self.passes.main_layout,
                        &shader,
                        "fs_mirror",
                        HDR,
                    )
                });
                if let Some(error) = pollster::block_on(scope.pop()) {
                    bail!("Shader for {name}: {error}");
                }
                let mut cache = self.passes.shader_cache.borrow_mut();
                if cache.len() >= 32 {
                    cache.pop_front();
                }
                cache.push_back(ShaderSet {
                    code,
                    surface: mat.surface,
                    overlay: overlay.clone(),
                    custom: custom.clone(),
                    blades: blades.clone(),
                    mirror: mirror.clone(),
                    shadow: shadow.clone(),
                });
                (Some(custom), blades, mirror, shadow)
            }
        } else {
            (None, None, None, None)
        };
        let mut animated = HashMap::new();
        let mut density = 0;
        let (group, params) = material_group(
            &self.device,
            &self.queue,
            &self.passes.material_layout,
            mat,
            Some((assets, &self.feeds, &self.passes.core)),
            &mut animated,
            &mut density,
        )?;
        Ok(GpuMaterial {
            feed: mat.maps.values().any(|key| self.feeds.contains_key(key)),
            group,
            params,
            animated,
            density,
            overlay,
            surface: mat.surface,
            blades,
            mirror,
            pipeline: custom,
            shadow,
        })
    }
    pub fn has_material(&self, key: &str) -> bool {
        self.passes.materials.contains_key(key)
    }
    pub fn remove_runtime_images(&mut self) {
        self.passes
            .materials
            .retain(|key, _| !key.starts_with("runtime:") || key.starts_with("runtime:shader:"));
        self.passes
            .runtime_sources
            .retain(|k, _| k.starts_with("runtime:shader:"));
    }
    pub fn install_image(&mut self, assets: &AssetManager, key: &str) -> Result<()> {
        let mut m = Material::default();
        m.maps.insert("ColorMap".into(), key.into());
        self.install_material(key, self.prepare_material(assets, key, &m)?);
        Ok(())
    }
    pub fn stream_materials(
        &mut self,
        assets: &AssetManager,
        catalog: &crate::material::Catalog,
        items: &[EngineRenderItem],
        streaming: bool,
        shaders: &HashMap<String, Material>,
    ) -> Result<()> {
        let active = items
            .iter()
            .filter_map(|i| i.appearance.material.as_deref())
            .chain(
                shaders
                    .keys()
                    .filter(|k| k.starts_with("runtime:particles:"))
                    .map(String::as_str),
            )
            .collect::<HashSet<_>>();
        self.passes.materials.retain(|name, _| {
            active.contains(name.as_str()) || (!streaming && !name.starts_with("runtime:"))
        });
        self.passes
            .runtime_sources
            .retain(|key, _| active.contains(key.as_str()) && shaders.contains_key(key));
        self.passes
            .runtime_errors
            .retain(|k, _| self.passes.runtime_sources.contains_key(k));
        let mut issues = Vec::new();
        for name in active.iter().copied().chain(
            catalog
                .materials
                .keys()
                .filter(|_| !streaming)
                .map(String::as_str),
        ) {
            let result = (|| -> Result<()> {
                if let Some(code) = shaders.get(name) {
                    let previous = self.passes.runtime_sources.get(name);
                    if previous != Some(code) {
                        let same_bindings = previous.is_some_and(|p| {
                            p.source == code.source
                                && p.shader == code.shader
                                && p.surface == code.surface
                                && p.maps == code.maps
                                && p.filter == code.filter
                                && p.tiling == code.tiling
                                && p.displacement == code.displacement
                        });
                        let validation = if code.maps.values().any(|p| self.feeds.contains_key(p)) {
                            let mut available = catalog.clone();
                            available.images.extend(self.feeds.keys().cloned());
                            code.validate_runtime(&available, &assets.graphs)
                        } else {
                            code.validate_runtime(catalog, &assets.graphs)
                        };
                        if validation.is_ok()
                            && same_bindings
                            && !self.passes.runtime_errors.contains_key(name)
                            && let Some(gpu) = self.passes.materials.get(name)
                        {
                            self.queue.write_buffer(
                                &gpu.params,
                                0,
                                bytemuck::cast_slice(&material_params(code)),
                            );
                            self.passes
                                .runtime_sources
                                .insert(name.into(), code.clone());
                            return Ok(());
                        }
                        // Report failed edits once, and keep the last valid pipeline until corrected.
                        self.passes
                            .runtime_sources
                            .insert(name.into(), code.clone());
                        match validation.and_then(|_| self.prepare_material(assets, name, code)) {
                            Ok(pipeline) => {
                                self.install_material(name, pipeline);
                                self.passes.runtime_errors.remove(name);
                            }
                            Err(error) => {
                                self.passes
                                    .runtime_errors
                                    .insert(name.into(), format!("{name} {error:#}"));
                            }
                        }
                    }
                } else if !self.has_material(name) {
                    if let Some(mat) = catalog.materials.get(name) {
                        mat.validate(catalog)?;
                        self.install_material(name, self.prepare_material(assets, name, mat)?);
                    } else if name.ends_with(".ahimage") {
                        self.install_image(assets, name)?;
                    } else {
                        bail!("Missing material {name}");
                    }
                }
                Ok(())
            })();
            if let Err(e) = result {
                issues.push(format!("{name} {e:#}"));
            }
        }
        issues.extend(self.passes.runtime_errors.values().cloned());
        issues.sort();
        if !issues.is_empty() {
            bail!("{}", issues.join("\n"))
        }
        Ok(())
    }
    pub fn clear_materials(&mut self) {
        self.passes.materials.clear();
        self.passes.runtime_sources.clear();
        self.passes.runtime_errors.clear();
    }
    pub fn animate(&mut self, time: f32, items: &[EngineRenderItem]) {
        let active = items
            .iter()
            .filter_map(|i| i.appearance.material.as_deref())
            .collect::<HashSet<_>>();
        let mut graphs: Vec<_> = self
            .passes
            .materials
            .iter()
            .filter(|(k, _)| active.contains(k.as_str()) || k.starts_with("runtime:particles:"))
            .flat_map(|(name, m)| m.animated.iter().map(move |(key, g)| ((name, key), g)))
            .collect();
        if graphs.is_empty() {
            return;
        }
        graphs.sort_unstable_by_key(|(key, _)| *key);
        let mut remaining = 2048 * 2048;
        let cursor = &mut self.passes.animation_cursor;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for _ in 0..graphs.len().min(16) {
            let graph = graphs[*cursor % graphs.len()].1;
            if graph.pixels() > remaining {
                break;
            }
            remaining -= graph.pixels();
            graph.encode(&mut encoder, &self.queue, time);
            *cursor = (*cursor + 1) % graphs.len();
        }
        self.queue.submit([encoder.finish()]);
    }
    pub fn install_material(&mut self, name: &str, material: GpuMaterial) {
        self.passes.materials.insert(name.into(), material);
    }
}

pub(super) fn validate_shader(source: &str) -> Result<Vec<String>> {
    let shader = naga::front::wgsl::parse_str(source)
        .map_err(|e| anyhow::anyhow!(e.emit_to_string(source)))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&shader)
    .map_err(|e| anyhow::anyhow!(e.emit_to_string(source)))?;
    Ok(shader.entry_points.into_iter().map(|e| e.name).collect())
}

fn material_params(mat: &Material) -> [f32; 76] {
    let mut params = [0.; 76];
    let surface = match mat.surface {
        Surface::Standard => 0.,
        Surface::Water => 1.,
        Surface::Grass => 2.,
        Surface::Cloud => 3.,
    };
    params[..12].copy_from_slice(&[
        mat.roughness,
        if mat.maps.contains_key("MetalnessMap") {
            1.
        } else {
            mat.metalness
        },
        mat.displacement,
        mat.tiling,
        surface,
        mat.motion,
        mat.maps.contains_key("DisplacementMap") as u8 as f32,
        mat.opacity,
        mat.emissive[0],
        mat.emissive[1],
        mat.emissive[2],
        mat.intensity,
    ]);
    for (out, v) in params[12..]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(&mat.uniforms)
    {
        out.copy_from_slice(v);
    }
    params
}
fn material_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    mat: &Material,
    assets: Option<(&AssetManager, &HashMap<String, Feed>, &Core)>,
    animated: &mut HashMap<String, animation::Animation>,
    density: &mut u32,
) -> Result<(wgpu::BindGroup, wgpu::Buffer)> {
    let params = material_params(mat);
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("surface"),
        contents: bytemuck::cast_slice(&params),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let linear = if mat.filter == crate::material::Filtering::Nearest {
        wgpu::FilterMode::Nearest
    } else {
        wgpu::FilterMode::Linear
    };
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: linear,
        min_filter: linear,
        mipmap_filter: if mat.filter == crate::material::Filtering::Trilinear {
            wgpu::MipmapFilterMode::Linear
        } else {
            wgpu::MipmapFilterMode::Nearest
        },
        ..Default::default()
    });
    let mut views = Vec::new();
    let mut uploaded = HashMap::<&str, wgpu::Texture>::new();
    for (index, slot) in MAPS.iter().enumerate() {
        let view = |texture: &wgpu::Texture| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                format: matches!(index, 0 | 4 | 8).then_some(Format::Rgba8UnormSrgb),
                ..Default::default()
            })
        };
        let detail = |size: u32| ((size as f32 * mat.tiling).ceil() as u32).min(2048);
        let image = if let Some(path) = mat.maps.get(*slot) {
            if let Some(texture) = uploaded.get(path.as_str()) {
                if *slot == "DisplacementMap" && mat.displacement != 0. {
                    *density = detail(texture.width().max(texture.height()));
                }
                views.push(view(texture));
                continue;
            }
            let (assets, feeds, core) = assets.context("missing asset manager")?;
            if let Some(feed) = feeds.get(path) {
                views.push(feed.color.clone());
                continue;
            }
            if path.ends_with(".ahimage") {
                if let Some(graph) = animated.get(path) {
                    if *slot == "DisplacementMap" && mat.displacement != 0. {
                        *density = detail(assets.graph(path)?.size);
                    }
                    views.push(graph.view(matches!(index, 0 | 4 | 8)));
                    continue;
                }
                let p = assets.graph(path)?.compile(assets)?;
                if p.animated {
                    anyhow::ensure!(
                        p.ops.iter().filter(|op| op.source.is_some()).count()
                            <= device.limits().max_sampled_textures_per_shader_stage as usize,
                        "Too many raster inputs in animated graph {path}"
                    );
                    if *slot == "DisplacementMap" && mat.displacement != 0. {
                        *density = detail(p.size);
                    }
                    let graph = animation::Animation::new(device, queue, &p, core)?;
                    views.push(graph.view(matches!(index, 0 | 4 | 8)));
                    animated.insert(path.clone(), graph);
                    continue;
                }
                p.render(0., p.size)
            } else {
                decode_image(&assets.resolve(path)?)?
            }
        } else {
            let rgba = match index {
                1 => [128, 128, 255, 255],
                6 => [0, 0, 0, 255],
                _ => [255; 4],
            };
            image::RgbaImage::from_pixel(1, 1, image::Rgba(rgba))
        };
        let (width, height) = image.dimensions();
        if *slot == "DisplacementMap" && mat.maps.contains_key(*slot) && mat.displacement != 0. {
            *density = detail(width.max(height));
        }
        if width.max(height) > device.limits().max_texture_dimension_2d {
            bail!("{slot} exceeds device texture limits");
        }
        let mut pixels = image.into_raw();
        let mut mip_level_count = 1;
        let (mut w, mut h) = (width, height);
        let mut offset = 0;
        while w.max(h) > 1 {
            let level = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, &pixels[offset..])
                .context("Bad mip level")?;
            w = (w / 2).max(1);
            h = (h / 2).max(1);
            let next = image::imageops::resize(&level, w, h, image::imageops::FilterType::Triangle);
            offset = pixels.len();
            pixels.extend_from_slice(next.as_raw());
            mip_level_count += 1;
        }
        let tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some(slot),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: Format::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[Format::Rgba8UnormSrgb],
            },
            Default::default(),
            &pixels,
        );
        views.push(view(&tex));
        if let Some(path) = mat.maps.get(*slot) {
            uploaded.insert(path.as_str(), tex);
        }
    }
    let mut bindings = vec![buffer.as_entire_binding(), Resource::Sampler(&sampler)];
    bindings.extend(views.iter().map(Resource::TextureView));
    Ok((group(device, layout, bindings), buffer))
}

pub(super) fn validate_core(core: &Core) -> Result<()> {
    let sources = |c: &Core| {
        [
            ("Surface", compose_mesh(c, DEFAULT_HOOK)),
            (
                "Atmosphere",
                format!(
                    "{}\n{}\n{}",
                    c.get("common"),
                    c.get("fullscreen"),
                    c.get("post")
                ),
            ),
            ("Screen", compose_screen(c, SCALE_SCREEN)),
            (
                "Particles",
                format!("{}\n{}", c.get("common"), c.get("particles")),
            ),
            ("Resolve", c.get("resolve").to_owned()),
            ("NodeImage", format!("{}\n{}", c.get("graph"), c.get("mip"))),
        ]
    };
    for ((label, source), (_, standard)) in sources(core).into_iter().zip(sources(&Core::default()))
    {
        let entries = validate_shader(&source).context(label)?;
        for required in validate_shader(&standard)? {
            anyhow::ensure!(
                entries.contains(&required),
                "{label} needs entry point {required}"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_program_contract() -> Result<()> {
        validate_shader(&screen_shader(SCALE_SCREEN))?;
        let valid = "fn postProcess(uv:vec2f,size:vec2f,t:f32,p:vec4f)->vec3f{return 1.0-screenSample(uv);}";
        validate_shader(&screen_shader(valid))?;
        assert!(validate_shader(&screen_shader("fn postProcess()->f32{return 1.;}")).is_err());
        Ok(())
    }
    #[test]
    fn validate_lighting_programs() -> Result<()> {
        validate_core(&Core::default())?;
        validate_shader(include_str!("../shaders/resolve.wgsl"))?;
        validate_shader(&mesh_shader(DEFAULT_HOOK))?;
        check_material_source(include_str!("../../out/assets/Daylight/Glass.wgsl"))?;
        validate_shader(&format!(
            "{COMMON}\n{FULLSCREEN}\n{}",
            include_str!("../shaders/post.wgsl")
        ))?;
        let custom = format!(
            "// @deform\nfn deform(p:vec3f,n:vec3f,uv:vec2f,t:f32)->vec3f{{return p+n*sin(t);}}\n{DEFAULT_HOOK}"
        );
        assert!(
            validate_shader(&mesh_shader(&custom))?
                .iter()
                .any(|name| name == "vs_shadow")
        );
        assert!(validate_shader(&mesh_shader("fn broken(){}")).is_err());
        Ok(())
    }
}
