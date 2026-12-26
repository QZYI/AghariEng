mod animation;
mod capture;
pub(crate) mod core;
use self::core::Core;
mod grass;
pub mod overlay;
mod particles;
mod visibility;
use crate::material::Surface;
mod passes;
use crate::material::Lighting;
use crate::{
    geometry::{MeshData, MeshVertexData},
    ui::UiFrame,
};
use anyhow::{Context, Result, bail};
use bytemuck::{Pod, Zeroable};
pub(crate) use passes::check_material_source;
use std::sync::Arc;
use std::{
    collections::{HashMap, HashSet},
    mem::size_of,
};
use wgpu::util::DeviceExt;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3,3=>Float32x2,4=>Float32x3,5=>Float32x2];

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EngineTransform {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineCamera {
    pub near: f32,
    pub far: f32,
    pub orthographic_size: f32,
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub vertical_fov_radians: f32,
    pub ortho: bool,
    pub roll: f32,
}

impl EngineCamera {
    pub fn ortho_factor(self) -> f32 {
        if self.orthographic_size > 0. {
            self.orthographic_size / (self.vertical_fov_radians * 0.5).tan()
        } else {
            8.
        }
    }
}
impl Default for EngineCamera {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, -8.0],
            yaw: 0.0,
            near: 0.1,
            far: 1000.,
            orthographic_size: 0.,
            pitch: 0.0,
            vertical_fov_radians: std::f32::consts::FRAC_PI_4,
            ortho: false,
            roll: 0.,
        }
    }
}

impl Default for EngineTransform {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            rotation: [0.0; 3],
            scale: [1.0; 3],
        }
    }
}

pub struct EngineRenderItem {
    pub layer: Option<overlay::Layer>,
    pub decal: bool,
    pub id: u32,
    pub mesh_kind: String,
    pub mesh_data: Option<std::sync::Arc<MeshData>>,
    pub appearance: crate::script::Appearance,
    pub transform: EngineTransform,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniforms {
    viewport: [f32; 4],
    camera_position: [f32; 4],
    camera_orientation: [f32; 4],
    debug_flags: [u32; 4],
    sun: [f32; 4],
    sunlight: [f32; 4],
    sky: [f32; 4],
    haze: [f32; 4],
    effects: [f32; 4],
    grade: [f32; 4],
    weather: [f32; 4],
    air: [f32; 4],
    ocean: [f32; 4],
    meadow: [f32; 4],
    bodies: [[f32; 4]; 16],
    grass_options: [f32; 4],
    projection: [f32; 4],
    lights: [[[f32; 4]; 4]; 16],
    blockers: [[[f32; 4]; 4]; 32],
    post: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq)]
struct InstanceUniforms {
    position: [f32; 4],
    rotation: [f32; 4],
    scale: [f32; 4],
    tint: [f32; 4],
}

struct GpuMesh {
    upload: Vec<UploadVertex>,
    bounds: visibility::Bounds,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    wireframe_index_buffer: wgpu::Buffer,
    wireframe_index_count: u32,
    source: Arc<MeshData>,
}

struct Feed {
    size: [u32; 2],
    camera: EngineCamera,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    uniforms: wgpu::Buffer,
}
pub struct Renderer {
    pub static_sky: bool,
    pub render_size: Option<[u32; 2]>,
    feeds: HashMap<String, Feed>,
    particles: particles::Particles,
    _instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    passes: passes::Passes,
    targets: passes::Targets,
    target_size: [u32; 2],
    start: std::time::Instant,
    ui_renderer: egui_wgpu::Renderer,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    frame_uniforms: wgpu::Buffer,
    camera: EngineCamera,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,
    last_instances: Vec<InstanceUniforms>,
    pub mesh_draws: usize,
    meshes: HashMap<String, GpuMesh>,
    overlays: overlay::Cache,
    meadows: HashMap<(u32, String, Option<u8>), grass::Meadow>,
    pending_texture_frees: HashSet<egui::TextureId>,
}

impl Renderer {
    pub async fn new(
        window: &sdl3::video::Window,
        mesh_library: &HashMap<String, MeshData>,
    ) -> Result<Self> {
        let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        instance_descriptor.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(instance_descriptor);

        // The SDL window remains alive in main until after this renderer is dropped.
        let surface = unsafe {
            let target = wgpu::SurfaceTargetUnsafe::from_display_and_window(window, window)
                .context("failed to retrieve SDL window handles for Vulkan")?;
            instance.create_surface_unsafe(target)?
        };
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                ..Default::default()
            })
            .await
            .context("no Vulkan adapter can present to the SDL window")?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .context("failed to create the Vulkan device")?;

        let (width, height) = window.size_in_pixels();
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .context("Vulkan adapter does not support this SDL window surface")?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        if surface
            .get_capabilities(&adapter)
            .usages
            .contains(wgpu::TextureUsages::COPY_SRC)
        {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        eprintln!("Vulkan device: {}", adapter.get_info().name);
        surface.configure(&device, &config);

        let meshes = mesh_library
            .iter()
            .filter(|(key, _)| !key.starts_with("asset:"))
            .map(|(key, mesh)| {
                Ok((
                    key.clone(),
                    create_gpu_mesh(&device, Arc::new(mesh.clone()))?,
                ))
            })
            .collect::<Result<HashMap<_, _>>>()?;
        let frame_uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame uniforms"),
            contents: bytemuck::bytes_of(&FrameUniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let default_instance = [InstanceUniforms::zeroed()];
        let instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh instance transforms"),
            contents: bytemuck::cast_slice(&default_instance),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh scene bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(size_of::<FrameUniforms>() as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            size_of::<InstanceUniforms>() as u64
                        ),
                    },
                    count: None,
                },
            ],
        });
        let bind_group = create_scene_bind_group(
            &device,
            &bind_group_layout,
            &frame_uniforms,
            &instance_buffer,
        );
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let passes = passes::Passes::new(&device, &queue, &bind_group_layout, config.format)?;
        let particles = particles::Particles::new(
            &device,
            &bind_group_layout,
            &passes.material_layout,
            &passes.core,
        )?;
        if let Some(err) = scope.pop().await {
            bail!("Core shader pipeline error: {err}");
        }
        let targets = passes.targets(&device, &frame_uniforms, config.width, config.height);
        let target_size = [config.width, config.height];
        let ui_renderer = egui_wgpu::Renderer::new(
            &device,
            config.format,
            egui_wgpu::RendererOptions::default(),
        );

        Ok(Self {
            render_size: None,
            feeds: Default::default(),
            particles,
            _instance: instance,
            static_sky: crate::assets::AssetManager::project("")?
                .resolve("Core/static-sky.flag")?
                .try_exists()?,
            surface,
            device,
            queue,
            config,
            passes,
            targets,
            target_size,
            start: std::time::Instant::now(),
            ui_renderer,
            bind_group_layout,
            bind_group,
            frame_uniforms,
            camera: EngineCamera::default(),
            instance_buffer,
            instance_capacity: 1,
            last_instances: vec![],
            mesh_draws: 0,
            meshes,
            overlays: Default::default(),
            meadows: HashMap::new(),
            pending_texture_frees: HashSet::new(),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn sync_feeds(&mut self, scene: &[crate::script::SceneEntity]) {
        let mut keys = HashSet::new();
        let mut changed = false;
        for e in scene
            .iter()
            .filter(|e| {
                e.is_camera && e.camera.target.is_some() && crate::project::visible(scene, e)
            })
            .take(4)
        {
            let key = format!("runtime:camera:{}.ahimage", e.id);
            let size = e.camera.target.unwrap();
            let camera = crate::camera_view(e.camera);
            keys.insert(key.clone());
            if let Some(feed) = self.feeds.get_mut(&key)
                && feed.size == size
            {
                feed.camera = camera;
                continue;
            }
            changed = true;
            let [w, h] = size;
            self.feeds.insert(
                key,
                Feed {
                    size,
                    camera,
                    color: passes::target(&self.device, w, h, passes::HDR),
                    depth: passes::target(&self.device, w, h, DEPTH_FORMAT),
                    uniforms: self.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Camera texture view"),
                        size: size_of::<FrameUniforms>() as u64,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                },
            );
        }
        if changed || self.feeds.len() != keys.len() {
            self.feeds.retain(|k, _| keys.contains(k));
            self.remove_runtime_images();
        }
    }
    pub fn set_camera(&mut self, camera: EngineCamera) {
        self.camera = camera;
    }

    pub fn invalidate_imports(&mut self) {
        self.meshes
            .retain(|key, _| !key.starts_with("asset:") && !key.starts_with("refined:"));
    }

    pub fn stream_assets(
        &mut self,
        library: &HashMap<String, MeshData>,
        items: &mut [EngineRenderItem],
        streaming: bool,
    ) -> Result<()> {
        // Source geometry stays available for editor picking and V8. Only resident
        // static meshes need a second copy, index buffers and wireframe edges.
        let mut upload = |key: &str| -> Result<()> {
            if key.starts_with("asset:") && !self.meshes.contains_key(key) {
                let source = library
                    .get(key)
                    .with_context(|| format!("unknown mesh {key}"))?;
                self.meshes.insert(
                    key.to_owned(),
                    create_gpu_mesh(&self.device, Arc::new(source.clone()))?,
                );
            }
            Ok(())
        };
        if streaming {
            let mut active = HashSet::new();
            for item in items.iter() {
                if item.mesh_kind.starts_with("asset:") {
                    active.insert(item.mesh_kind.as_str());
                    upload(&item.mesh_kind)?;
                }
            }
            self.meshes
                .retain(|key, _| !key.starts_with("asset:") || active.contains(key.as_str()));
        } else {
            for key in library.keys() {
                upload(key)?;
            }
        }
        let mut active = HashSet::new();
        for item in items {
            let Some(mat) = item
                .appearance
                .material
                .as_ref()
                .and_then(|k| self.passes.materials.get(k))
            else {
                continue;
            };
            if item.appearance.section.is_some()
                || mat.density == 0
                || item.layer.is_some()
                || item.mesh_data.is_some()
            {
                continue;
            }
            let key = format!("refined:{}:{}", mat.density, item.mesh_kind);
            if !self.meshes.contains_key(&key) {
                let src = &self.meshes[&item.mesh_kind].source;
                let data = src
                    .refined(mat.density)
                    .map(Arc::new)
                    .unwrap_or_else(|| src.clone());
                self.meshes
                    .insert(key.clone(), create_gpu_mesh(&self.device, data)?);
            }
            active.insert(key.clone());
            item.mesh_kind = key;
        }
        self.meshes
            .retain(|key, _| !key.starts_with("refined:") || active.contains(key));
        Ok(())
    }

    pub fn viewport(&self, ui: &UiFrame) -> RenderViewport {
        RenderViewport::new(
            ui.viewport_rect,
            ui.pixels_per_point,
            self.config.width,
            self.config.height,
        )
    }

    pub fn render(
        &mut self,
        items: &[EngineRenderItem],
        mut ui: UiFrame,
        bodies: &[[f32; 4]],
        scene: &[crate::script::SceneEntity],
        lighting: Lighting,
        capture: Option<&(String, bool)>,
    ) -> Result<bool> {
        self.mesh_draws = 0;
        let viewport = self.viewport(&ui);
        let size @ [width, height] = self.render_size.unwrap_or(viewport.size());
        if self.target_size != size {
            self.targets = self
                .passes
                .targets(&self.device, &self.frame_uniforms, width, height);
            self.target_size = size;
            self.meadows.clear();
        }
        if lighting.aa == crate::material::AntiAliasing::Msaa {
            if self.targets.multi.is_none() {
                self.targets.multi = Some(self.passes.multi(&self.device, width, height));
            }
        } else {
            self.targets.multi = None;
        }
        let mut uniforms = frame_uniforms(
            self.camera,
            viewport.uniform(size, self.start.elapsed().as_secs_f32()),
            ui.viewport_debug.show_normals,
            ui.selected_entity_id.is_some(),
            lighting,
            self.config.format.is_srgb(),
        );
        self.prepare_post_process(&mut uniforms, size != viewport.size());
        if self.static_sky {
            uniforms.sky[3] = 0.;
        }
        if ui.stage {
            uniforms.sky[3] = -1.;
        }
        if self.particles.active() {
            uniforms.debug_flags[1] |= 2;
        }
        let count = bodies.len().min(16);
        uniforms.bodies[..count].copy_from_slice(&bodies[..count]);
        uniforms.meadow[2] = count as f32;
        let mut texture_deltas = std::mem::take(&mut ui.textures_delta);
        for (texture_id, image_deltas) in texture_deltas.set.drain() {
            for image_delta in image_deltas {
                self.ui_renderer.update_texture(
                    &self.device,
                    &self.queue,
                    texture_id,
                    &image_delta,
                );
            }
        }
        self.pending_texture_frees
            .extend(texture_deltas.free.drain());

        if items.len() > u32::MAX as usize {
            bail!("scene contains more render items than the renderer supports");
        }

        self.update_dynamic_meshes(items)?;
        uniforms.collect_lights(scene, items, &self.meshes);
        self.overlays.sync(
            &self.device,
            &self.queue,
            &self.passes.overlay_inputs,
            items,
        );
        let input = items.iter().collect::<Vec<_>>();
        let visibility = visibility::hidden(
            self.camera,
            &input,
            &self.meshes,
            uniforms.viewport[0],
            lighting,
        );
        let mut ordered = input.into_iter().zip(visibility).collect::<Vec<_>>();
        ordered.sort_by(|(left, a), (right, b)| {
            left.layer
                .as_ref()
                .map(|l| (l.slot, left.id))
                .cmp(&right.layer.as_ref().map(|l| (l.slot, right.id)))
                .then_with(|| {
                    left.appearance
                        .render_layer
                        .cmp(&right.appearance.render_layer)
                })
                .then_with(|| {
                    left.appearance
                        .render_order
                        .cmp(&right.appearance.render_order)
                })
                .then_with(|| {
                    left.appearance
                        .cast_shadow
                        .cmp(&right.appearance.cast_shadow)
                })
                .then_with(|| left.mesh_kind.cmp(&right.mesh_kind))
                .then_with(|| left.appearance.material.cmp(&right.appearance.material))
                .then_with(|| left.appearance.section.cmp(&right.appearance.section))
                .then_with(|| a.order().cmp(&b.order()))
        });
        let (ordered_items, hidden): (Vec<_>, Vec<_>) = ordered.into_iter().unzip();
        self.ensure_instance_capacity(ordered_items.len())?;

        let transforms = ordered_items
            .iter()
            .map(|item| {
                instance_uniforms(
                    item,
                    ui.selected_entity_id.is_some()
                        && (ui.selected_entity_id == Some(item.id)
                            || ui.selection.contains(&item.id)),
                )
            })
            .collect::<Vec<_>>();
        if let Some(range) = changed_span(&self.last_instances, &transforms) {
            self.queue.write_buffer(
                &self.instance_buffer,
                (range.start * size_of::<InstanceUniforms>()) as u64,
                bytemuck::cast_slice(&transforms[range]),
            );
        }
        self.last_instances = transforms;
        let mut levels = Vec::new();
        let mut grass_draws = Vec::new();
        let mut draws = Vec::new();
        let mut start = 0;
        while start < ordered_items.len() {
            let mesh_kind = &ordered_items[start].mesh_kind;
            let mesh = self
                .meshes
                .get(mesh_kind)
                .with_context(|| format!("no GPU mesh is registered for kind `{mesh_kind}`"))?;
            let mut end = start + 1;
            while end < ordered_items.len()
                && ordered_items[start].layer.is_none()
                && ordered_items[end].layer.is_none()
                && ordered_items[end].appearance.cast_shadow
                    == ordered_items[start].appearance.cast_shadow
                && ordered_items[end].appearance.section == ordered_items[start].appearance.section
                && ordered_items[end].mesh_kind == *mesh_kind
                && ordered_items[end].appearance.material
                    == ordered_items[start].appearance.material
            {
                end += 1;
            }
            let material = ordered_items[start]
                .appearance
                .material
                .as_ref()
                .and_then(|path| self.passes.materials.get(path))
                .unwrap_or(&self.passes.default);
            if material.surface == Surface::Water {
                let height = ordered_items[start].transform.position[1];
                if let Some(split) = ordered_items[start..end]
                    .iter()
                    .skip(1)
                    .position(|item| item.transform.position[1] != height)
                {
                    end = start + 1 + split;
                }
                if !levels.contains(&height) {
                    levels.push(height);
                }
            }
            if material.surface == Surface::Grass
                && lighting.grass_density > 0.
                && lighting.grass_height > 0.
            {
                for (offset, item) in ordered_items[start..end].iter().enumerate() {
                    let key = (
                        item.id,
                        item.mesh_kind.clone(),
                        item.layer.as_ref().map(|l| l.slot),
                    );
                    let field = grass::Field::new(
                        mesh,
                        item.transform,
                        lighting.grass_density,
                        lighting.grass_render_distance,
                        self.camera.position,
                    );
                    if !self
                        .meadows
                        .get(&key)
                        .is_some_and(|m| m.matches(mesh, field))
                    {
                        self.meadows.insert(
                            key.clone(),
                            grass::Meadow::new(
                                &self.device,
                                &self.passes.roots,
                                &self.targets.floor,
                                mesh,
                                field,
                            ),
                        );
                    }
                    self.meadows
                        .get_mut(&key)
                        .unwrap()
                        .paint(&self.queue, item.layer.as_ref());
                    grass_draws.push((key, (start + offset) as u32, material));
                }
            }
            if ordered_items[start].appearance.material.as_deref() != Some("terrain:grass") {
                draws.push((mesh, material, start as u32..end as u32));
            }
            start = end;
        }
        if !self.meadows.is_empty() {
            let active = grass_draws
                .iter()
                .map(|(id, _, _)| id)
                .collect::<HashSet<_>>();
            self.meadows.retain(|id, _| active.contains(id));
        }
        uniforms.weather[3] = levels.first().copied().unwrap_or_default();
        // Keep a single mirror target and reuse it for lakes at other altitudes.
        let heights = (levels.len() > 1).then(|| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("reflection heights"),
                    contents: bytemuck::cast_slice(&levels),
                    usage: wgpu::BufferUsages::COPY_SRC,
                })
        });
        self.queue
            .write_buffer(&self.frame_uniforms, 0, bytemuck::bytes_of(&uniforms));
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                bail!("Vulkan surface acquisition failed validation")
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mesh frame commands"),
            });
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: ui.pixels_per_point,
        };
        let ui_command_buffers = self.ui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &ui.paint_jobs,
            &screen_descriptor,
        );
        #[derive(PartialEq, Copy, Clone)]
        enum Stage {
            Shadow,
            Mirror,
            CameraFeed,
            Opaque,
            Blades,
            Water,
        }
        use Stage::*;
        let t = &self.targets;
        self.passes.atmosphere(&mut encoder, t);
        let feeds = self
            .feeds
            .values()
            .map(|feed| {
                let [width, height] = feed.size;
                let mut u = frame_uniforms(
                    feed.camera,
                    RenderViewport {
                        x: 0,
                        y: 0,
                        width,
                        height,
                    }
                    .uniform(feed.size, uniforms.viewport[3]),
                    false,
                    false,
                    lighting,
                    false,
                );
                if self.static_sky {
                    u.sky[3] = 0.;
                }
                u.lights = uniforms.lights;
                u.blockers = uniforms.blockers;
                u.projection[3] = uniforms.projection[3];
                self.queue
                    .write_buffer(&feed.uniforms, 0, bytemuck::bytes_of(&u));
                (
                    feed,
                    create_scene_bind_group(
                        &self.device,
                        &self.bind_group_layout,
                        &feed.uniforms,
                        &self.instance_buffer,
                    ),
                )
            })
            .collect::<Vec<_>>();
        let stages = [(Shadow, 0)]
            .into_iter()
            .chain((0..feeds.len()).map(|i| (CameraFeed, i)))
            .chain([(Opaque, 0)])
            .chain((!grass_draws.is_empty()).then_some((Blades, 0)))
            .chain((0..levels.len()).flat_map(|i| [(Mirror, i), (Water, i)]));
        for (stage, level) in stages {
            let shadow = stage == Shadow;
            if stage == Blades && lighting.grass_blend > 0. {
                encoder.copy_texture_to_texture(
                    t.color.texture().as_image_copy(),
                    t.floor.texture().as_image_copy(),
                    t.color.texture().size(),
                );
            }
            let mirror = stage == Mirror;
            let water = stage == Water;
            if shadow && lighting.shadow <= 0. || mirror && lighting.reflections <= 0. {
                continue;
            }
            if mirror {
                if level > 0
                    && let Some(src) = &heights
                {
                    let offset = std::mem::offset_of!(FrameUniforms, weather) as u64 + 12;
                    encoder.copy_buffer_to_buffer(
                        src,
                        4 * level as u64,
                        &self.frame_uniforms,
                        offset,
                        4,
                    );
                }
                let mut sky = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("reflected sky"),
                    color_attachments: &[Some(passes::attachment(&t.mirror))],
                    ..Default::default()
                });
                sky.set_pipeline(&self.passes.mirror_sky);
                sky.set_bind_group(0, &self.bind_group, &[]);
                sky.draw(0..3, 0..1);
            }
            if water && level == 0 {
                for (src, dst) in [(&t.color, &t.floor), (&t.depth, &t.floor_depth)] {
                    encoder.copy_texture_to_texture(
                        src.texture().as_image_copy(),
                        dst.texture().as_image_copy(),
                        src.texture().size(),
                    );
                }
            }
            let feed = (stage == CameraFeed).then(|| &feeds[level]);
            let multi = t
                .multi
                .as_ref()
                .filter(|_| !mirror && !shadow && feed.is_none());
            let mut color = passes::attachment(if let Some((f, _)) = feed {
                &f.color
            } else if mirror {
                &t.mirror
            } else {
                multi.map_or(&t.color, |m| &m.color)
            });
            if feed.is_some() {
                let [r, g, b] = lighting.sky;
                color.ops.load = wgpu::LoadOp::Clear(wgpu::Color {
                    r: r as f64,
                    g: g as f64,
                    b: b as f64,
                    a: 1.,
                });
            }
            color.resolve_target = multi.map(|_| &t.color);
            if water || mirror || stage == Blades {
                color.ops.load = wgpu::LoadOp::Load;
            }
            let colors = [Some(color)];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(match stage {
                    CameraFeed => "Camera render texture",
                    Shadow => "sun depth",
                    Mirror => "reflected scene",
                    Opaque => "HDR scene",
                    Blades => "grass",
                    Water => "transparent water",
                }),
                color_attachments: if shadow { &[] } else { &colors },
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: match stage {
                        CameraFeed => &feeds[level].0.depth,
                        Shadow => &self.passes.shadow,
                        Mirror => &t.mirror_depth,
                        _ => multi.map_or(&t.depth, |m| &m.depth),
                    },
                    depth_ops: Some(wgpu::Operations {
                        load: if water || stage == Blades {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(1.)
                        },
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, feed.map_or(&self.bind_group, |(_, g)| g), &[]);
            if !shadow {
                pass.set_bind_group(2, &self.passes.shadows, &[]);
            }
            if water {
                pass.set_bind_group(3, &t.water, &[]);
            }
            for (mesh, material, range) in &draws {
                if stage == Blades
                    || (material.surface == Surface::Water) != water
                    || water
                        && self.last_instances[range.start as usize].position[1] != levels[level]
                {
                    continue;
                }
                let item = ordered_items[range.start as usize];
                if feed.is_some() && material.feed {
                    continue;
                }
                let indices = item
                    .appearance
                    .section
                    .map_or(0..mesh.index_count, |[start, count]| start..start + count);
                if indices.end > mesh.index_count {
                    continue;
                }
                if shadow && !item.appearance.cast_shadow {
                    continue;
                }
                let layer = item.layer.as_ref();
                if let Some(l) = layer {
                    if stage != Opaque {
                        continue;
                    }
                    pass.set_bind_group(3, self.overlays.get(item.id, l.slot), &[]);
                }
                pass.set_pipeline(if layer.is_some() {
                    material
                        .overlay
                        .as_ref()
                        .unwrap_or(&self.passes.overlay)
                        .get(multi.is_some())
                } else if mirror {
                    material.mirror.as_ref().unwrap_or(&self.passes.mirror)
                } else if water {
                    material
                        .pipeline
                        .as_ref()
                        .unwrap_or(&self.passes.water)
                        .get(multi.is_some())
                } else if shadow {
                    material.shadow.as_ref().unwrap_or(&self.passes.depth)
                } else {
                    material
                        .pipeline
                        .as_ref()
                        .unwrap_or(&self.passes.solid)
                        .get(multi.is_some())
                });
                pass.set_bind_group(1, &material.group, &[]);
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                if stage == Opaque || shadow {
                    let mut first = range.start;
                    for i in range.clone() {
                        let mask = hidden[i as usize];
                        let culled = if shadow { mask.shadow } else { mask.view };
                        if culled {
                            if first < i {
                                self.mesh_draws += 1;
                                pass.draw_indexed(indices.clone(), 0, first..i);
                            }
                            first = i + 1;
                        }
                    }
                    if first < range.end {
                        self.mesh_draws += 1;
                        pass.draw_indexed(indices.clone(), 0, first..range.end);
                    }
                } else {
                    self.mesh_draws += 1;
                    pass.draw_indexed(indices.clone(), 0, range.clone());
                }
            }
            if stage == Blades {
                for (id, index, material) in &grass_draws {
                    if hidden[*index as usize].grass {
                        continue;
                    }
                    pass.set_pipeline(
                        material
                            .blades
                            .as_ref()
                            .unwrap_or(&self.passes.blades)
                            .get(multi.is_some()),
                    );
                    let meadow = &self.meadows[id];
                    pass.set_bind_group(1, &material.group, &[]);
                    pass.set_bind_group(3, &meadow.group, &[]);
                    pass.draw(0..meadow.vertices, *index..*index + 1);
                }
            }
            if (water && level + 1 == levels.len()
                || stage
                    == (if grass_draws.is_empty() {
                        Opaque
                    } else {
                        Blades
                    })
                    && levels.is_empty())
                && ui.viewport_debug.show_wireframe
            {
                pass.set_pipeline(self.passes.wire.get(multi.is_some()));
                for (mesh, material, range) in &draws {
                    pass.set_bind_group(1, &material.group, &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_index_buffer(
                        mesh.wireframe_index_buffer.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    self.mesh_draws += 1;
                    pass.draw_indexed(0..mesh.wireframe_index_count, 0, range.clone());
                }
            }
            if (water && level + 1 == levels.len())
                || (levels.is_empty()
                    && stage
                        == if grass_draws.is_empty() {
                            Opaque
                        } else {
                            Blades
                        })
            {
                if self.particles.active() {
                    pass.set_pipeline(self.passes.background.get(multi.is_some()));
                    pass.set_bind_group(1, &t.effects, &[]);
                    pass.draw(0..3, 0..1);
                }
                self.particles
                    .draw(&mut pass, &self.passes, multi.is_some());
            }
            drop(pass);
            if let Some(ms) = multi.filter(|_| stage != Opaque || grass_draws.is_empty()) {
                let mut resolve = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Resolve depth"),
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &t.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                resolve.set_pipeline(&self.passes.resolve);
                resolve.set_bind_group(0, &ms.input, &[]);
                resolve.draw(0..3, 0..1);
            }
        }
        self.passes
            .finish(&mut encoder, &self.targets, &view, &viewport);
        let mut readback = None;
        if let Some((name, false)) = capture {
            readback = Some((
                name,
                capture::Capture::record(&self.device, &mut encoder, &frame.texture, &viewport)?,
            ));
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("engine editor UI pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.ui_renderer.render(
                &mut pass.forget_lifetime(),
                &ui.paint_jobs,
                &screen_descriptor,
            );
        }
        if let Some((name, true)) = capture {
            let full = RenderViewport {
                x: 0,
                y: 0,
                width: self.config.width,
                height: self.config.height,
            };
            readback = Some((
                name,
                capture::Capture::record(&self.device, &mut encoder, &frame.texture, &full)?,
            ));
        }
        self.queue
            .submit(ui_command_buffers.into_iter().chain([encoder.finish()]));
        for texture_id in self.pending_texture_frees.drain() {
            self.ui_renderer.free_texture(&texture_id);
        }
        self.queue.present(frame);
        if let Some((name, image)) = readback {
            image.save(&self.device, name)?;
        }
        Ok(true)
    }

    fn ensure_instance_capacity(&mut self, required: usize) -> Result<()> {
        if required <= self.instance_capacity
            && self.instance_capacity <= required.max(16).saturating_mul(4)
        {
            return Ok(());
        }

        let stride = size_of::<InstanceUniforms>() as u64;
        let required = required.max(1);
        let max_binding_size = self.device.limits().max_storage_buffer_binding_size;
        let required_size = (required as u64)
            .checked_mul(stride)
            .context("scene instance buffer size overflowed")?;
        if required_size > max_binding_size {
            bail!("scene requires more instance data than the GPU storage-buffer limit");
        }

        let preferred_capacity = required.checked_next_power_of_two().unwrap_or(required);
        let preferred_size = (preferred_capacity as u64)
            .checked_mul(stride)
            .context("scene instance buffer size overflowed")?;
        let capacity = if preferred_size <= max_binding_size {
            preferred_capacity
        } else {
            required
        };
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh instance transforms"),
            size: (capacity as u64) * stride,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.bind_group = create_scene_bind_group(
            &self.device,
            &self.bind_group_layout,
            &self.frame_uniforms,
            &buffer,
        );
        self.last_instances.clear();
        self.instance_buffer = buffer;
        self.instance_capacity = capacity;
        Ok(())
    }

    fn update_dynamic_meshes(&mut self, items: &[EngineRenderItem]) -> Result<()> {
        let mut active = HashSet::new();
        for item in items {
            let Some(source) = &item.mesh_data else {
                continue;
            };
            if !item.mesh_kind.starts_with("runtime:") {
                bail!("runtime mesh data must use a runtime mesh key");
            }
            active.insert(item.mesh_kind.as_str());
            if let Some(current) = self.meshes.get_mut(&item.mesh_kind)
                && (Arc::ptr_eq(&current.source, source)
                    || (current.source.vertices.len() == source.vertices.len()
                        && current.source.indices == source.indices))
            {
                if !Arc::ptr_eq(&current.source, source) {
                    let vertices = upload_vertices(source);
                    if let Some(range) = changed_span(&current.upload, &vertices) {
                        self.queue.write_buffer(
                            &current.vertex_buffer,
                            (range.start * size_of::<UploadVertex>()) as u64,
                            bytemuck::cast_slice(&vertices[range]),
                        );
                        current.upload = vertices;
                        current.bounds = visibility::Bounds::new(source);
                    }
                    current.source = source.clone();
                }
                continue;
            }
            let gpu_mesh = create_gpu_mesh(&self.device, source.clone())?;
            self.meshes.insert(item.mesh_kind.clone(), gpu_mesh);
        }
        self.meshes
            .retain(|key, _| !key.starts_with("runtime:") || active.contains(key.as_str()));
        Ok(())
    }
}

// A single coalesced interval avoids both tiny writes and re-uploading unchanged tails.
fn changed_span<T: PartialEq>(old: &[T], new: &[T]) -> Option<std::ops::Range<usize>> {
    if new.is_empty() {
        return None;
    }
    if old.len() != new.len() {
        return Some(0..new.len());
    }
    let mut pairs = old.iter().zip(new);
    let start = pairs.position(|(a, b)| a != b)?;
    let end = pairs
        .rposition(|(a, b)| a != b)
        .map_or(start + 1, |last| start + 2 + last);
    Some(start..end)
}

fn create_scene_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    frame_uniforms: &wgpu::Buffer,
    instance_buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mesh scene bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: instance_buffer.as_entire_binding(),
            },
        ],
    })
}

fn frame_uniforms(
    camera: EngineCamera,
    viewport: [f32; 4],
    normals: bool,
    selection: bool,
    l: Lighting,
    srgb: bool,
) -> FrameUniforms {
    let vector = |[x, y, z]: [f32; 3], w| [x, y, z, w];
    FrameUniforms {
        viewport,
        camera_position: vector(camera.position, camera.ortho as u8 as f32),
        camera_orientation: [
            camera.yaw,
            camera.pitch,
            camera.vertical_fov_radians,
            camera.roll,
        ],
        debug_flags: [normals as u32, selection as u32, srgb as u32, l.aa as u32],
        sun: vector(l.sun, l.intensity),
        sunlight: vector(l.sunlight, l.indirect),
        sky: vector(l.sky, l.clouds),
        haze: vector(l.haze, l.fog),
        effects: [l.ao, l.bloom, l.threshold, l.shadow],
        grade: [l.exposure, l.saturation, l.contrast, l.warmth],
        weather: [l.wind, l.stylize, l.shadow_range.max(1.), 0.],
        air: [l.haze_height.max(0.1), l.haze_base, l.haze_start, l.foam],
        ocean: [l.water_absorption, l.reflections, l.waves, l.caustics],
        bodies: [[0.; 4]; 16],
        meadow: [
            l.grass_height,
            l.flowers,
            0.,
            l.grass_render_distance.clamp(0.1, 8.),
        ],
        projection: [camera.near, camera.far, camera.ortho_factor(), 0.],
        lights: Default::default(),
        blockers: Default::default(),
        post: [0.; 4],
        grass_options: [
            l.grass_blend.clamp(0., 1.),
            l.grass_variation.clamp(0., 1.),
            l.grass_density,
            0.,
        ],
    }
}

pub struct RenderViewport {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl RenderViewport {
    pub fn size(&self) -> [u32; 2] {
        [self.width, self.height]
    }

    // Project for the displayed aspect ratio, sample textures in render pixels.
    fn uniform(&self, [width, height]: [u32; 2], time: f32) -> [f32; 4] {
        [
            self.width as f32 / self.height as f32,
            width as f32,
            height as f32,
            time,
        ]
    }

    fn new(rect: egui::Rect, pixels_per_point: f32, target_width: u32, target_height: u32) -> Self {
        let x = (rect.min.x * pixels_per_point)
            .floor()
            .clamp(0.0, target_width.saturating_sub(1) as f32) as u32;
        let y = (rect.min.y * pixels_per_point)
            .floor()
            .clamp(0.0, target_height.saturating_sub(1) as f32) as u32;
        let right = (rect.max.x * pixels_per_point)
            .ceil()
            .clamp(x as f32, target_width as f32) as u32;
        let bottom = (rect.max.y * pixels_per_point)
            .ceil()
            .clamp(y as f32, target_height as f32) as u32;
        Self {
            x,
            y,
            width: right.saturating_sub(x).max(1),
            height: bottom.saturating_sub(y).max(1),
        }
    }
}

impl FrameUniforms {
    fn collect_lights(
        &mut self,
        scene: &[crate::script::SceneEntity],
        items: &[EngineRenderItem],
        meshes: &HashMap<String, GpuMesh>,
    ) {
        let pack = |v: [f32; 3], w| [v[0], v[1], v[2], w];
        let mut shadow = false;
        for (out, e) in self.lights.iter_mut().zip(
            scene
                .iter()
                .filter(|e| e.components.light.is_some() && crate::project::visible(scene, e)),
        ) {
            let l = e.components.light.as_ref().unwrap();
            *out = [
                pack(e.transform.position, l.range),
                pack(
                    crate::ui::rotate_euler([0., 0., 1.], e.transform.rotation),
                    match l.kind.as_str() {
                        "Directional" => -2.,
                        "Spot" => (l.angle.to_radians() * 0.5).cos(),
                        _ => -1.,
                    },
                ),
                pack(l.color, l.intensity),
                [l.shadows as u8 as f32, 0., 0., 0.],
            ];
            shadow |= l.shadows;
            self.projection[3] += 1.;
        }
        if !shadow {
            return;
        }
        for (out, item) in self.blockers.iter_mut().zip(
            items
                .iter()
                .filter(|i| i.appearance.cast_shadow && i.layer.is_none() && !i.decal),
        ) {
            let Some(mesh) = meshes.get(&item.mesh_kind) else {
                continue;
            };
            let bounds = mesh.bounds;
            let t = item.transform;
            let offset = crate::ui::rotate_euler(
                std::array::from_fn(|i| (bounds.lo[i] + bounds.hi[i]) * 0.5 * t.scale[i]),
                t.rotation,
            );
            out[0] = pack(
                std::array::from_fn(|i| t.position[i] + offset[i]),
                if item.mesh_kind == "sphere" { 2. } else { 1. },
            );
            for i in 0..3 {
                let mut axis = [0.; 3];
                axis[i] = 1.;
                out[1 + i] = pack(
                    crate::ui::rotate_euler(axis, t.rotation),
                    (bounds.hi[i] - bounds.lo[i]) * 0.5 * t.scale[i].abs(),
                );
            }
        }
    }
}
fn instance_uniforms(item: &EngineRenderItem, selected: bool) -> InstanceUniforms {
    let transform = item.transform;
    let [r, g, b] = item.appearance.tint;
    InstanceUniforms {
        tint: [r, g, b, selected as u8 as f32],
        position: [
            transform.position[0],
            transform.position[1],
            transform.position[2],
            item.decal as u8 as f32,
        ],
        rotation: [
            transform.rotation[0],
            transform.rotation[1],
            transform.rotation[2],
            item.appearance.receive_shadow as u8 as f32,
        ],
        scale: [
            transform.scale[0],
            transform.scale[1],
            transform.scale[2],
            item.appearance.opacity,
        ],
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct UploadVertex {
    vertex: MeshVertexData,
    direction: [f32; 3],
    sample: [f32; 2],
}

// Keep authored shading normals and UVs. Only displacement uses a welded
// direction and one representative UV across hard edges and texture islands.
fn upload_vertices(mesh: &MeshData) -> Vec<UploadVertex> {
    let key = |v: &MeshVertexData| v.position.map(|x| (x as f64 * 1_000_000.).round() as i64);
    let mut seams = std::collections::HashMap::with_capacity(mesh.vertices.len());
    for v in &mesh.vertices {
        let (_, sum, _) = seams.entry(key(v)).or_insert((v.position, [0f32; 3], v.uv));
        for (dst, n) in sum.iter_mut().zip(v.normal) {
            *dst += n;
        }
    }
    mesh.vertices
        .iter()
        .map(|&vertex| {
            let (position, n, sample) = seams[&key(&vertex)];
            let len = n.iter().map(|x| x * x).sum::<f32>().sqrt();
            let direction = if len > 1e-6 {
                n.map(|x| x / len)
            } else {
                [0.; 3]
            };
            UploadVertex {
                vertex: MeshVertexData { position, ..vertex },
                direction,
                sample,
            }
        })
        .collect()
}
#[test]
fn displacement_is_continuous_across_cube_edges() {
    let mesh = crate::geometry::primitive_geometry("cube").unwrap();
    let stream = upload_vertices(&mesh);
    for a in &stream {
        for b in &stream {
            if a.vertex.position == b.vertex.position {
                assert_eq!(a.direction, b.direction);
                assert_eq!(a.sample, b.sample);
            }
        }
    }
}
fn create_gpu_mesh(device: &wgpu::Device, source: Arc<MeshData>) -> Result<GpuMesh> {
    source.validate()?;

    let wireframe_indices = wireframe_indices(&source.indices);
    let upload = upload_vertices(&source);
    Ok(GpuMesh {
        bounds: visibility::Bounds::new(&source),
        vertex_buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh vertices"),
            contents: bytemuck::cast_slice(&upload),
            usage: wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST,
        }),
        upload,
        index_buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh indices"),
            contents: bytemuck::cast_slice(&source.indices),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        }),
        index_count: u32::try_from(source.indices.len()).context("mesh index count overflowed")?,
        wireframe_index_buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh wireframe indices"),
            contents: bytemuck::cast_slice(&wireframe_indices),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        }),
        wireframe_index_count: u32::try_from(wireframe_indices.len())
            .context("mesh wireframe index count overflowed")?,
        source,
    })
}

fn wireframe_indices(indices: &[u32]) -> Vec<u32> {
    let mut seen_edges = HashSet::new();
    let mut wireframe = Vec::new();
    for triangle in indices.as_chunks::<3>().0 {
        for (start, end) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
            let edge = if start < end {
                (start, end)
            } else {
                (end, start)
            };
            if seen_edges.insert(edge) {
                wireframe.extend([start, end]);
            }
        }
    }
    wireframe
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builtin_cube_geometry() -> (Vec<MeshVertexData>, Vec<u32>) {
        let cube = crate::geometry::primitive_geometry("cube").unwrap();
        (cube.vertices, cube.indices)
    }
    #[test]
    fn builtin_cube_has_separate_flat_normals_for_each_face() {
        let (vertices, indices) = builtin_cube_geometry();

        assert_eq!(vertices.len(), 24);
        assert_eq!(indices.len(), 36);
        let (faces, remainder) = vertices.as_chunks::<4>();
        assert!(remainder.is_empty());
        for face in faces {
            for vertex in face {
                assert_eq!(vertex.normal, face[0].normal);
                let normal_position = vertex
                    .normal
                    .iter()
                    .zip(vertex.position)
                    .map(|(normal, position)| normal * position)
                    .sum::<f32>();
                assert_eq!(normal_position, 1.0);
            }
        }
    }

    #[test]
    fn wireframe_index_list_contains_each_triangle_edge_once() {
        let (_, indices) = builtin_cube_geometry();

        let wireframe = wireframe_indices(&indices);

        assert_eq!(wireframe.len(), 60);
        assert!(wireframe.iter().all(|index| *index < 24));
    }

    #[test]
    fn selection_mask_is_per_instance_for_every_mesh() {
        for kind in ["cube", "asset:MonkeyHead.obj", "runtime:12"] {
            let item = EngineRenderItem {
                layer: None,
                decal: false,
                id: 12,
                mesh_kind: kind.into(),
                mesh_data: None,
                appearance: Default::default(),
                transform: Default::default(),
            };
            assert_eq!(instance_uniforms(&item, true).tint[3], 1.);
            assert_eq!(instance_uniforms(&item, false).tint[3], 0.);
        }
    }

    #[test]
    fn render_viewport_uses_the_editor_view_and_clips_to_the_target() {
        let viewport = RenderViewport::new(
            egui::Rect::from_min_max(egui::pos2(220.0, 38.0), egui::pos2(690.0, 640.0)),
            1.0,
            960,
            640,
        );
        assert_eq!(viewport.x, 220);
        assert_eq!(viewport.y, 38);
        assert_eq!(viewport.width, 470);
        assert_eq!(viewport.height, 602);

        let high_dpi = RenderViewport::new(
            egui::Rect::from_min_max(egui::pos2(220.0, 38.0), egui::pos2(690.0, 640.0)),
            2.0,
            960,
            640,
        );
        assert_eq!(high_dpi.width, 520);
        assert_eq!(high_dpi.height, 564);
        assert_eq!(
            high_dpi.uniform([320, 180], 2.0),
            [520.0 / 564.0, 320.0, 180.0, 2.0]
        );
        assert_eq!(high_dpi.size(), [520, 564]);
    }
}
