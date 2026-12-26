#[cfg(test)]
use crate::geometry::primitive_geometry;
use crate::{geometry::MeshData, renderer::EngineTransform};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{collections::HashMap, sync::Arc};
use swc::config::Options;
use swc::{Compiler, HandlerOpts, try_with_handler};
use swc_common::{FileName, GLOBALS, Globals, SourceMap};

const SCRIPT_API: &str = include_str!("script_api.js");
static V8_INITIALIZATION: std::sync::Once = std::sync::Once::new();

#[derive(Serialize, Deserialize)]
pub struct Transition {
    pub name: String,
    pub params: serde_json::Value,
    pub switched: bool,
}
#[derive(Deserialize)]
pub struct PostChange {
    pub source: Option<String>,
    pub params: [f32; 4],
}
#[derive(Deserialize)]
pub struct Controls {
    pub size: Option<[u32; 2]>,
    pub render_size: Option<[u32; 2]>,
    pub fullscreen: Option<bool>,
    pub title: Option<String>,
    pub clipboard: Option<String>,
    pub post: Option<PostChange>,
    pub locked: bool,
    pub visible: bool,
    pub rumble: Vec<(u32, u16, u16, u32)>,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            size: None,
            render_size: None,
            fullscreen: None,
            title: None,
            clipboard: None,
            post: None,
            locked: false,
            visible: true,
            rumble: vec![],
        }
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct DebugLine {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub color: [u8; 4],
}
// Decode once into the boundary types. Keep scene files independent of the wire format.
#[derive(Deserialize)]
struct Snapshot {
    streaming: bool,
    controls: Controls,
    shaders: HashMap<String, crate::material::Material>,
    graphs: std::collections::BTreeMap<String, crate::node_image::Graph>,
    request: Option<Transition>,
    items: Vec<SnapshotItem>,
}
#[derive(Deserialize)]
struct SnapshotItem {
    id: u32,
    name: String,
    enabled: bool,
    mesh: Option<String>,
    primitive: Option<String>,
    geometry: Option<u32>,
    appearance: Appearance,
    camera: Option<CameraSettings>,
    #[serde(rename = "isCamera")]
    is_camera: bool,
    scripts: Vec<SceneScript>,
    position: [f32; 3],
    rotation: [f32; 3],
    scale: [f32; 3],
    components: Option<crate::project::Components>,
    #[serde(default)]
    reuse: bool,
}
pub struct GameRuntime {
    component_cache: HashMap<u32, crate::project::Components>,
    pub controls: Controls,
    isolate: v8::OwnedIsolate,
    context: v8::Global<v8::Context>,
    mesh_cache: HashMap<u32, Arc<MeshData>>,
    pub streaming: bool,
    pub shaders: HashMap<String, crate::material::Material>,
    pub request: Option<Transition>,
    pub graphs: std::collections::BTreeMap<String, crate::node_image::Graph>,
    resolution: [u32; 2],
    source_path: PathBuf,
    source_map: Option<swc::sourcemap::SourceMap>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub submeshes: Vec<Section>,
    #[serde(skip)]
    pub section: Option<[u32; 2]>,
    pub opacity: f32,
    pub visible: bool,
    pub cast_shadow: bool,
    pub receive_shadow: bool,
    pub render_layer: i32,
    pub render_order: i32,
    pub tint: [f32; 3],
    pub material: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Section {
    pub start: u32,
    pub count: u32,
    pub material: Option<String>,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            tint: [1.0; 3],
            submeshes: vec![],
            section: None,
            opacity: 1.,
            visible: true,
            cast_shadow: true,
            receive_shadow: true,
            render_layer: 0,
            render_order: 0,
            material: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum Projection {
    #[default]
    Perspective,
    Orthographic,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CameraSettings {
    pub target: Option<[u32; 2]>,
    pub near: f32,
    pub far: f32,
    pub orthographic_size: f32,
    pub fov: f32,
    pub mode: Projection,
    pub active: bool,
    pub frozen: bool,
    pub position: [f32; 3],
    pub rotation: [f32; 3],
}
impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            fov: 45.,
            target: None,
            near: 0.1,
            far: 1000.,
            orthographic_size: 0.,
            mode: Projection::Perspective,
            active: false,
            frozen: false,
            position: [0.; 3],
            rotation: [0.; 3],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneEntity {
    #[serde(default)]
    pub components: crate::project::Components,
    pub id: u32,
    pub name: String,
    pub enabled: bool,
    pub mesh_kind: Option<String>,
    pub mesh_primitive: Option<String>,
    #[serde(skip)]
    pub mesh_data: Option<Arc<MeshData>>,
    pub appearance: Appearance,
    pub camera: CameraSettings,
    pub is_camera: bool,
    pub scripts: Vec<SceneScript>,
    #[serde(default)]
    pub transform: EngineTransform,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneScript {
    pub name: String,
    pub properties: Vec<SceneProperty>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneProperty {
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub options: serde_json::Value,
    pub name: String,
    #[serde(alias = "type")]
    pub property_type: String,
    pub value: serde_json::Value,
}

#[derive(Clone, Debug)]
pub struct RuntimeDebugState {
    pub resources: Vec<(String, u64, f64)>,
    pub heap: [usize; 3],
    pub lines: Vec<DebugLine>,
    pub enabled: bool,
    pub console_lines: Vec<ConsoleEntry>,
    pub show_wireframe: bool,
    pub show_normals: bool,
    pub show_colliders: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct ConsoleEntry {
    pub message: String,
    pub severity: ConsoleSeverity,
    pub timestamp: String,
    pub source: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub details: Option<String>,
}

impl Default for RuntimeDebugState {
    fn default() -> Self {
        Self {
            resources: Vec::new(),
            heap: Default::default(),
            enabled: true,
            lines: Vec::new(),
            console_lines: Vec::new(),
            show_wireframe: false,
            show_normals: false,
            show_colliders: false,
        }
    }
}

fn game_source(path: &Path) -> Result<String> {
    // An empty checkout is a usable editor and Play session.
    if path == crate::project::root().join("src/game.ts") && !path.try_exists()? {
        return Ok(String::new());
    }
    std::fs::read_to_string(path)
        .with_context(|| format!("failed to read game script {}", path.display()))
}
impl GameRuntime {
    pub fn inspect_scripts(path: &Path) -> Result<Vec<SceneScript>> {
        let source = game_source(path)?;
        let transpiled = transpile_typescript(&source, path)?;

        initialize_v8();
        let mut isolate = v8::Isolate::new(Default::default());
        let context = compile_context(&mut isolate, &transpiled.code, path)?;
        let mut runtime = Self {
            isolate,
            context,
            mesh_cache: HashMap::new(),
            component_cache: HashMap::new(),
            controls: Default::default(),
            streaming: true,
            shaders: Default::default(),
            request: None,
            graphs: Default::default(),
            resolution: [0, 0],
            source_path: path.to_owned(),
            source_map: transpiled.source_map,
        };
        let json = runtime
            .invoke_host("inspectScripts", None, true)?
            .context("script inspection did not return script definitions")?;
        let definitions: serde_json::Value =
            serde_json::from_str(&json).context("engine returned invalid script definitions")?;
        let definitions = definitions
            .as_array()
            .context("script definitions must be an array")?;

        definitions
            .iter()
            .enumerate()
            .map(|(index, definition)| {
                let name = definition
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .with_context(|| format!("script definition {index} has no name"))?
                    .to_owned();
                let properties = definition
                    .get("properties")
                    .and_then(serde_json::Value::as_array)
                    .with_context(|| {
                        format!("script definition {index} has no property list")
                    })?
                    .iter()
                    .enumerate()
                    .map(|(property_index, property)| {
                        Ok(SceneProperty {
                            options:property["options"].clone(),
                            name: property
                                .get("name")
                                .and_then(serde_json::Value::as_str)
                                .with_context(|| {
                                    format!(
                                        "script definition {index} property {property_index} has no name"
                                    )
                                })?
                                .to_owned(),
                            property_type: property
                                .get("type")
                                .and_then(serde_json::Value::as_str)
                                .with_context(|| {
                                    format!(
                                        "script definition {index} property {property_index} has no type"
                                    )
                                })?
                                .to_owned(),
                            value: property
                                .get("value")
                                .cloned()
                                .with_context(|| {
                                    format!(
                                        "script definition {index} property {property_index} has no value"
                                    )
                                })?,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(SceneScript { name, properties })
            })
            .collect()
    }

    #[cfg(test)]
    pub fn load(path: &Path, editor_scene: &[SceneEntity]) -> Result<(Self, Vec<SceneEntity>)> {
        let meshes = ["cube", "torus", "cylinder", "sphere", "plane"]
            .into_iter()
            .map(|primitive| Ok((primitive.to_owned(), primitive_geometry(primitive)?)))
            .collect::<Result<HashMap<_, _>>>()?;
        Self::load_with_mesh_library(path, editor_scene, &meshes, [960, 640])
    }

    #[cfg(test)]
    pub fn load_with_mesh_library(
        path: &Path,
        editor_scene: &[SceneEntity],
        mesh_library: &HashMap<String, MeshData>,
        resolution: [u32; 2],
    ) -> Result<(Self, Vec<SceneEntity>)> {
        Self::start(
            path,
            editor_scene,
            mesh_library,
            resolution,
            "",
            &serde_json::json!({"name":"Default","settings":{}}),
            WindowInfo {
                width: resolution[0],
                height: resolution[1],
                pixel_density: 1.,
                ..Default::default()
            },
        )
    }
    pub fn start(
        path: &Path,
        editor_scene: &[SceneEntity],
        mesh_library: &HashMap<String, MeshData>,
        resolution: [u32; 2],
        name: &str,
        play_context: &serde_json::Value,
        window: WindowInfo,
    ) -> Result<(Self, Vec<SceneEntity>)> {
        let source = game_source(path)?;
        let transpiled = transpile_typescript(&source, path)?;
        initialize_v8();
        let mut isolate = v8::Isolate::new(Default::default());
        let context = compile_context(&mut isolate, &transpiled.code, path)?;
        let mut runtime = Self {
            isolate,
            context,
            mesh_cache: HashMap::new(),
            component_cache: HashMap::new(),
            controls: Default::default(),
            streaming: true,
            shaders: Default::default(),
            request: None,
            graphs: Default::default(),
            resolution: [0, 0],
            source_path: path.to_owned(),
            source_map: transpiled.source_map,
        };
        runtime.isolate.set_slot(SceneScope(name.to_owned()));
        runtime.isolate.set_slot(crate::web::Network::default());
        runtime.window_info(window);
        runtime.set_mesh_library(mesh_library)?;
        runtime.invoke_host(
            "transition",
            Some(HostArgument::String(
                &serde_json::json!({"name":name,"context":play_context}).to_string(),
            )),
            false,
        )?;
        runtime.set_scene(editor_scene, mesh_library)?;
        runtime.set_resolution(resolution[0], resolution[1])?;
        runtime.invoke_host("bootstrap", None, false)?;
        let entities = runtime.read_scene_entities()?;
        Ok((runtime, entities))
    }

    pub fn reload(&mut self) -> Result<()> {
        let text = game_source(&self.source_path)?;
        let compiled = transpile_typescript(&text, &self.source_path)?;
        let source = serde_json::json!({"source":compiled.code,"file":self.source_path});
        if self
            .invoke_host(
                "reload",
                Some(HostArgument::String(&source.to_string())),
                true,
            )?
            .as_deref()
            == Some("true")
        {
            self.source_map = compiled.source_map;
        }
        Ok(())
    }
    pub fn widget(&mut self, id: u32, key: &str, value: &serde_json::Value) -> Result<()> {
        self.invoke_host(
            "click",
            Some(HostArgument::String(&serde_json::to_string(&(
                id, key, value,
            ))?)),
            false,
        )?;
        Ok(())
    }
    pub fn click(&mut self, id: u32, key: &str) -> Result<()> {
        self.invoke_host(
            "click",
            Some(HostArgument::String(&serde_json::to_string(&(id, key))?)),
            false,
        )?;
        Ok(())
    }
    pub fn failure(&mut self, text: &str) -> Result<()> {
        self.invoke_host("failure", Some(HostArgument::String(text)), false)?;
        Ok(())
    }
    pub fn switch(
        &mut self,
        info: &Transition,
        entities: &[SceneEntity],
        meshes: &HashMap<String, MeshData>,
    ) -> Result<()> {
        self.shutdown()?;
        self.isolate.set_slot(SceneScope(info.name.clone()));
        self.set_mesh_library(meshes)?;
        self.invoke_host(
            "transition",
            Some(HostArgument::String(&serde_json::to_string(info)?)),
            false,
        )?;
        self.set_scene(entities, meshes)?;
        self.invoke_host("bootstrap", None, false)?;
        Ok(())
    }
    pub fn audio_ended(&mut self, ids: &[u32]) -> Result<()> {
        self.invoke_host(
            "audioEnded",
            Some(HostArgument::String(&serde_json::to_string(ids)?)),
            false,
        )?;
        Ok(())
    }
    pub fn window_info(&mut self, window: WindowInfo) {
        self.isolate.set_slot(window);
    }
    pub fn input(&mut self, events: &[serde_json::Value]) -> Result<()> {
        self.invoke_host(
            "input",
            Some(HostArgument::String(&serde_json::to_string(events)?)),
            false,
        )?;
        Ok(())
    }

    pub fn update_scripts(&mut self, delta_seconds: f64) -> Result<()> {
        if let Some(json) = self
            .isolate
            .get_slot_mut::<crate::web::Network>()
            .and_then(crate::web::Network::poll)
        {
            self.invoke_host("webEvents", Some(HostArgument::String(&json)), false)?;
        }
        self.invoke_host("update", Some(HostArgument::Number(delta_seconds)), false)?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn update(&mut self, delta_seconds: f64) -> Result<Vec<SceneEntity>> {
        self.update_scripts(delta_seconds)?;
        self.snapshot_scene()
    }

    pub fn snapshot_scene(&mut self) -> Result<Vec<SceneEntity>> {
        self.read_scene_entities()
    }

    pub fn debug_state(&mut self) -> Result<RuntimeDebugState> {
        self.profile_state(false)
    }
    pub fn profile_state(&mut self, profile: bool) -> Result<RuntimeDebugState> {
        let json = self
            .invoke_host(
                "debugState",
                Some(HostArgument::Number(if profile { 1. } else { 0. })),
                true,
            )?
            .context("runtime debug state did not return data")?;
        let state: serde_json::Value =
            serde_json::from_str(&json).context("runtime returned invalid debug state")?;
        let enabled = state
            .get("enabled")
            .and_then(serde_json::Value::as_bool)
            .context("runtime debug state has no enabled flag")?;
        let console_lines = state
            .get("consoleLines")
            .and_then(serde_json::Value::as_array)
            .context("runtime debug state has no console output")?
            .iter()
            .enumerate()
            .map(|(index, line)| {
                parse_console_entry(line, index, &self.source_path, self.source_map.as_ref())
            })
            .collect::<Result<Vec<_>>>()?;
        let show_wireframe = state
            .get("showWireframe")
            .and_then(serde_json::Value::as_bool)
            .context("runtime debug state has no wireframe setting")?;
        let show_normals = state
            .get("showNormals")
            .and_then(serde_json::Value::as_bool)
            .context("runtime debug state has no normals setting")?;
        Ok(RuntimeDebugState {
            resources: serde_json::from_value(state["resources"].clone())?,
            heap: if profile {
                let h = self.isolate.get_heap_statistics();
                [
                    h.used_heap_size(),
                    h.total_heap_size(),
                    serde_json::from_value(state["allocated"].clone())?,
                ]
            } else {
                [0; 3]
            },
            lines: serde_json::from_value(state["lines"].clone())?,
            enabled,
            console_lines,
            show_wireframe,
            show_normals,
            show_colliders: state["showColliders"]
                .as_bool()
                .context("missing collider toggle")?,
        })
    }

    pub fn set_viewport_debug(
        &mut self,
        show_wireframe: bool,
        show_normals: bool,
        show_colliders: bool,
    ) -> Result<()> {
        let serialized =
            serde_json::json!([show_wireframe, show_normals, show_colliders]).to_string();
        self.invoke_host(
            "setViewportDebug",
            Some(HostArgument::String(&serialized)),
            false,
        )?;
        Ok(())
    }

    pub fn execute_console(&mut self, line: &str) -> Result<()> {
        self.invoke_host("executeConsole", Some(HostArgument::String(line)), false)?;
        Ok(())
    }

    pub fn snapshot(&mut self) -> Result<Vec<SceneEntity>> {
        self.read_scene_entities()
    }

    pub fn shutdown(&mut self) -> Result<()> {
        self.invoke_host("shutdown", None, false)?;
        Ok(())
    }

    pub fn set_entity_state(&mut self, entity: &SceneEntity) -> Result<()> {
        validate_transform(entity.transform)?;
        let serialized = serde_json::json!({
            "id": entity.id, "components":entity.components,
            "name": entity.name, "appearance":entity.appearance, "camera":entity.camera,
            "enabled": entity.enabled,
            "scripts": Self::scripts_to_json(&entity.scripts),
            "position": entity.transform.position,
            "rotation": entity.transform.rotation,
            "scale": entity.transform.scale,
        })
        .to_string();
        self.invoke_host(
            "setEntityState",
            Some(HostArgument::String(&serialized)),
            false,
        )?;
        Ok(())
    }

    fn set_mesh_library(&mut self, mesh_library: &HashMap<String, MeshData>) -> Result<()> {
        // Send one compact string per source. V8 decodes streams only on first use.
        let sources = mesh_library
            .iter()
            .map(|(key, mesh)| Ok((key, mesh_json(mesh)?)))
            .collect::<Result<HashMap<_, _>>>()?;
        let serialized = serde_json::to_string(&sources)?;
        self.invoke_host(
            "setMeshLibrary",
            Some(HostArgument::String(&serialized)),
            false,
        )?;
        Ok(())
    }

    fn set_scene(
        &mut self,
        entities: &[SceneEntity],
        mesh_library: &HashMap<String, MeshData>,
    ) -> Result<()> {
        let mut ids = std::collections::HashSet::new();
        for entity in entities {
            validate_transform(entity.transform)?;
            if !ids.insert(entity.id) {
                bail!("editor scene contains duplicate entity id {}", entity.id);
            }
            if let Some(kind) = entity.mesh_kind.as_deref() {
                if !mesh_library.contains_key(kind) {
                    bail!("editor scene references unknown mesh `{kind}`");
                }
                if let Some(mesh) = &entity.mesh_data {
                    mesh.validate()?;
                }
            }
        }
        let serialized = serde_json::to_string(&Self::entities_to_json(entities))
            .context("failed to serialize editor scene")?;
        self.invoke_host("setScene", Some(HostArgument::String(&serialized)), false)?;
        Ok(())
    }

    fn read_scene_entities(&mut self) -> Result<Vec<SceneEntity>> {
        let json = self
            .invoke_host("snapshot", None, true)?
            .context("engine snapshot did not return scene entity data")?;
        let mut frame: Snapshot = serde_json::from_str(&json).context("invalid script snapshot")?;
        let mut active = std::collections::HashSet::new();
        let mut retained = std::collections::HashSet::new();
        let mut entities = Vec::with_capacity(frame.items.len());
        for item in frame.items {
            let camera = item.camera.unwrap_or_default();
            if !camera
                .position
                .iter()
                .chain(&camera.rotation)
                .all(|v| v.is_finite())
            {
                bail!("invalid camera on {}", item.name);
            }
            let mesh_data = if let Some(serial) = item.geometry {
                active.insert(serial);
                Some(
                    self.mesh_cache
                        .get(&serial)
                        .context("missing transferred mesh")?
                        .clone(),
                )
            } else {
                None
            };
            let components = if item.reuse {
                retained.insert(item.id);
                self.component_cache
                    .get(&item.id)
                    .context("uncached construct components")?
                    .clone()
            } else {
                let c = item.components.context("missing construct components")?;
                if c.terrain.is_some() || c.instances.is_some() {
                    retained.insert(item.id);
                    self.component_cache.insert(item.id, c.clone());
                }
                c
            };
            entities.push(SceneEntity {
                components,
                id: item.id,
                name: item.name,
                enabled: item.enabled,
                mesh_kind: item.mesh,
                mesh_primitive: item.primitive,
                mesh_data,
                appearance: item.appearance,
                camera,
                is_camera: item.is_camera,
                scripts: item.scripts,
                transform: EngineTransform {
                    position: item.position,
                    rotation: item.rotation,
                    scale: item.scale,
                },
            });
        }
        crate::project::validate(&entities)?;
        self.component_cache.retain(|id, _| retained.contains(id));
        self.mesh_cache.retain(|id, _| active.contains(id));
        self.streaming = frame.streaming;
        if frame.request.is_some() {
            self.request = frame.request;
        }
        self.controls.rumble.append(&mut frame.controls.rumble);
        self.controls.locked = frame.controls.locked;
        self.controls.visible = frame.controls.visible;
        if let Some(change) = frame.controls.post {
            anyhow::ensure!(
                change.params.iter().all(|n| n.is_finite()),
                "Invalid post-process parameters"
            );
            if let Some(source) = &change.source {
                anyhow::ensure!(
                    !source.trim().is_empty() && source.len() <= 262144,
                    "Expected 1–262144 bytes of WGSL"
                );
            }
            self.controls.post = Some(change);
        }
        if let Some(size) = frame.controls.render_size {
            anyhow::ensure!(
                size.iter().all(|n| (1..=4096).contains(n)),
                "Render width and height must be integers from 1 to 4096 pixels"
            );
        }
        self.controls.render_size = frame.controls.render_size;
        if let Some([w, h]) = frame.controls.size {
            anyhow::ensure!(
                (720..=7680).contains(&w) && (480..=4320).contains(&h),
                "Invalid window size"
            );
            self.controls.size = Some([w, h]);
        }
        if let Some(value) = frame.controls.fullscreen {
            self.controls.fullscreen = Some(value);
        }
        if let Some(title) = frame.controls.title {
            anyhow::ensure!(
                !title.contains('\0') && title.len() <= 1024,
                "Invalid window title"
            );
            self.controls.title = Some(title);
        }
        if let Some(text) = frame.controls.clipboard {
            anyhow::ensure!(
                !text.contains('\0') && text.len() <= 4194304,
                "Invalid clipboard text"
            );
            self.controls.clipboard = Some(text);
        }
        self.shaders = frame.shaders;
        self.graphs = frame.graphs;
        Ok(entities)
    }

    fn entities_to_json(entities: &[SceneEntity]) -> serde_json::Value {
        serde_json::Value::Array(
            entities
                .iter()
                .map(|entity| {
                    serde_json::json!({
                        "id": entity.id, "components":entity.components,
                        "name": entity.name, "appearance":entity.appearance, "camera":entity.camera,
                        "enabled": entity.enabled,
                        "mesh": entity.mesh_kind,
                        "primitive": entity.mesh_primitive,
                        "isCamera": entity.is_camera,
                        "scripts": Self::scripts_to_json(&entity.scripts),
                        "position": entity.transform.position,
                        "rotation": entity.transform.rotation,
                        "scale": entity.transform.scale,
                    })
                })
                .collect(),
        )
    }

    fn scripts_to_json(scripts: &[SceneScript]) -> serde_json::Value {
        serde_json::Value::Array(
            scripts
                .iter()
                .map(|script| {
                    serde_json::json!({
                        "name": script.name,
                        "properties": script.properties.iter().map(|property| {
                            serde_json::json!({
                                "name": property.name,
                                "type": property.property_type,"options":property.options,
                                "value": property.value,
                            })
                        }).collect::<Vec<_>>(),
                    })
                })
                .collect(),
        )
    }

    pub fn set_resolution(&mut self, width: u32, height: u32) -> Result<()> {
        if self.resolution == [width, height] {
            return Ok(());
        }
        self.resolution = [width, height];
        self.invoke_host(
            "setResolution",
            Some(HostArgument::String(&format!("[{width},{height}]"))),
            false,
        )?;
        Ok(())
    }

    fn invoke_host(
        &mut self,
        method_name: &str,
        argument: Option<HostArgument<'_>>,
        stringify_result: bool,
    ) -> Result<Option<String>> {
        let handle_scope = std::pin::pin!(v8::HandleScope::new(&mut self.isolate));
        let mut handle_scope = handle_scope.init();
        let context = v8::Local::new(&handle_scope, &self.context);
        let context_scope = v8::ContextScope::new(&mut handle_scope, context);
        let scope = &context_scope;
        let global = scope.get_current_context().global(scope);

        let host_key = v8::String::new(scope, "__engineHost")
            .context("failed to allocate engine host property name")?;
        let host_value = global
            .get(scope, host_key.into())
            .context("engine API did not install its host object")?;
        let host = v8::Local::<v8::Object>::try_from(host_value)
            .map_err(|_| anyhow::anyhow!("engine host object is invalid"))?;
        let method_key = v8::String::new(scope, method_name)
            .context("failed to allocate engine host method name")?;
        let method_value = host
            .get(scope, method_key.into())
            .with_context(|| format!("engine host has no {method_name} method"))?;
        let method = v8::Local::<v8::Function>::try_from(method_value)
            .map_err(|_| anyhow::anyhow!("engine host method {method_name} is not callable"))?;
        let mut arguments = Vec::new();
        match argument {
            Some(HostArgument::Number(value)) => {
                arguments.push(v8::Number::new(scope, value).into());
            }
            Some(HostArgument::String(value)) => {
                let value = v8::String::new(scope, value)
                    .context("failed to allocate engine host argument")?;
                arguments.push(value.into());
            }
            None => {}
        }
        let result = method
            .call(scope, host.into(), &arguments)
            .with_context(|| format!("engine host method {method_name} threw an exception"))?;

        if method_name == "snapshot" {
            let key = v8::String::new(scope, "transfers").context("missing transfer key")?;
            let buffers = v8::Local::<v8::Array>::try_from(
                host.get(scope, key.into())
                    .context("missing mesh transfers")?,
            )?;
            if !buffers.length().is_multiple_of(3) {
                bail!("malformed geometry transfer list");
            }
            for start in (0..buffers.length()).step_by(3) {
                let serial = buffers
                    .get_index(scope, start)
                    .context("missing mesh identity")?
                    .uint32_value(scope)
                    .context("invalid mesh identity")?;
                let vertices = buffers
                    .get_index(scope, start + 1)
                    .context("missing vertices")?;
                let indices = buffers
                    .get_index(scope, start + 2)
                    .context("missing indices")?;
                if !vertices.is_float32_array() || !indices.is_uint32_array() {
                    bail!("invalid geometry transfer types");
                }
                let mesh = MeshData {
                    vertices: copy_view(v8::Local::<v8::ArrayBufferView>::try_from(vertices)?)?,
                    indices: copy_view(v8::Local::<v8::ArrayBufferView>::try_from(indices)?)?,
                };
                mesh.validate()
                    .with_context(|| format!("invalid runtime mesh {serial}"))?;
                self.mesh_cache.insert(serial, Arc::new(mesh));
            }
        }
        if !stringify_result {
            return Ok(None);
        }

        let json_key =
            v8::String::new(scope, "JSON").context("failed to allocate JSON property name")?;
        let json_value = global
            .get(scope, json_key.into())
            .context("V8 JSON object is unavailable")?;
        let json = v8::Local::<v8::Object>::try_from(json_value)
            .map_err(|_| anyhow::anyhow!("V8 JSON object is invalid"))?;
        let stringify_key = v8::String::new(scope, "stringify")
            .context("failed to allocate JSON.stringify property name")?;
        let stringify_value = json
            .get(scope, stringify_key.into())
            .context("V8 JSON.stringify is unavailable")?;
        let stringify = v8::Local::<v8::Function>::try_from(stringify_value)
            .map_err(|_| anyhow::anyhow!("V8 JSON.stringify is not callable"))?;
        let serialized = stringify
            .call(scope, json.into(), &[result])
            .context("failed to serialize the scene transform")?;
        let serialized = serialized
            .to_string(scope)
            .context("scene transform serialization returned no string")?;
        Ok(Some(serialized.to_rust_string_lossy(scope)))
    }
}

fn initialize_v8() {
    V8_INITIALIZATION.call_once(|| {
        let platform = v8::new_default_platform(0, false).make_shared();
        v8::V8::initialize_platform(platform);
        v8::V8::initialize();
    });
}

enum HostArgument<'a> {
    Number(f64),
    String(&'a str),
}

fn mesh_json(mesh: &MeshData) -> Result<String> {
    #[derive(Serialize)]
    struct Source<'a> {
        vertices: Vec<[[f32; 3]; 3]>,
        indices: &'a [u32],
        uvs: Vec<[f32; 2]>,
    }
    Ok(serde_json::to_string(&Source {
        vertices: mesh
            .vertices
            .iter()
            .map(|v| [v.position, v.normal, v.color])
            .collect(),
        indices: &mesh.indices,
        uvs: mesh.vertices.iter().map(|v| v.uv).collect(),
    })?)
}

fn copy_view<T: bytemuck::Pod>(view: v8::Local<v8::ArrayBufferView>) -> Result<Vec<T>> {
    let bytes = view.byte_length();
    if !bytes.is_multiple_of(size_of::<T>()) || bytes > 256 * 1024 * 1024 {
        bail!("invalid runtime geometry buffer size {bytes}");
    }
    let mut values = vec![T::zeroed(); bytes / size_of::<T>()];
    if view.copy_contents(bytemuck::cast_slice_mut(&mut values)) != bytes {
        bail!("incomplete geometry transfer");
    }
    Ok(values)
}

fn parse_console_entry(
    value: &serde_json::Value,
    index: usize,
    script_path: &Path,
    source_map: Option<&swc::sourcemap::SourceMap>,
) -> Result<ConsoleEntry> {
    let message = value
        .get("message")
        .and_then(serde_json::Value::as_str)
        .with_context(|| format!("runtime console entry {index} has no message"))?
        .to_owned();
    let severity = match value
        .get("severity")
        .and_then(serde_json::Value::as_str)
        .with_context(|| format!("runtime console entry {index} has no severity"))?
    {
        "info" => ConsoleSeverity::Info,
        "warning" => ConsoleSeverity::Warning,
        "error" => ConsoleSeverity::Error,
        severity => bail!("runtime console entry {index} has unknown severity `{severity}`"),
    };
    let timestamp = value
        .get("timestamp")
        .and_then(serde_json::Value::as_str)
        .with_context(|| format!("runtime console entry {index} has no timestamp"))?
        .to_owned();
    let details = value
        .get("stack")
        .and_then(serde_json::Value::as_str)
        .filter(|stack| !stack.trim().is_empty())
        .map(str::to_owned);
    let location = details
        .as_deref()
        .and_then(|stack| parse_script_stack_location(stack, script_path));
    let (line, column) = location.map_or((None, None), |(generated_line, generated_column)| {
        let mapped = source_map
            .and_then(|source_map| {
                source_map.lookup_token(
                    generated_line.saturating_sub(1),
                    generated_column.saturating_sub(1),
                )
            })
            .filter(|token| token.get_src_line() != u32::MAX && token.get_src_col() != u32::MAX)
            .map(|token| (token.get_src_line() + 1, token.get_src_col() + 1))
            .unwrap_or((generated_line, generated_column));
        (Some(mapped.0), Some(mapped.1))
    });

    let details = details.map(|stack| {
        stack
            .lines()
            .map(|line| {
                if let Some((l, c)) = parse_script_stack_location(line, script_path)
                    && let Some(token) = source_map
                        .and_then(|m| m.lookup_token(l.saturating_sub(1), c.saturating_sub(1)))
                    && token.get_src_line() != u32::MAX
                    && token.get_src_col() != u32::MAX
                {
                    return line.replace(
                        &format!(":{l}:{c}"),
                        &format!(":{}:{}", token.get_src_line() + 1, token.get_src_col() + 1),
                    );
                }
                line.to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    Ok(ConsoleEntry {
        message,
        severity,
        timestamp,
        source: location.map(|(l, c)| {
            source_map
                .and_then(|m| m.lookup_token(l.saturating_sub(1), c.saturating_sub(1)))
                .and_then(|t| t.get_source().map(ToString::to_string))
                .unwrap_or_else(|| script_path.to_string_lossy().into_owned())
        }),
        line,
        column,
        details,
    })
}

fn parse_script_stack_location(stack: &str, script_path: &Path) -> Option<(u32, u32)> {
    let script_path = script_path.to_string_lossy().replace('\\', "/");
    stack.lines().find_map(|frame| {
        let normalized_frame = frame.replace('\\', "/");
        let path_index = normalized_frame.find(&script_path)?;
        let suffix = normalized_frame[path_index + script_path.len()..]
            .trim_end_matches(')')
            .trim_start_matches(':');
        let (line, column) = suffix.split_once(':')?;
        Some((line.parse().ok()?, column.parse().ok()?))
    })
}

struct SceneScope(String);
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub width: u32,
    pub height: u32,
    pub pixel_density: f32,
    pub fullscreen: bool,
    pub focused: bool,
    pub minimized: bool,
    pub maximized: bool,
}
fn project_io(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut output: v8::ReturnValue,
) {
    let result = (|| -> Result<String> {
        let scene = &scope
            .get_slot::<SceneScope>()
            .context("Scene IO is available only in Play")?
            .0
            .clone();
        let kind = args.get(0).to_rust_string_lossy(scope);
        let key = args.get(1).to_rust_string_lossy(scope);
        let entities = match kind.as_str() {
            "particles" => {
                return Ok(serde_json::to_string(&crate::particles::System::preset(
                    &key,
                ))?);
            }
            "prefab" => {
                crate::project::prefab(&crate::assets::AssetManager::project(scene)?, &key)?
            }
            "additive" => crate::project::load(&key)?.entities,
            "window" => {
                return Ok(serde_json::to_string(
                    scope.get_slot::<WindowInfo>().context("No active window")?,
                )?);
            }
            "os" => {
                return Ok(serde_json::json!({
                    "platform":std::env::consts::OS,"architecture":std::env::consts::ARCH,
                    "family":std::env::consts::FAMILY,"pointerBits":usize::BITS,"debug":cfg!(debug_assertions),"engineVersion":env!("CARGO_PKG_VERSION"),
                    "processors":std::thread::available_parallelism()?.get()
                })
                .to_string());
            }
            "shader" => {
                anyhow::ensure!(key.ends_with(".wgsl"), "Expected a WGSL asset");
                let path = crate::assets::AssetManager::project(scene)?.resolve(&key)?;
                anyhow::ensure!(
                    std::fs::metadata(&path)?.len() <= 262144,
                    "WGSL file exceeds 256 KiB"
                );
                return std::fs::read_to_string(&path).with_context(|| format!("Reading {key}"));
            }
            "material" => {
                anyhow::ensure!(key.ends_with(".mat"), "Expected a material asset");
                let assets = crate::assets::AssetManager::project(scene)?;
                let mut mat: crate::material::Material =
                    serde_json::from_slice(&std::fs::read(assets.resolve(&key)?)?)?;
                mat.scope(&key)?;
                if let Some(path) = &mat.shader {
                    anyhow::ensure!(path.ends_with(".wgsl"), "Expected WGSL");
                    let source = std::fs::read_to_string(assets.resolve(path)?)?;
                    mat.bind_fields(&crate::material::declarations(&source)?);
                }
                return Ok(serde_json::to_string(&mat)?);
            }
            "physical" => {
                anyhow::ensure!(key.ends_with(".mat"), "Expected a material asset");
                let path = crate::assets::AssetManager::project(scene)?.resolve(&key)?;
                if !path.try_exists()? {
                    return Ok("null".into());
                }
                let mat: crate::material::Material = serde_json::from_slice(&std::fs::read(path)?)?;
                return Ok(serde_json::to_string(&mat.physics)?);
            }
            "read" | "write" | "dataRead" | "dataWrite" => {
                let project_data = kind.starts_with("data");
                let path = if cfg!(test) {
                    std::env::temp_dir().join(format!(
                        "aghari-test-{}-{:?}-{project_data}.json",
                        std::process::id(),
                        std::thread::current().id()
                    ))
                } else {
                    if project_data {
                        crate::project::root().join(".aghari-data.json")
                    } else {
                        crate::ui::workspace_path().with_extension("save.json")
                    }
                };
                if kind == "read" || kind == "dataRead" {
                    anyhow::ensure!(!path.is_symlink(), "Save path must not be a symlink");
                    return if path.try_exists()? {
                        Ok(std::fs::read_to_string(path)?)
                    } else {
                        Ok("{}".into())
                    };
                }
                anyhow::ensure!(
                    key.len() <= 8 * 1024 * 1024
                        && serde_json::from_str::<serde_json::Value>(&key)?.is_object(),
                    "Expected a JSON record under 8 MiB"
                );
                std::fs::create_dir_all(path.parent().context("Missing save folder")?)?;
                crate::project::atomic_write(&path, key.as_bytes())?;
                return Ok("null".into());
            }
            _ => bail!("Unknown scene operation"),
        };
        Ok(GameRuntime::entities_to_json(&entities).to_string())
    })();
    match result {
        Ok(data) => {
            if let Some(value) = v8::String::new(scope, &data) {
                output.set(value.into());
            }
        }
        Err(e) => {
            if let Some(message) = v8::String::new(scope, &format!("{e:#}")) {
                let error = v8::Exception::error(scope, message);
                scope.throw_exception(error);
            }
        }
    }
}

struct ScriptClock(std::time::Instant);
fn monotonic_ms(
    scope: &mut v8::PinScope,
    _: v8::FunctionCallbackArguments,
    mut output: v8::ReturnValue,
) {
    output.set_double(
        scope
            .get_slot::<ScriptClock>()
            .expect("Clock installed")
            .0
            .elapsed()
            .as_secs_f64()
            * 1000.,
    );
}
fn compile_context(
    isolate: &mut v8::OwnedIsolate,
    javascript: &str,
    filename: &Path,
) -> Result<v8::Global<v8::Context>> {
    isolate.set_slot(ScriptClock(std::time::Instant::now()));
    let handle_scope = std::pin::pin!(v8::HandleScope::new(isolate));
    let mut handle_scope = handle_scope.init();
    let context = v8::Context::new(&handle_scope, Default::default());
    let mut context_scope = v8::ContextScope::new(&mut handle_scope, context);
    let scope = &mut context_scope;

    let web = v8::Function::new(scope, crate::web::command).context("Web binding")?;
    let key = v8::String::new(scope, "__web").context("Web key")?;
    scope
        .get_current_context()
        .global(scope)
        .set(scope, key.into(), web.into())
        .context("Web installation")?;
    let clock = v8::Function::new(scope, monotonic_ms).context("Clock function")?;
    let name = v8::String::new(scope, "__now").context("Clock key")?;
    scope
        .get_current_context()
        .global(scope)
        .set(scope, name.into(), clock.into())
        .context("Clock installation")?;
    let key = v8::String::new(scope, "__projectIO").context("Scene IO binding")?;
    let function = v8::Function::new(scope, project_io).context("Scene IO function")?;
    scope
        .get_current_context()
        .global(scope)
        .set(scope, key.into(), function.into())
        .context("Scene IO installation")?;
    let api_source = v8::String::new(
        scope,
        &SCRIPT_API.replace(
            "/* SCENE_API */",
            concat!(
                include_str!("spatial.js"),
                "\n",
                include_str!("events.js"),
                "\n",
                include_str!("fun.js"),
                "\n",
                include_str!("web.js"),
                "\n",
                include_str!("profile.js"),
                "\n",
                include_str!("scene.js"),
                "\n",
                include_str!("modules.js"),
                "\n",
                include_str!("dynamics.js"),
                "\n",
                include_str!("services.js"),
                "\n",
                include_str!("queries.js"),
                "\n",
                include_str!("constructs.js"),
                "\n",
                include_str!("composition.js"),
                "\n",
                include_str!("particles.js"),
                "\n",
                include_str!("motion.js")
            ),
        ),
    )
    .context("failed to load engine API into V8")?;
    let api_script = v8::Script::compile(scope, api_source, None)
        .ok_or_else(|| anyhow::anyhow!("V8 could not compile the engine API"))?;
    api_script
        .run(scope)
        .ok_or_else(|| anyhow::anyhow!("V8 could not execute the engine API"))?;

    let script_source =
        v8::String::new(scope, javascript).context("failed to load game script into V8")?;
    let resource_name = v8::String::new(scope, &filename.to_string_lossy())
        .context("failed to create game script source name")?;
    let origin = v8::ScriptOrigin::new(
        scope,
        resource_name.into(),
        0,
        0,
        false,
        0,
        None,
        false,
        false,
        false,
        None,
    );
    let game_script = v8::Script::compile(scope, script_source, Some(&origin))
        .ok_or_else(|| anyhow::anyhow!("V8 could not compile the game script"))?;
    game_script
        .run(scope)
        .ok_or_else(|| anyhow::anyhow!("V8 could not execute the game script"))?;

    Ok(v8::Global::new(scope, context))
}

pub fn validate_transform(transform: EngineTransform) -> Result<()> {
    if transform
        .position
        .iter()
        .chain(transform.rotation.iter())
        .chain(transform.scale.iter())
        .any(|component| !component.is_finite())
    {
        bail!("entity transform components must be finite");
    }
    Ok(())
}

struct TranspiledScript {
    code: String,
    source_map: Option<swc::sourcemap::SourceMap>,
}

fn compile_module(source: &str, filename: &Path) -> Result<TranspiledScript> {
    let source = source.to_owned();
    let source_map = std::sync::Arc::new(SourceMap::default());
    let source_file = source_map.new_source_file(
        FileName::Custom(filename.display().to_string()).into(),
        source,
    );
    let compiler = Compiler::new(source_map.clone());
    let options: Options = serde_json::from_value(serde_json::json!({
        "jsc": {
            "externalHelpers": false,
            "parser": {
                "syntax": "typescript",
                "tsx": filename.extension().is_some_and(|s|s=="tsx"),
                "decorators": true
            },
            "transform": {
                "legacyDecorator": true, "react":{"runtime":"classic","pragma":"globalThis.UI.Jsx"}
            },
            "target": "es2022"
        },
        "module":{"type":"commonjs","noInterop":true},
        "sourceMaps": true
    }))?;

    let output = GLOBALS
        .set(&Globals::new(), || {
            try_with_handler(source_map, HandlerOpts::default(), |handler| {
                compiler.process_js_file(source_file, handler, &options)
            })
        })
        .map_err(|error| anyhow::anyhow!("SWC failed to transpile the game script: {error}"))?;
    let source_map = output
        .map
        .map(|source_map| {
            swc::sourcemap::SourceMap::from_slice(source_map.as_bytes())
                .context("SWC returned an invalid game-script source map")
        })
        .transpose()?;
    Ok(TranspiledScript {
        code: output.code,
        source_map,
    })
}

fn builtin(module: &str) -> Result<&'static str> {
    Ok(match module.trim_start_matches('@') {
        "geometry" | "engine/geometry" => "Geometry",
        "engine/builtin/scheduler" => "Schedule",
        "engine/builtin/input" => "Input",
        "engine/builtin/compression" => "Compression",
        "engine/builtin/debug" => "Out",
        "engine/nodeImage" => "NodeImage",
        "engine/ui" => "UI",
        "engine/animation" => "Animation",
        "engine/shader" => "Shader",
        "engine/material" => "Material",
        "engine/audio" => "Audio",
        "engine/physics" => "Physics",
        "engine/storage" => "Storage",
        "engine/web" => "Web",
        "engine/os" => "OS",
        "engine/ILoveFunStuff" => "ILoveFunStuff",
        _ => bail!("Unsupported script module {module}"),
    })
}
fn imports(source: &str, path: &Path) -> Result<Vec<String>> {
    use swc_ecma_ast::{EsVersion, ModuleDecl, ModuleItem};
    use swc_ecma_parser::{Syntax, TsSyntax, parse_file_as_module};
    let cm = SourceMap::default();
    let f = cm.new_source_file(FileName::Real(path.into()).into(), source.to_owned());
    let syntax = Syntax::Typescript(TsSyntax {
        decorators: true,
        tsx: path.extension().is_some_and(|s| s == "tsx"),
        ..Default::default()
    });
    let module = parse_file_as_module(&f, syntax, EsVersion::Es2022, None, &mut Vec::new())
        .map_err(|e| anyhow::anyhow!("{}: {}", path.display(), e.kind().msg()))?;
    Ok(module
        .body
        .into_iter()
        .filter_map(|item| {
            let ModuleItem::ModuleDecl(d) = item else {
                return None;
            };
            let spec = match d {
                ModuleDecl::Import(i) if !i.type_only => i.src,
                ModuleDecl::ExportAll(i) if !i.type_only => i.src,
                ModuleDecl::ExportNamed(i) if !i.type_only => i.src?,
                _ => return None,
            };
            Some(spec.value.to_string_lossy().into_owned())
        })
        .collect())
}
fn local_module(root: &Path, path: &Path, request: &str) -> Result<PathBuf> {
    let p = path
        .parent()
        .context("Missing script directory")?
        .join(request);
    let mut candidates = vec![
        p.clone(),
        p.with_extension("ts"),
        p.with_extension("tsx"),
        p.join("index.ts"),
        p.join("index.tsx"),
    ];
    let file = candidates
        .drain(..)
        .find(|f| {
            f.is_file() && matches!(f.extension().and_then(|s| s.to_str()), Some("ts" | "tsx"))
        })
        .with_context(|| format!("{} cannot resolve {request}", path.display()))?
        .canonicalize()?;
    anyhow::ensure!(
        file.starts_with(root) && !file.to_string_lossy().ends_with(".d.ts"),
        "Script import {request} must stay in the entry folder and resolve to executable TypeScript"
    );
    Ok(file)
}
// Each file has its own SWC module scope. Resolve the static import graph once on
// the host, then populate the instance cache before executing each factory.
fn transpile_typescript(source: &str, filename: &Path) -> Result<TranspiledScript> {
    // The default entry can be virtual until the first game script is created.
    // Empty source has no imports or source locations to resolve.
    if source.is_empty() {
        return Ok(TranspiledScript {
            code: String::new(),
            source_map: None,
        });
    }
    let entry = filename.canonicalize()?;
    let root = entry.parent().context("Missing script directory")?;
    let mut paths = vec![entry.clone()];
    let mut deps = Vec::new();
    let mut code = String::from(
        r#"((factories,links)=>{
      const cache=[];
      function load(i){
        if(cache[i])return cache[i];
        const out=cache[i]={};
        factories[i](name=>{
          const key=links[i][name];
          if(typeof key==="number")return load(key);
          if(typeof key==="string")return globalThis[key];
          throw Error("Unknown import "+name);
        },out);
        return out;
      }
      load(0);
    })(["#,
    );
    let mut line = code.matches('\n').count() as u32;
    let mut map = swc::sourcemap::SourceMapBuilder::new(None);
    let mut i = 0;
    while i < paths.len() {
        let path = paths[i].clone();
        let text = if i == 0 {
            source.to_owned()
        } else {
            std::fs::read_to_string(&path)?
        };
        let compiled = compile_module(&text, &path)
            .with_context(|| format!("Compiling {}", path.display()))?;
        code.push_str("function(require,exports){\n");
        line += 1;
        let src = if i == 0 { filename } else { path.as_path() }
            .to_string_lossy()
            .to_string();
        if let Some(source) = compiled.source_map {
            for t in source.tokens() {
                map.add(
                    line + t.get_dst_line(),
                    t.get_dst_col(),
                    t.get_src_line(),
                    t.get_src_col(),
                    Some(src.clone().into()),
                    t.get_name().cloned(),
                    false,
                );
            }
        }
        code.push_str(&compiled.code);
        code.push_str("\n},");
        line += compiled.code.matches('\n').count() as u32 + 1;
        let mut table = std::collections::BTreeMap::new();
        for spec in imports(&text, &path)? {
            let value = if spec.starts_with("./") || spec.starts_with("../") {
                let dep = local_module(root, &path, &spec)?;
                let idx = paths.iter().position(|p| p == &dep).unwrap_or_else(|| {
                    paths.push(dep);
                    paths.len() - 1
                });
                serde_json::json!(idx)
            } else {
                serde_json::json!(builtin(&spec)?)
            };
            table.insert(spec, value);
        }
        deps.push(table);
        i += 1;
    }
    code.push_str("],");
    code.push_str(&serde_json::to_string(&deps)?);
    code.push_str(");");
    Ok(TranspiledScript {
        code,
        source_map: Some(map.into_sourcemap()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_game_does_not_require_an_entry_file() -> Result<()> {
        let path = std::env::temp_dir().join(format!("aghari-virtual-{}.ts", std::process::id()));
        assert!(!path.try_exists()?);
        let empty = transpile_typescript("", &path)?;
        assert!(empty.code.is_empty() && empty.source_map.is_none());
        assert!(
            game_source(&path).is_err(),
            "explicit paths still require a file"
        );
        Ok(())
    }

    #[test]
    fn local_imports_animation_and_runtime_contracts() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("aghari-imports-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let entry = dir.join("game.ts");
        let helper = dir.join("motion.ts");
        std::fs::write(
            &helper,
            r#"import {
Channel as C, Animator
} from "@engine/animation"; // multiline
export function play(e:Construct){
const player=new Animator(e,{duration:3,events:[{time:0,name:"start"},{time:0.25,name:"step"}],keys:[{time:1,channel:C.TintR,value:0.5}]});
player.OnEvent("start",()=>e.Name="start");
player.OnEvent("step",()=>e.Name+=" step");
player.OnComplete(()=>e.Name+=" done");
return player;
}"#,
        )?;
        std::fs::write(
            &entry,
            r#"import { play } from "./motion";
import * as P from "@engine/physics";
@Script @Global class Demo extends Runtime{
OnInit(){const rig=Construct.Skeleton("rig");const bone=rig.AddBone("test");play(bone);P.SetGravity([0,-20,0]);}
}"#,
        )?;
        let (mut game, _) = GameRuntime::load(&entry, &[])?;
        std::fs::remove_file(entry)?;
        std::fs::remove_file(helper)?;
        std::fs::remove_dir(dir)?;
        game.update_scripts(0.5)?;
        let s = game.snapshot()?;
        assert_eq!(s[1].name, "start step");
        assert_eq!(s[1].appearance.tint[0], 0.5);
        game.update_scripts(0.51)?;
        assert_eq!(game.snapshot()?[1].name, "start step done");
        game.execute_console(r#"(()=>{
const ui=UI.Create("ui",[UI.Toggle({id:"switch"})]);
const player=new Animator(UI.Find(ui,"switch"),{keys:[]});
let errors=0;
for(const fn of [()=>new Animator(Construct.Mesh("unrigged"),{}),()=>UI.Animate(ui,"bad",{}),()=>UI.Append(ui,null,UI.BoxShape({id:"new",children:[UI.Button({id:"switch"})]})),()=>Audio.SetPitch(null,0)]){try{fn()}catch{errors++}}
const c=Construct.Camera("feed");c.RenderToTexture(100,50);
const p=c.WorldToScreenPoint([0,0,1]);
return Physics.Gravity[1]===-20&&p.X===50&&p.Y===25&&errors===4&&player.owner===ui&&Debug.Now()>=0;
})()"#)?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "true"
        );
        game.shutdown()
    }
    #[test]
    fn named_material_curves_and_host_tools() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"(()=>{
            const k=Material.Load("Daylight/Glass.mat");
            const initial=Material.GetFloat(k,"Reflection");
            Material.SetFloat(k,"Reflection",0.125);
            const c=Construct.BezierCurve("uneven",[[0,0,0],[0,0,0],[0,0,0],[8,0,0]],[-2,7]);
            const p=Construct.PolylineCurve("corners",[[0,0,0],[1,0,0],[1,3,0],[1,3,2]]);
            const circle=Construct.CircularCurve("orbit",2);
            c.Annotations.testTag=5;
            OS.SetWindowSize(800,600);OS.SetFullscreen(false);
            return Math.abs(initial-0.72)<1e-5 && Material.GetFloat(k,"Reflection")===0.125 &&
              Math.abs(c.SampleProgress(0.5).X-4)<0.001 && Math.abs(p.SampleProgress(0.5).Y-2)<1e-10 &&
              Math.abs(circle.Curve.SampleProgress(0.25).Z-2)<0.001 &&
              Scene.FindByAnnotation("testTag",5)===c && OS.DateTime(0,true).year===1970 &&
              OS.MonotonicTime()>=0 && OS.GetWindowInfo().width===960 && ILoveFunStuff.Scramble("Hi",1)==="Hi" &&
              ILoveFunStuff.Confetti(0.3,4,0).length===4 && UI.VectorShape({preset:"Ring"}).contours.length===1;
        })()"#)?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "true"
        );
        game.snapshot()?;
        assert_eq!(game.controls.size, Some([800, 600]));
        assert_eq!(game.controls.fullscreen, Some(false));
        game.shutdown()
    }
    #[test]
    fn render_resolution_is_scene_local_and_independent_of_screen_pixels() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.set_resolution(960, 540)?;
        game.execute_console(
            r#"(() => {
            if (Scene.RenderResolution.Width !== 960) return false;
            Scene.SetRenderResolution(320, 200);
            for (const n of [0, -1, 0.5, 4097, NaN, Infinity, "1"]) {
                for (const args of [[n, 1], [1, n]]) {
                    try { Scene.SetRenderResolution(...args); return false; }
                    catch (e) { if (!(e instanceof RangeError)) throw e; }
                }
            }
            return Object.isFrozen(Scene.RenderResolution) && Scene.RenderResolution.Height === 200;
        })()"#,
        )?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "true"
        );
        game.snapshot()?;
        assert_eq!(game.controls.render_size, Some([320, 200]));
        assert_eq!(game.controls.size, None);
        game.set_resolution(800, 600)?;
        game.snapshot()?;
        assert_eq!(game.controls.render_size, Some([320, 200]));
        game.execute_console(r#"(() => {
            const camera = new Camera();
            if (camera.ScreenResolution.Width !== 800 || Scene.RenderResolution.Width !== 320) return false;
            camera.RenderToTexture(128, 64);
            Scene.ResetRenderResolution();
            return camera.ScreenResolution.Height === 64 && Scene.RenderResolution.Height === 600;
        })()"#)?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "true"
        );
        game.snapshot()?;
        assert_eq!(game.controls.render_size, None);
        game.execute_console("Scene.SetRenderResolution(1, 4096)")?;
        game.snapshot()?;
        assert_eq!(game.controls.render_size, Some([1, 4096]));
        game.switch(
            &Transition {
                name: "Test".into(),
                params: serde_json::Value::Null,
                switched: true,
            },
            &[],
            &HashMap::new(),
        )?;
        game.snapshot()?;
        assert_eq!(game.controls.render_size, None);
        game.shutdown()
    }

    #[test]
    fn stores_os_and_post_controls() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"(()=>{
           Scene.Data.FromGlobal.Set("test",{list:[2,3]});
           Scene.Data.FromLocal.Set("score",11);
           OS.SetWindowTitle("Game");
           OS.CopyText("sample");
           Scene.SetRenderResolution(640, 360);
           Shader.SetPostProcess(`fn postProcess(uv:vec2f, size:vec2f, time:f32, params:vec4f) -> vec3f {
               return screenSample((floor(uv * size / params.x) + 0.5) * params.x / size);
           }`, [7,0,0,0]);
           return Shader.LoadSource("Daylight/Glass.wgsl").includes("fn material_surface") &&
             OS.GetInfo().processors>0 && OS.UnixTime()>0 && Scene.Data.FromLocal("score")===11;
        })()"#)?;
        game.snapshot()?;
        assert_eq!(game.controls.title.as_deref(), Some("Game"));
        assert_eq!(game.controls.clipboard.as_deref(), Some("sample"));
        let post = game.controls.post.take().unwrap();
        assert_eq!(post.params, [7., 0., 0., 0.]);
        assert!(post.source.unwrap().contains("fn postProcess"));
        game.snapshot()?;
        assert!(game.controls.post.is_none());
        assert_eq!(game.controls.render_size, Some([640, 360]));
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "true"
        );
        game.switch(
            &Transition {
                name: "Test".into(),
                params: serde_json::Value::Null,
                switched: true,
            },
            &[],
            &HashMap::new(),
        )?;
        game.snapshot()?;
        assert!(game.controls.post.take().unwrap().source.is_none());
        game.execute_console(r#"[Scene.Data.FromLocal.Get("score","empty"),Scene.Data.FromGlobal.Get("test").list[1]].join(",")"#)?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "empty,3"
        );
        game.execute_console(r#"Scene.Data.FromGlobal.Remove("test")"#)?;
        game.shutdown()
    }
    #[test]
    fn rolling_slope_locks_and_joints() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"(()=>{
            const slope=Construct.RigidBody("slope",{mode:"Static",size:[20,1,6],bounce:0});
            slope.Rotation=[0,0,.24];
            const ball=Construct.RigidBody("rolling",{shape:"Sphere",bounce:0});
            ball.Position=[0,1.04,0];
            const pin=Construct.RigidBody("pin",{mode:"Static"});
            pin.Position=[20,5,0];
            const bob=Construct.RigidBody("bob",{lockPosition:[true,false,false],lockRotation:[true,true,false],velocity:[5,0,0]});
            bob.Position=[20,3,0];
            Physics.CreateJoint(pin,bob);
            Physics.AddTorque(bob,[20,10,40]);
        })()"#)?;
        for _ in 0..60 {
            game.update_scripts(1. / 60.)?;
        }
        let items = game.snapshot()?;
        assert_eq!(items.len(), 4);
        assert!(
            items[1].transform.position[0] < -0.5,
            "{:?}",
            items[1].transform
        );
        assert!(items[1].components.body.as_ref().unwrap().angular_velocity[2] > 0.5);
        assert_eq!(items[3].transform.position[0], 20.);
        assert!((items[3].transform.position[1] - 3.).abs() < 0.01);
        let spin = items[3].components.body.as_ref().unwrap().angular_velocity;
        assert!(spin[0] == 0. && spin[1] == 0. && spin[2] > 0.);
        game.shutdown()
    }
    #[test]
    fn terrain_normal_and_nested_dynamic_contacts() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"(()=>{
            const t=Construct.Terrain("ramp",32).Terrain;
            t.SetHeights(Float32Array.from({length:4225},(_,i)=>(i%65-32)*.12));
            const ball=Construct.RigidBody("ball",{shape:"Sphere",bounce:0});
            ball.Position=[0,.52,0];
            const floor=Construct.Dynamic("floor",{bounce:0});
            floor.Position=[24,0,0];
            const group=Construct.Group("nested");group.Parent=floor;
            const plane=Construct.Mesh("surface","plane");plane.Position=floor.Position;plane.Scale=[6,1,6];plane.Parent=group;
            const block=Construct.Dynamic("block",{mode:"Dynamic",bounce:0});
            block.Position=[24,2,0];
            const cube=Construct.Mesh("child");cube.Position=block.Position;cube.Parent=block;
            const ray=Physics.Raycast([27,3,0],[0,-1,0]);
            return plane.Body===floor.Body && ray?.Entity===floor && !Physics.Raycast([27,3,0],[0,-1,0],{ignore:plane});
        })()"#)?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "true"
        );
        for _ in 0..60 {
            game.update_scripts(1. / 60.)?;
        }
        let items = game.snapshot()?;
        assert!(items[1].transform.position[0] < -0.5);
        assert!(
            (items[5].transform.position[1] - 1.).abs() < 0.01,
            "{:?}",
            items[5].transform
        );
        game.shutdown()
    }
    #[test]
    fn physical_material_is_opt_in() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(
            r#"(()=>{
          Construct.RigidBody("floor",{mode:"Static",size:[20,1,20],bounce:0});
          for(const enabled of [false,true]){
            const ball=Construct.Mesh("ball","sphere");
            ball.Position=[enabled?3:-3,1.01,0];
            ball.Material=Material.Create({physics:{enabled,bounce:1,friction:0}});
            Physics.Attach(ball,{shape:"Sphere",velocity:[0,-4,0],bounce:0});
          }
        })()"#,
        )?;
        let items = game.update(1. / 60.)?;
        assert_eq!(items.len(), 5);
        assert!(items[2].components.body.as_ref().unwrap().velocity[1].abs() < 0.01);
        assert!(items[4].components.body.as_ref().unwrap().velocity[1] > 3.9);
        game.shutdown()
    }
    #[test]
    fn unqueryable_contours_still_block_swept_and_discrete_bodies() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"(()=>{
            const floor=Construct.Dynamic("floor",{bounce:0}),surface=Construct.Mesh("surface","plane");
            surface.Scale=[5,1,5];surface.Parent=floor;surface.Queryable=false;
            Debug.Assert(!Physics.RaycastAny([0,5,0],[0,-1,0]),"Query filter");
            for(const v of [-1,-240]){
                const b=Construct.RigidBody("mover",{continuous:v===-240,velocity:[0,v,0],bounce:0});
                b.Position=[v===-1?-1:1,.56,0];
            }
        })()"#)?;
        let mut frame = game.snapshot()?;
        assert_eq!(frame.len(), 4);
        for _ in 0..15 {
            frame = game.update(1. / 60.)?;
        }
        for e in &frame[2..] {
            assert!(
                (e.transform.position[1] - 0.5).abs() < 0.001,
                "mover {:?}",
                e.transform.position
            );
        }
        game.shutdown()
    }
    #[test]
    fn finishing_emitters_may_remove_themselves() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(
            r#"(()=>{for(let i=0;i<2;++i){
            const s=new ParticleSystem('pair'+i,{Lifetime:.01,Rate:0,BurstCount:1});
            s.OnFinished(p=>p.Remove())
        }})()"#,
        )?;
        assert_eq!(game.snapshot()?.len(), 2);
        assert!(game.update(0.02)?.is_empty());
        game.shutdown()
    }
    #[test]
    fn controllers_survive_scene_switch_until_disconnected() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.input(&[serde_json::json!({"kind":"Connected","code":"Pad.7"})])?;
        game.switch(
            &Transition {
                name: "Test".into(),
                params: serde_json::Value::Null,
                switched: true,
            },
            &[],
            &HashMap::new(),
        )?;
        game.execute_console("console.log(Input.Gamepads.join(','))")?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "Pad.7"
        );
        game.input(&[serde_json::json!({"kind":"Disconnected","code":"Pad.7"})])?;
        game.execute_console("console.log(Input.Gamepads.length)")?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "0"
        );
        game.shutdown()
    }
    #[test]
    fn terrain_corners_support_bodies_at_the_sampled_height() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(
            r#"(()=>{
            const t=Construct.Terrain("flat",32,128).Terrain;
            for(const x of [-16,16])for(const z of [-16,16]){
                t.SetHeight(x,z,1.25);
                const b=Construct.RigidBody("mover",{bounce:0});
                b.Position=[x,t.HeightAt(x,z)+0.5,z];
            }
        })()"#,
        )?;
        let frame = game.update(0.05)?;
        assert_eq!(frame.len(), 5);
        for b in &frame[1..] {
            assert!((b.transform.position[1] - 1.75).abs() < 0.0001);
        }
        game.shutdown()
    }
    #[test]
    fn frozen_camera_keeps_pose_and_changes_target() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console("globalThis.cam=Construct.Camera();cam.Position=[1,2,-5];cam.Frozen=true;cam.Position=[5,2,-5];cam.Clone();cam.RenderToTexture(128)")?;
        let frame = game.snapshot()?;
        assert_eq!(frame[0].camera.target, Some([128, 128]));
        assert_eq!(frame[1].camera.position, [1., 2., -5.]);
        assert_eq!(frame[1].transform.position, [5., 2., -5.]);
        game.execute_console("cam.TargetSize=null;cam.Frozen=false")?;
        let moved = game.snapshot()?;
        assert_eq!(moved[0].camera.position, [5., 2., -5.]);
        assert_eq!(moved[0].camera.target, None);
        game.shutdown()
    }
    #[test]
    fn persistent_emitters_reset_subscriptions_on_switch() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console("globalThis.p=Construct.ParticleSystem('old');p.Persistent=true;p.OnFinished(()=>p.Name='stale')")?;
        game.switch(
            &Transition {
                name: "Test".into(),
                params: serde_json::Value::Null,
                switched: true,
            },
            &[],
            &HashMap::new(),
        )?;
        game.execute_console("p.OnFinished(()=>p.Name+=' new');p.Stop()")?;
        assert_eq!(game.snapshot()?[0].name, "old new");
        game.shutdown()
    }
    #[test]
    fn cached_components_follow_nested_edits_and_replacement() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console("globalThis.row=Construct.Instances('row','cube',[new Transform()])")?;
        for _ in 0..2 {
            assert_eq!(
                game.snapshot()?
                    .last()
                    .unwrap()
                    .components
                    .instances
                    .as_ref()
                    .unwrap()[0]
                    .position,
                [0.; 3]
            );
        }
        game.execute_console("row.Instances[0].Position.X=12")?;
        assert_eq!(
            game.snapshot()?
                .last()
                .unwrap()
                .components
                .instances
                .as_ref()
                .unwrap()[0]
                .position[0],
            12.
        );
        game.execute_console("row.Instances=null")?;
        assert!(
            game.snapshot()?
                .last()
                .unwrap()
                .components
                .instances
                .is_none()
        );
        assert!(game.component_cache.is_empty());
        game.shutdown()
    }
    #[test]
    fn services_and_constructs_share_the_play_lifecycle() -> Result<()> {
        use serde_json::json;
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/services.ts");
        let (mut game, initial) = GameRuntime::load(&path, &[])?;
        assert_eq!(initial.len(), 6, "{:?}", game.debug_state()?.console_lines);
        assert!(initial[1].components.billboard && initial[2].components.decal);
        assert_eq!(
            initial[0].components.curve.as_ref().unwrap().range,
            [-5., 5.]
        );
        game.input(&[
            json!({"kind":"Down","code":"Pad.7.South"}),
            json!({"kind":"Axis","code":"Pad.7.LeftX","value":0.5}),
            json!({"kind":"TouchDown","code":"Touch.2.3","x":0.4,"y":0.5,"pressure":1}),
        ])?;
        let first = game.update(0.02)?;
        assert_eq!(first.len(), 3);
        assert_eq!(first[0].name, "1.5 deferred");
        assert_eq!(first[1].name, "child parent");
        assert_eq!(first[2].name, "Decal down hit hit pressed");
        game.input(&[json!({"kind":"Blur"})])?;
        let second = game.update(0.02)?;
        assert_eq!(second[0].name, "1.5 deferred slept released");
        assert_eq!(second[2].name, "Decal down hit hit pressed clear");
        game.execute_console("Scene.Entities[0].Curve.range=[1,0]")?;
        assert!(game.snapshot().is_err());
        game.shutdown()
    }

    #[test]
    fn nested_runtime_transforms_and_reparenting() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"
            globalThis.rootGroup = Construct.Group("Stage");
            globalThis.branch = Construct.Group("Branch");
            globalThis.leaf = new Construct("Leaf");
            branch.Parent = rootGroup;
            leaf.Parent = branch;
            leaf.Transform = new Transform(new Vector3(1,0,0));
            rootGroup.Transform = new Transform(new Vector3(5,0,0), new Vector3(0, Math.PI/2, 0), new Vector3(2,2,2));
            void 0
        "#)?;
        let scene = game.snapshot()?;
        assert_eq!(scene[2].components.parent, Some(1));
        assert_eq!(scene[2].transform.position, [5., 0., -2.]);
        game.execute_console("rootGroup.Parent=leaf")?;
        assert!(
            game.debug_state()?
                .console_lines
                .last()
                .unwrap()
                .message
                .contains("Hierarchy cycle")
        );
        game.execute_console(
            "leaf.Parent=null; rootGroup.Transform=new Transform(); branch.Children.length",
        )?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "0"
        );
        assert_eq!(game.snapshot()?[2].transform.position, [5., 0., -2.]);
        game.shutdown()
    }

    #[test]
    fn animation_rig_canvas_and_rehydration() -> Result<()> {
        let path = std::env::temp_dir().join(format!("aghari-motion-{}.ts", std::process::id()));
        std::fs::write(
            &path,
            r#"
import * as Motion from "@engine/animation";
import * as UI from "@engine/ui";
@Script
@Global
class Demo extends Runtime{
 override OnInit(){
 const box=Construct.Mesh("box");
 const a=Motion.Tween(box,Motion.Channel.PositionY,8,1,Motion.Easing.In);
 const hud=UI.Create("hud",[UI.TextSpace({id:"label",x:1})]);
 UI.Tween(hud,"label","x",9,1,"Linear");
 const s=new Motion.Skeleton();
 const b=s.AddBone("start"),m=s.AddBone("middle",b,[1,0,0]),end=s.AddBone("end",m,[2,0,0]);
 if(s.SolveIK([b,m,end],[1,1,0])>.002)throw Error("IK failed");
 try{a.Import('{"keys":[{"channel":"foo","time":0,"value":1}]}');throw Error("bad channel accepted")}catch(e){if(!(e instanceof RangeError))throw e;}
 box.Name="ok";
 }
}
"#,
        )?;
        let (mut game, items) = GameRuntime::load(&path, &[])?;
        std::fs::remove_file(path)?;
        assert_eq!(items.len(), 6);
        assert_eq!(items[0].name, "ok");
        game.update_scripts(0.5)?;
        let state = game.snapshot()?;
        assert_eq!(state[0].transform.position[1], 2.);
        assert_eq!(
            state[1].components.canvas.as_ref().unwrap().children[0].x,
            5.
        );
        assert!(state[2].components.skeleton && state[3].components.bone);
        assert!((state[5].transform.position[1] - 1.).abs() < 0.002);
        game.shutdown()
    }
    #[test]
    fn tsx_graph_contacts_and_switch() -> Result<()> {
        let path = std::env::temp_dir().join(format!("aghari-{}.tsx", std::process::id()));
        std::fs::write(
            &path,
            r#"
import * as UI from "@engine/ui";
import { Graph } from "@engine/nodeImage";
import * as Physics from "@engine/physics";
@Script
@Global
@RunOnContext("Excluded")
class Suppressed extends Runtime{ override OnInit(){Construct.Mesh("unexpected")} }
@Script
@Global
@RunOnContext("Other")
@RunOnContext("Default")
class Demo extends Runtime{
 override OnInit(){
 if(Runtime.Context.name !== "Default") throw Error("wrong context");
 const g=new Graph(16);
 const output=g.Sine();
 g.Connect(g.Time(),output,"Input").SetOutput(output);
 g.Noise({scale:3});
 if(g.output!==output)throw Error("implicit output");
 const box=Construct.Mesh("box");box.Texture=g.publish("stars");
 const floor=Construct.BoxCollider();floor.Transform=new Transform(new Vector3(0,-2,0));
 Physics.attach(box,{shape:"Sphere"});
 Physics.onContact(box,(other,phase)=>{if(phase==="enter")box.Name="landed";});
 const canvas=<UI.Canvas name="test"><UI.Button id="go" onClick={()=>Scene.Switch("Next",{score:42})}>Go</UI.Button></UI.Canvas>;
 Scene.OnSceneSwitched(p=>box.Name="score"+p.score);
 }
}
 "#,
        )?;
        let (mut game, items) = GameRuntime::load(&path, &[])?;
        std::fs::remove_file(path)?;
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].components.parent, Some(items[2].id));
        assert_eq!(
            items[0].appearance.material.as_deref(),
            Some("runtime:stars.ahimage")
        );
        assert_eq!(
            items[3].components.canvas.as_ref().unwrap().children[0].text,
            "Go"
        );
        for _ in 0..100 {
            game.update_scripts(1. / 60.)?;
        }
        let items = game.snapshot()?;
        assert_eq!(items[0].name, "landed");
        assert!((items[0].transform.position[1] + 1.).abs() < 0.01);
        game.click(3, "go")?;
        game.snapshot()?;
        let request = game.request.take().unwrap();
        assert_eq!(request.name, "Next");
        let meshes = HashMap::from([("cube".into(), primitive_geometry("cube")?)]);
        game.switch(&request, &[], &meshes)?;
        assert_eq!(game.snapshot()?[0].name, "score42");
        Ok(())
    }
    #[test]
    fn expanded_scene_contract() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.set_resolution(1024, 768)?;
        game.execute_console(r#"(()=>{
          const root=Construct.Folder("root"),group=Construct.Group(),child=Construct.Mesh("child");
          group.Parent=root;child.Parent=group;child.Properties.red=true;
          Debug.Assert(root.FindByProperty("red",true)===child && group.FindById(root.Id)===null,"subtree");
          Debug.Assert(Scene.Query({group:root,active:true,component:Component.Mesh})[0]===child,"query");
          const p=new Vector3(1,2,-3);
          group.SetWorldTransform(new Vector3(3,4,0),new Vector3(.3,.4,.5),new Vector3(2,3,4));
          child.Transform.LocalPosition=p;
          Debug.Assert(child.Transform.LocalPosition.EpsilonEquals(p),"local");
          group.Transform.Translate(p);
          Debug.Assert(child.Transform.WorldPosition.EpsilonEquals(group.LocalToWorldPoint(p)),"translate");
          Debug.Assert(child.WorldToLocalPoint(child.LocalToWorldPoint(p)).EpsilonEquals(p),"inverse");
          const camera=Construct.Camera();
          camera.Transform.LookAt(new Vector3(2,1,7));
          for(const mode of [Projection.Perspective,Projection.Orthographic]){
           camera.PerspectiveMode=mode;
           const world=camera.ScreenToWorldPoint(new Vector2(110,260),5),s=camera.WorldToScreenPoint(world);
           Debug.Assert(Math.abs(s.X-110)<1e-6&&Math.abs(s.Y-260)<1e-6,"projection");
           Debug.Assert(camera.ScreenPointToRay(new Vector2(512,384)).Direction.EpsilonEquals(camera.Forward),"forward");
          }
          let count=0;Scene.Once("ping",n=>{count+=n;Scene.Emit("ping",5)});Scene.Emit("ping",3);
          Debug.Assert(count===3,"once");
          const random=new Random(13),first=random.Next();random.SetSeed(13);Debug.Assert(random.Next()===first,"random");
          Debug.Sample("s",3);Debug.Sample("s",5);Debug.Assert(Debug.Snapshot().samples.s.mean===4);
          child.Observe("Properties.label",v=>child.Name=v);child.Properties.label="watched";
          child.Mesh.SetVertexPosition(0,0,0,0);
          return "ready"
        })()"#)?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "ready"
        );
        let entities = game.update(0.01)?;
        assert_eq!(entities[2].name, "watched");
        assert_eq!(game.mesh_cache.len(), 1);
        game.execute_console("Scene.FindByName('root').Remove()")?;
        assert_eq!(game.update(0.01)?.len(), 1);
        assert!(game.mesh_cache.is_empty());
        game.shutdown()
    }
    #[test]
    fn large_body_sweep_preserves_contact_order_masks_and_child_motion() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"(()=>{
          const mover=Construct.RigidBody("m",{gravity:0,velocity:[120,0,0],sensor:true,collidesWith:1});
          const visual=Construct.Mesh("child");
          visual.Parent=mover;
          visual.Position=[0,2,0];
          for(let i=0;i<80;i++){
            const item=Construct.RigidBody(String(i),{mode:"Static",layer:i===1?1:0});
            item.Position=[i===0?1.4:i<=2 ? 0.6:i*4,0,0];
          }
          mover.OnCollision((e,phase)=>mover.Name+=e.Name+phase);
          return "ready";
        })()"#)?;
        let frame = game.update(1. / 120.)?;
        assert_eq!(frame.len(), 82);
        assert_eq!(frame[0].name, "m0enter2enter");
        assert_eq!(frame[1].transform.position, [1., 2., 0.]);
        assert_eq!(frame[1].components.parent, Some(frame[0].id));
        assert_eq!(game.update(1. / 120.)?[0].name, "m0enter2enter2exit0stay");
        game.shutdown()
    }
    #[test]
    fn capsule_sweep_body_ownership_and_query_layers() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"(()=>{
          const m=Construct.Mesh("fast");
          m.Position=[0,5,0];
          Physics.Attach(m,{shape:"Capsule",size:[1,3,1],velocity:new Vector3(0,-1500,0),layer:2,collidesWith:2,continuous:true,bounce:0});
          const b=m.Parent;
          const floor=Construct.RigidBody("floor",{mode:"Static",layer:1,collidesWith:4,size:[10,.1,10],bounce:0});
          const hit=Physics.Raycast([0,5,-10],[0,0,1],{layerMask:4});
          Debug.Assert(hit.Entity===b && Math.abs(hit.Distance-9.5)<.001,"capsule cast");
          Debug.Assert(!Physics.RaycastAny([0,5,-10],[0,0,1],{layerMask:2}),"filter");
          b.Queryable=false;
          Debug.Assert(!Scene.FindById(b.Id) && !Physics.OverlapsSphere(b.Position,.01),"queryable");
          b.Queryable=true;
          m.OnCollision((e,phase,hit)=>{if(e===floor && hit.normal.Y>0 && hit.impulse>=0)m.Name+=phase});
          const t=Construct.Group("task");Schedule.Delay(0,()=>m.Name="leaked",{owner:t});t.Remove();
          return "ready"
        })()"#)?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "ready"
        );
        let items = game.update(1. / 60.)?;
        assert_eq!(items[0].name, "fastenterstay");
        assert!((items[0].transform.position[1] - 1.55).abs() < 0.001);
        assert!(items[0].components.body.is_none());
        game.execute_console("Physics.SetVelocity(Scene.Entities[0],[0,8,0])")?;
        assert_eq!(game.update(1. / 120.)?[0].name, "fastenterstayexit");
        game.execute_console("Scene.Entities[0].Remove()")?;
        assert_eq!(game.snapshot()?.len(), 1);
        game.shutdown()
    }
    #[test]
    fn rich_property_roundtrip_and_input() -> Result<()> {
        let path =
            std::env::temp_dir().join(format!("aghari-properties-{}.ts", std::process::id()));
        std::fs::write(
            &path,
            r#"
import * as Input from "@engine/builtin/input";
@Script
class Probe extends Runtime {
  @Property({group:"World",min:0,max:10,step:.25,tooltip:"Speed"}) speed=3;
  @Property({type:"entity"}) other=null;
  @Property({type:"asset"}) path="rock.mat";
  @Property({choices:["A","B"]}) choice="B";
  @Property() tint=Color.FromHex('#abcdef');
  @Property() values=[1,2,3];
  override OnInit(){
    Input.BindAxis("x","Key.A","Key.D");
    if(this.other.Name==="other"&&this.tint.ToBytes()[0]===171&&this.values[1]===2)this.Entity.Name="ok";
  }
  override OnUpdate(){this.Entity.Name+=Input.Axis("x");}
}
"#,
        )?;
        let mut scripts = GameRuntime::inspect_scripts(&path)?;
        let props = &mut scripts[0].properties;
        assert_eq!(props[0].options["tooltip"], "Speed");
        props[1].value = serde_json::json!(4);
        let mut root = crate::ui::new_entity(2, "probe", None, false);
        root.scripts = scripts;
        let (mut game, _) = GameRuntime::load(
            &path,
            &[root, crate::ui::new_entity(4, "other", None, false)],
        )?;
        std::fs::remove_file(path)?;
        game.input(&[serde_json::json!({"kind":"Down","code":"Key.A"})])?;
        let items = game.update(1. / 60.)?;
        assert_eq!(items[0].name, "ok-1");
        assert_eq!(items[0].scripts[0].properties[1].value, 4);
        game.shutdown()
    }
    #[test]
    fn hot_reload_preserves_state_and_fixed_order() -> Result<()> {
        let path = std::env::temp_dir().join(format!("aghari-reload-{}.ts", std::process::id()));
        let src = r#"
@Global
@Script
class Controller extends Runtime {
  value=0;
  override OnInit(){Construct.Mesh("Probe")}
  override OnFixedUpdate(dt:number){this.value+=1}
  override OnUpdate(dt:number){this.value*=10}
  override OnLateUpdate(dt:number){Scene.Entities[0].Name="v1-"+this.value}
}
"#;
        std::fs::write(&path, src)?;
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        assert_eq!(game.update(1. / 60.)?[0].name, "v1-20");
        std::fs::write(&path, src.replace("v1-", "v2-"))?;
        game.reload()?;
        std::fs::remove_file(path)?;
        let state = game.update(1. / 60.)?;
        assert_eq!(state.len(), 1);
        assert_eq!(state[0].name, "v2-220");
        game.execute_console("Scene.Paused=true")?;
        assert_eq!(game.update(1. / 60.)?[0].name, "v2-220");
        game.shutdown()
    }
    #[test]
    fn casts_bindings_audio_and_terrain() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(r#"(()=>{
          const p=new Vector3(),d=new Vector3(0,0,1);
          const ball=Construct.SphereCollider(),box=Construct.BoxCollider();
          ball.Transform.WorldPosition=d.Scale(3);
          box.Transform.WorldPosition=d.Scale(6);
          Debug.Assert(Physics.Shapecast(p,d,{radius:.25}).length===2,"sweep");
          Debug.Assert(Physics.Shapecast(p,d,{halfExtents:new Vector3(.5,.5,.5)})[1].Distance===5,"box sweep");
          const mesh=Construct.Mesh("solid");Debug.Assert(Physics.OverlapSphere(p,.1).includes(mesh),"solid interior");mesh.Remove();
          Debug.Assert(Physics.Raycast(p,d,{ignore:ball}).Entity===box,"ignore");
          Debug.Assert(!Scene.RaycastAny(p,d,{maxDistance:2}),"limit");
          Debug.Assert(Physics.OverlapSphere(d.Scale(3),.2)[0]===ball);
          Debug.Assert(Scene.OverlapsBox(d.Scale(6),new Vector3(1,1,1)));
          const action=Construct.InputBinding("Jump",["Key.J"]);action.Once("pressed",()=>action.Name="hit");
          const s=Audio.Play("rain.wav",{volume:.25});Audio.Pause(s);Audio.SetPitch(s,2);
          const t=Construct.Terrain();t.Terrain.water=true;t.Terrain.level=2;
          const terrain=t.Terrain;
          terrain.SetHeights(new Float32Array(4225).fill(2));
          terrain.SetHeight(0,0,3);
          Debug.Assert(terrain.HeightAt(.25,0)===2.5,"triangle interpolation");
          const hit=Physics.Raycast(new Vector3(.25,8,0),new Vector3(0,-1,0));
          Debug.Assert(hit.Entity===t && Math.abs(hit.Position.Y-2.5)<1e-5,"terrain hit");
          terrain.materials.push("sand.mat");
          terrain.SetPaint(0,0,1,.4);
          Debug.Assert(terrain.PaintAt(0,0,1)===.4 && terrain.PaintAt(0,0,0)===.6,"normalized paint");
          terrain.SetHeights(new Float32Array(4225));
          const cube=Construct.RigidBody();cube.Transform.WorldPosition=new Vector3(0,1,0);
          return "ready"
        })()"#)?;
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "ready"
        );
        game.input(&[serde_json::json!({"kind":"Down","code":"Key.J"})])?;
        let items = game.update(0.02)?;
        assert_eq!(items[2].name, "hit");
        let audio = items[3].components.audio.as_ref().unwrap();
        assert!(audio.paused && audio.pitch == 2.);
        assert!(items[5].transform.position[1] > 1.);
        game.shutdown()
    }
    #[test]
    fn scene_queries_camera_memory_and_streaming() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, empty) = GameRuntime::load(&path, &[])?;
        assert!(empty.is_empty());
        game.execute_console(r#"(()=>{
            const camera=Construct.Camera();
            Scene.UsedCamera=camera;
            camera.Transform=new Transform(new Vector3(1,2,-6));
            camera.FieldOfView=67;
            camera.PerspectiveMode="Orthographic";
            camera.Frozen=true;
            camera.Transform=new Transform(new Vector3(4,5,6));
            const mesh=Construct.Mesh("Box");
            mesh.ColorTint=new Vector3(1,0.5,0.25);
            mesh.Material="Daylight/Water.mat";
            Scene.AssetStreaming=false;
            const block=Scene.AllocateMemory(32);
            const bytes=Scene.Memory;
            Scene.FreeMemory(block);
            const d=new Vector3(0,0,2);
            const o=new Vector3(0,0,-5);
            const edge=Physics.Shapecast(new Vector3(1.3,0,-5),d,{radius:0.5})[0];
            const ray=Physics.Raycast(o,d);
            const miss=Physics.Raycast(o,d,{maxDistance:3});
            return [bytes,Scene.Memory,ray.Entity.Name,ray.Distance,ray.Normal.Z,edge.Distance.toFixed(2),miss===null,camera.ScreenResolution.Width].join(",");
        })()"#)?;
        let scene = game.update(0.125)?;
        let camera = scene[0].camera;
        assert!(camera.active && camera.frozen);
        assert_eq!(camera.mode, Projection::Orthographic);
        assert_eq!(camera.fov, 67.);
        assert_eq!(camera.position, [1., 2., -6.]);
        assert_eq!(scene[1].appearance.tint, [1., 0.5, 0.25]);
        assert_eq!(
            scene[1].appearance.material.as_deref(),
            Some("Daylight/Water.mat")
        );
        assert!(!game.streaming);
        let debug = game.debug_state()?;
        assert_eq!(
            debug.console_lines.last().unwrap().message,
            "32,0,Box,4,-1,3.60,true,960"
        );
        game.set_resolution(1111, 700)?;
        game.execute_console("Scene.UsedCamera.Frozen=false; [Scene.Uptime,Scene.UsedCamera.ScreenResolution.Width].join(',')")?;
        assert_eq!(game.snapshot()?[0].camera.position, [4., 5., 6.]);
        assert_eq!(
            game.debug_state()?.console_lines.last().unwrap().message,
            "0.125,1111"
        );
        game.shutdown()
    }

    #[test]
    fn shared_geometry_survives_reassignment_and_topology_updates() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console("globalThis.a=Construct.Mesh('A');globalThis.b=Construct.Mesh('B');globalThis.m=a.Mesh;b.Mesh=m;m.SetVertexPosition(0,0,2,0)")?;
        let first = game.snapshot()?;
        let original = first[0].mesh_data.as_ref().unwrap();
        assert!(Arc::ptr_eq(original, first[1].mesh_data.as_ref().unwrap()));
        assert!(Arc::ptr_eq(
            original,
            game.snapshot()?[1].mesh_data.as_ref().unwrap()
        ));
        game.execute_console("a.Mesh=b.Mesh=Geometry.Mesh.CreatePrimitive('sphere');void 0")?;
        assert!(game.snapshot()?.iter().all(|e| e.mesh_data.is_none()));
        game.execute_console("a.Mesh=m;void 0")?;
        assert_eq!(
            game.snapshot()?[0].mesh_data.as_ref().unwrap().vertices[0].position,
            [0., 2., 0.]
        );
        game.execute_console("m.SetIndex(0,3)")?;
        assert_eq!(
            game.snapshot()?[0].mesh_data.as_ref().unwrap().indices[0],
            3
        );
        game.execute_console("m.SetVertexPosition(0,1e100,2,3)")?;
        assert!(game.snapshot().is_err());
        game.shutdown()
    }

    #[test]
    fn attached_script_ripples_mesh_vertices_over_time() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let entity = SceneEntity {
            components: Default::default(),
            id: 1,
            name: "Ripple Mesh".to_owned(),
            enabled: true,
            mesh_kind: Some("cube".to_owned()),
            mesh_primitive: Some("cube".to_owned()),
            mesh_data: None,
            appearance: Default::default(),
            camera: Default::default(),
            is_camera: false,
            scripts: vec![SceneScript {
                name: "MeshRipple".to_owned(),
                properties: Vec::new(),
            }],
            transform: EngineTransform::default(),
        };
        let (mut game, initial) = GameRuntime::load(&path, &[entity])?;
        assert_eq!(initial.len(), 1);
        assert!(initial[0].mesh_data.is_none());
        let original_mesh = primitive_geometry("cube")?;

        let advanced = game.update(0.25)?;
        let deformed = advanced[0].mesh_data.as_ref().unwrap();
        assert!(
            original_mesh
                .vertices
                .iter()
                .zip(&deformed.vertices)
                .any(|(before, after)| (before.position[1] - after.position[1]).abs() > 0.01)
        );
        assert_eq!(
            advanced[0].mesh_data.as_ref().unwrap().indices,
            original_mesh.indices
        );

        let mut edited = advanced[0].clone();
        edited.transform.position = [4.0, 5.0, 6.0];
        game.set_entity_state(&edited)?;
        let edited_scene = game.snapshot()?;
        assert_eq!(edited_scene[0].transform.position, [4.0, 5.0, 6.0]);

        let mut invalid = edited.clone();
        invalid.transform.position[0] = f32::NAN;
        assert!(game.set_entity_state(&invalid).is_err());

        game.shutdown()
    }

    #[test]
    fn geometry_module_loads_assets_and_applies_vertex_edits() -> Result<()> {
        let directory =
            std::env::temp_dir().join(format!("aghari-engine-geometry-api-{}", std::process::id()));
        std::fs::create_dir_all(&directory)?;
        let script_path = directory.join("game.ts");
        let mesh_path = directory.join("triangle.obj");
        std::fs::write(&mesh_path, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n")?;
        std::fs::write(
            &script_path,
            r#"
import * as Geometry from "@engine/geometry";
@Script
@RequireComponent("mesh")
class AssetMeshProbe extends Runtime {
  override OnInit(): void {
    const mesh = Geometry.Mesh.LoadFromPath("triangle.obj");
    mesh.SetVertex(0, new Vector3(0, 0.5, 0));
    mesh.RecalculateNormals();
    this.entity!.Mesh = mesh;
  }
}
"#,
        )?;
        let mesh = crate::geometry::load_mesh(&mesh_path)?;
        let library = HashMap::from([("asset:triangle.obj".to_owned(), mesh)]);
        let entity = SceneEntity {
            components: Default::default(),
            id: 2,
            name: "Asset mesh".to_owned(),
            enabled: true,
            mesh_kind: Some("asset:triangle.obj".to_owned()),
            mesh_primitive: None,
            mesh_data: None,
            appearance: Default::default(),
            camera: Default::default(),
            is_camera: false,
            scripts: vec![SceneScript {
                name: "AssetMeshProbe".to_owned(),
                properties: Vec::new(),
            }],
            transform: EngineTransform::default(),
        };
        let result =
            GameRuntime::load_with_mesh_library(&script_path, &[entity], &library, [960, 640])
                .and_then(|(mut game, entities)| {
                    let mesh = entities[0].mesh_data.as_ref().unwrap();
                    assert_eq!(entities[0].mesh_kind.as_deref(), Some("asset:triangle.obj"));
                    assert_eq!(entities[0].mesh_primitive, None);
                    assert_eq!(mesh.vertices[0].position, [0.0, 0.5, 0.0]);
                    game.shutdown()
                });
        let _ = std::fs::remove_dir_all(&directory);
        result
    }

    #[test]
    fn construct_mesh_factory_uses_the_selected_primitive() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "aghari-engine-mesh-factory-{}.ts",
            std::process::id()
        ));
        std::fs::write(
            &path,
            r#"
import * as Geometry from "@engine/geometry";
@Script
@Global
class MeshFactory extends Runtime {
  override OnInit(): void {
    Construct.Mesh("Torus", Geometry.Primitive.Torus);
  }
}
"#,
        )?;
        let result = (|| {
            let (mut game, entities) = GameRuntime::load(&path, &[])?;
            assert_eq!(entities.len(), 1);
            assert_eq!(entities[0].mesh_kind.as_deref(), Some("torus"));
            assert_eq!(entities[0].mesh_primitive.as_deref(), Some("torus"));
            assert!(entities[0].mesh_data.is_none());
            game.shutdown()
        })();
        let _ = std::fs::remove_file(path);
        result
    }

    #[test]
    fn attached_scripts_expose_and_update_decorated_properties() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let definitions = GameRuntime::inspect_scripts(&path)?;
        assert_eq!(definitions.len(), 2);
        assert_eq!(definitions[1].name, "PrismControls");
        assert_eq!(definitions[0].name, "MeshRipple");
        assert_eq!(definitions[0].properties.len(), 3);

        let entity = SceneEntity {
            components: Default::default(),
            id: 21,
            name: "Test Cube".to_owned(),
            enabled: true,
            mesh_kind: Some("cube".to_owned()),
            mesh_primitive: Some("cube".to_owned()),
            mesh_data: None,
            appearance: Default::default(),
            camera: Default::default(),
            is_camera: false,
            scripts: vec![SceneScript {
                name: "MeshRipple".to_owned(),
                properties: Vec::new(),
            }],
            transform: EngineTransform::default(),
        };
        let (mut game, initial) = GameRuntime::load(&path, &[entity])?;
        assert_eq!(initial.len(), 1);
        assert_eq!(initial[0].scripts[0].properties.len(), 3);
        assert_eq!(initial[0].scripts[0].properties[2].property_type, "number");

        let mut edited = initial[0].clone();
        edited.scripts[0].properties[0].value = serde_json::json!(2.0);
        game.set_entity_state(&edited)?;
        let updated = game.update(0.5)?;
        assert!(updated[0].mesh_data.is_some());
        game.shutdown()
    }

    #[test]
    fn shutdown_hook_property_changes_are_preserved_in_scene_snapshots() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "aghari-engine-shutdown-property-test-{}.ts",
            std::process::id()
        ));
        std::fs::write(
            &path,
            r#"
@Script
class ShutdownProbe extends Runtime {
  @Property() value = 1;
  override OnScriptRemove(): void {
    this.value = 3;
  }
}
"#,
        )?;
        let entity = SceneEntity {
            components: Default::default(),
            id: 1,
            name: "Shutdown Probe".to_owned(),
            enabled: true,
            mesh_kind: None,
            mesh_primitive: None,
            mesh_data: None,
            appearance: Default::default(),
            camera: Default::default(),
            is_camera: false,
            scripts: vec![SceneScript {
                name: "ShutdownProbe".to_owned(),
                properties: vec![SceneProperty {
                    options: Default::default(),
                    name: "value".to_owned(),
                    property_type: "number".to_owned(),
                    value: serde_json::json!(2.0),
                }],
            }],
            transform: EngineTransform::default(),
        };
        let result = (|| {
            let (mut game, _) = GameRuntime::load(&path, &[entity])?;
            game.shutdown()?;
            let scene = game.snapshot()?;
            assert_eq!(
                scene[0].scripts[0].properties[0].value,
                serde_json::json!(3)
            );
            Ok(())
        })();
        let _ = std::fs::remove_file(path);
        result
    }

    #[test]
    fn fixed_updates_cap_stall_catch_up_work() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "aghari-engine-fixed-update-test-{}.ts",
            std::process::id()
        ));
        std::fs::write(
            &path,
            r#"
@FixUpdate
@Script
class FixedProbe extends Runtime {
  override OnUpdate(_deltaSeconds: number): void {
    if (!this.entity) return;
    const transform = this.entity.Transform;
    this.entity.Transform = new Transform(
      transform.Position,
      new Vector3(transform.Rotation.X + 1, transform.Rotation.Y, transform.Rotation.Z),
      transform.Scale,
    );
  }
}
"#,
        )?;
        let result = (|| {
            let entity = SceneEntity {
                components: Default::default(),
                id: 1,
                name: "Fixed Probe".to_owned(),
                enabled: true,
                mesh_kind: Some("cube".to_owned()),
                mesh_primitive: Some("cube".to_owned()),
                mesh_data: None,
                appearance: Default::default(),
                camera: Default::default(),
                is_camera: false,
                scripts: vec![SceneScript {
                    name: "FixedProbe".to_owned(),
                    properties: Vec::new(),
                }],
                transform: EngineTransform::default(),
            };
            let (mut game, _) = GameRuntime::load(&path, &[entity])?;
            let updated = game.update(10_000.0)?;
            assert_eq!(updated[0].transform.rotation[0], 5.0);
            game.shutdown()
        })();
        let _ = std::fs::remove_file(path);
        result
    }

    #[test]
    fn builtin_debug_module_console_and_runtime_flag_work() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "aghari-engine-debug-test-{}.ts",
            std::process::id()
        ));
        std::fs::write(
            &path,
            r#"
import * as Out from "@engine/builtin/debug";
Out.Console.Oneln("debug module ready");
Out.Console.Oneln("Warning: sample warning");
try {
  throw new Error("handled failure");
} catch (error) {
  Out.Console.Oneln("caught", error);
}
@Script
@Global
class DebugProbe extends Runtime {
  override OnUpdate(_deltaSeconds: number): void {
    const input = Out.Console.Getln();
    if (input) Out.Console.Oneln("input", input);
  }
}
"#,
        )?;
        let result = (|| {
            let (mut game, _) = GameRuntime::load(&path, &[])?;
            let initial = game.debug_state()?;
            assert!(initial.enabled);
            assert!(
                initial
                    .console_lines
                    .iter()
                    .any(|line| line.message == "debug module ready")
            );
            assert!(
                initial
                    .console_lines
                    .iter()
                    .any(|line| line.message.starts_with("caught Error: handled failure"))
            );
            let warning = initial
                .console_lines
                .iter()
                .find(|line| line.message == "Warning: sample warning")
                .context("warning console output was not logged")?;
            assert_eq!(warning.severity, ConsoleSeverity::Warning);
            assert!(!warning.timestamp.is_empty());

            game.execute_console("throw new Error('console failure')")?;
            game.update(0.0)?;
            let console = game.debug_state()?;
            assert!(
                console
                    .console_lines
                    .iter()
                    .any(|line| line.message.contains("Uncaught Error: console failure"))
            );
            assert!(
                console
                    .console_lines
                    .iter()
                    .any(|line| line.message == "input throw new Error('console failure')")
            );

            let input_line = "Out.Viewport.ShowWireframe = true; Out.Viewport.ShowNormals = true; Out.Console.Getln()";
            game.execute_console(input_line)?;
            let console = game.debug_state()?;
            assert!(console.show_wireframe);
            assert!(console.show_normals);
            assert!(
                console
                    .console_lines
                    .iter()
                    .any(|line| line.message == input_line)
            );

            game.execute_console("Out.EnableRuntimeDebug = false")?;
            assert!(!game.debug_state()?.enabled);
            game.shutdown()
        })();
        let _ = std::fs::remove_file(path);
        result
    }

    #[test]
    fn script_errors_are_logged_without_stopping_other_scripts() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "aghari-engine-script-errors-test-{}.ts",
            std::process::id()
        ));
        std::fs::write(
            &path,
            r#"
@Script
@RequireComponent("mesh")
class RequiresMesh extends Runtime {}

@Script
@Global
class ConstructionFailure extends Runtime {
  constructor() {
    super();
    throw new Error("constructor failure");
  }
}

@Script
@Global
class InitFailure extends Runtime {
  override OnInit(): void {
    throw new Error("init failure");
  }
  override OnUpdate(_deltaSeconds: number): void {
    Out.Console.Oneln("init failure should not update");
  }
}

@Script
@Global
class UpdateFailure extends Runtime {
  override OnUpdate(_deltaSeconds: number): void {
    throw new Error("update failure");
  }
}

@Script
class Unattached extends Runtime {
  override OnInit(): void { Construct.Group("unexpected"); }
}
@Script
@Global
class Healthy extends Runtime {
  override OnUpdate(_deltaSeconds: number): void {
    Out.Console.Oneln("healthy update");
  }
}
"#,
        )?;
        let result = (|| {
            let entity = SceneEntity {
                components: Default::default(),
                id: 1,
                name: "Empty".to_owned(),
                enabled: true,
                mesh_kind: None,
                mesh_primitive: None,
                mesh_data: None,
                appearance: Default::default(),
                camera: Default::default(),
                is_camera: false,
                scripts: vec![SceneScript {
                    name: "RequiresMesh".to_owned(),
                    properties: Vec::new(),
                }],
                transform: EngineTransform::default(),
            };
            let (mut game, _) = GameRuntime::load(&path, &[entity])?;
            game.update(0.0)?;
            game.update(0.0)?;

            assert_eq!(game.snapshot()?.len(), 1);
            let console = game.debug_state()?.console_lines;
            assert!(
                console
                    .iter()
                    .any(|line| line.message.starts_with("Warning: Unattached"))
            );
            assert!(console.iter().any(|line| {
                line.message.contains("RequiresMesh.requirements")
                    && line.message.contains("requires component \"mesh\"")
            }));
            assert!(console.iter().any(|line| {
                line.message.contains("ConstructionFailure.construction")
                    && line.message.contains("constructor failure")
            }));
            assert!(console.iter().any(|line| {
                line.message
                    .contains("InitFailure.OnInit: Error: init failure")
            }));
            assert!(console.iter().any(|line| {
                line.message
                    .contains("UpdateFailure.OnUpdate: Error: update failure")
            }));
            let expected_line = std::fs::read_to_string(&path)?
                .lines()
                .position(|line| line.contains("throw new Error(\"update failure\")"))
                .context("test error line was not found")?
                + 1;
            let update_error = console
                .iter()
                .find(|line| line.message.contains("UpdateFailure.OnUpdate"))
                .context("update error was not logged")?;
            assert_eq!(
                update_error.source.as_deref(),
                Some(path.to_string_lossy().as_ref())
            );
            assert_eq!(update_error.line, Some(expected_line as u32));
            assert_eq!(
                console
                    .iter()
                    .filter(|line| line.message == "healthy update")
                    .count(),
                2
            );
            assert!(
                !console
                    .iter()
                    .any(|line| line.message == "init failure should not update")
            );
            game.shutdown()
        })();
        let _ = std::fs::remove_file(path);
        result
    }
}

#[test]
fn event_scopes_priority_and_profile() -> Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
    let (mut game, _) = GameRuntime::load(&path, &[])?;
    game.execute_console(
        r#"(()=>{
        const s=Construct.Skeleton("rig"), b=s.AddBone("a"), e=s.AddBone("b",b,[1,0,0]);
        const log=[];
        Scene.Once("done",()=>log.push("once"),{priority:10,filter:v=>v>0});
        Scene.On("done",(v,source)=>log.push(source.Name));
        b.On("done",()=>log.push("parent"));
        e.Bubble("done",0);
        e.Bubble("done",1);
        s.Broadcast("done",2,{name:"a"});
        const stop=s.TrackIK([b,e],[0,1,0]);
        stop();
        return log.join(",")==="parent,b,parent,once,b,parent" && Scene.ListenerCount("done")===1;
    })()"#,
    )?;
    assert_eq!(
        game.debug_state()?.console_lines.last().unwrap().message,
        "true"
    );
    game.profile_state(true)?;
    game.update_scripts(0.01)?;
    let rows = game.profile_state(true)?.resources;
    assert!(
        rows.iter()
            .any(|(label, n, _)| label == "Engine / Physics" && *n == 1)
    );
    assert!(rows.iter().any(|(label, _, _)| label.contains("OnUpdate")));
    game.shutdown()
}
