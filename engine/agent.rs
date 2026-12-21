//! Ordered JSON Lines commands on the process's own stdin. No listener or file watcher.
use crate::{
    material::{Catalog, Lighting},
    renderer::EngineTransform,
    script::{Appearance, CameraSettings, RuntimeDebugState, SceneEntity, SceneScript},
    ui::{self, EngineMode, EngineUi, ProfilerSnapshot, UiCommand, UiFrame},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::BufRead,
    sync::mpsc::{self, Receiver, TryRecvError},
};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Boolean {
        operation: crate::csg::Operation,
        ids: Vec<u32>,
    },
    ImportRig {
        name: String,
    },
    PlayInput {
        code: String,
        down: bool,
    },
    Inspect,
    Context {
        name: String,
        settings: Option<Value>,
    },
    RecoverScene {
        name: String,
    },
    Autosave,
    TerrainNoise {
        id: u32,
        noise: crate::terrain_noise::Noise,
        strength: f32,
    },
    Scenes,
    NewScene {
        name: String,
    },
    SaveScene {
        name: String,
    },
    OpenScene {
        name: String,
    },
    NodeImage {
        name: String,
        graph: crate::node_image::Graph,
        #[serde(default)]
        replace: bool,
    },
    Material {
        name: String,
        material: crate::material::Material,
        #[serde(default)]
        replace: bool,
    },
    EditImage {
        #[serde(default)]
        name: String,
    },
    EditMaterial {
        name: String,
    },
    EditCanvas {
        id: u32,
    },
    EditAnimation {
        id: u32,
        time: Option<f32>,
        #[serde(default)]
        in_scene: bool,
        element: Option<String>,
    },
    SelectMany {
        ids: Vec<u32>,
    },
    Snap {
        enabled: bool,
        grid: Option<f32>,
        angle: Option<f32>,
        scale: Option<f32>,
    },
    SaveAnimation {
        name: String,
        clip: crate::motion::Clip,
    },
    LoadAnimation {
        name: String,
    },
    CloseEditor,
    PressButton {
        id: u32,
        key: String,
    },
    Undo,
    Redo,
    Key {
        key: String,
        #[serde(default)]
        ctrl: bool,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        alt: bool,
    },
    Pointer {
        x: f32,
        y: f32,
        pressed: Option<bool>,
        #[serde(default)]
        ctrl: bool,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        alt: bool,
    },
    Click {
        x: f32,
        y: f32,
        #[serde(default)]
        secondary: bool,
    },
    Pick {
        x: f32,
        y: f32,
    },
    Gizmo {
        mode: ui::GizmoMode,
        local: Option<bool>,
    },
    Property {
        id: u32,
        script: String,
        name: String,
        value: Value,
    },
    SavePrefab {
        id: u32,
        path: String,
    },
    Instantiate {
        path: String,
    },
    Add {
        name: String,
        mesh: Option<String>,
        camera: Option<CameraSettings>,
        transform: Option<EngineTransform>,
        appearance: Option<Appearance>,
        scripts: Option<Vec<String>>,
        components: Option<crate::project::Components>,
    },
    Edit {
        id: u32,
        name: Option<String>,
        mesh: Option<String>,
        enabled: Option<bool>,
        camera: Option<CameraSettings>,
        transform: Option<EngineTransform>,
        appearance: Option<Appearance>,
        scripts: Option<Vec<String>>,
        components: Option<crate::project::Components>,
    },
    Select {
        id: Option<u32>,
    },
    Delete {
        id: u32,
    },
    Play,
    Stop,
    Console {
        source: String,
    },
    Resize {
        width: u32,
        height: u32,
    },
    Lighting {
        settings: Lighting,
    },
    Measure {
        frames: usize,
    },
    Capture {
        name: String,
        #[serde(default)]
        editor: bool,
    },
    Quit,
}

pub struct Session {
    input: Receiver<String>,
    remaining: usize,
    samples: Vec<ProfilerSnapshot>,
    pub capture: Option<(String, bool)>,
    pub quit: bool,
    reply: Option<Value>,
}

pub struct State<'a> {
    pub inputs: &'a mut Vec<Value>,
    pub window: &'a mut sdl3::video::Window,
    pub ui: &'a mut EngineUi,
    pub frame: &'a mut UiFrame,
    pub mode: EngineMode,
    pub entities: &'a [SceneEntity],
    pub scripts: &'a [SceneScript],
    pub manager: &'a crate::assets::AssetManager,
    pub status: &'a str,
    pub catalog: &'a Catalog,
    pub debug: &'a RuntimeDebugState,
    pub mesh_library: &'a std::collections::HashMap<String, crate::geometry::MeshData>,
}

impl Session {
    pub fn start() -> Self {
        let (tx, input) = mpsc::sync_channel(64);
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Self {
            input,
            remaining: 0,
            samples: Vec::new(),
            capture: None,
            quit: false,
            reply: None,
        }
    }

    pub fn poll(&mut self, state: State<'_>) {
        if self.remaining > 0 {
            return;
        }
        let line = match self.input.try_recv() {
            Ok(line) => line,
            Err(TryRecvError::Disconnected) => {
                self.quit = true;
                return;
            }
            Err(TryRecvError::Empty) => return,
        };
        self.reply = match self.execute(&line, state) {
            Ok(value) => Some(json!({"ok":true,"result":value})),
            Err(error) => Some(json!({"ok":false,"error":format!("{error:#}")})),
        };
    }

    fn execute(&mut self, line: &str, state: State<'_>) -> Result<Value> {
        let cmd: Request = serde_json::from_str(line)?;
        let editor = state.mode == EngineMode::Editor;
        let entity = |id| {
            state
                .entities
                .iter()
                .find(|e| e.id == id)
                .context("unknown entity")
        };
        let mesh_key = |mesh: String| -> Result<String> {
            if matches!(
                mesh.as_str(),
                "cube" | "plane" | "sphere" | "cylinder" | "torus"
            ) {
                return Ok(mesh);
            }
            let path = mesh.trim_start_matches("asset:");
            ensure!(
                state.catalog.meshes.iter().any(|m| m == path),
                "unknown mesh {mesh}"
            );
            Ok(format!("asset:{path}"))
        };
        let scripts_for = |names: Vec<String>| -> Result<Vec<SceneScript>> {
            names
                .into_iter()
                .map(|name| {
                    state
                        .scripts
                        .iter()
                        .find(|s| s.name == name)
                        .cloned()
                        .with_context(|| format!("unknown script {name}"))
                })
                .collect()
        };
        let validate = |e: &SceneEntity| -> Result<()> {
            let mut scene = state
                .entities
                .iter()
                .filter(|v| v.id != e.id)
                .cloned()
                .collect::<Vec<_>>();
            scene.push(e.clone());
            crate::project::validate(&scene)?;
            if let Some(a) = &e.components.audio
                && let Some(path) = &a.clip
            {
                ensure!(state.catalog.audio.contains(path), "Unknown audio {path}");
            }
            if let Some(t) = &e.components.terrain {
                t.check_materials(state.catalog)?;
            }
            if let Some(path) = &e.appearance.material {
                ensure!(
                    state.catalog.materials.contains_key(path)
                        || e.components.decal
                            && path.ends_with(".ahimage")
                            && state.catalog.images.contains(path),
                    "unknown material {path}"
                );
            }
            ensure!(
                (1.0..=179.0).contains(&e.camera.fov),
                "invalid field of view"
            );
            Ok(())
        };
        let commands = &mut state.frame.commands;
        match cmd {
            Request::Scenes => return Ok(json!(crate::project::names())),
            Request::NewScene { name } if editor => {
                commands.push(UiCommand::Scene(crate::project::Operation::New(name)))
            }
            Request::SaveScene { name } if editor => {
                commands.push(UiCommand::Scene(crate::project::Operation::Save(name)))
            }
            Request::OpenScene { name } if editor => {
                commands.push(UiCommand::Scene(crate::project::Operation::Open(name)))
            }
            Request::NodeImage {
                name,
                graph,
                replace,
            } if editor => {
                graph.compile(state.manager)?;
                commands.push(UiCommand::SaveGraph(name, graph, !replace));
            }
            Request::Material {
                name,
                material,
                replace,
            } if editor => {
                material.validate(state.catalog)?;
                commands.push(UiCommand::SaveMaterial(name, material, !replace));
            }
            Request::EditMaterial { name } if editor => {
                let m = state
                    .catalog
                    .materials
                    .get(&name)
                    .context("Unknown material")?;
                state.ui.assets.edit_material(&name, m);
            }
            Request::EditCanvas { id } if editor => {
                ensure!(entity(id)?.components.canvas.is_some(), "Expected canvas");
                state.ui.studio.edit_canvas(id);
            }
            Request::EditImage { name } if editor => {
                state
                    .ui
                    .studio
                    .edit_image(&name, state.manager, &state.ui.asset_folder)?
            }
            Request::Boolean { operation, ids } if editor => {
                commands.push(UiCommand::Boolean(operation, ids))
            }
            Request::SelectMany { ids } if editor => {
                for &id in &ids {
                    entity(id)?;
                }
                state.ui.select_many(ids);
            }
            Request::Snap {
                enabled,
                grid,
                angle,
                scale,
            } if editor => {
                ensure!(
                    grid.is_none_or(|x| (0.01..=10.).contains(&x))
                        && angle.is_none_or(|x| (0.1..=90.).contains(&x))
                        && scale.is_none_or(|x| (0.001..=5.).contains(&x)),
                    "Invalid snapping increments"
                );
                let prefs = &mut state.ui.preferences;
                prefs.snap = enabled;
                if let Some(x) = grid {
                    prefs.grid = x;
                }
                if let Some(x) = angle {
                    prefs.angle_step = x;
                }
                if let Some(x) = scale {
                    prefs.scale_step = x;
                }
            }
            Request::EditAnimation {
                id,
                time,
                in_scene,
                element,
            } if editor => {
                let e = entity(id)?;
                ensure!(
                    !e.components.folder && time.is_none_or(|t| (0.0..=86400.).contains(&t)),
                    "Invalid animation target or time"
                );
                if let Some(key) = element {
                    let canvas = e.components.canvas.as_ref().context("Expected canvas")?;
                    state.ui.studio.animate(id, canvas, &key, time)?;
                } else {
                    state.ui.studio = Default::default();
                    state.ui.select(Some(id));
                    state.ui.assets.terrain_open = false;
                    state.ui.assets.material_open = false;
                    state.ui.assets.lighting_open = false;
                    state.ui.timeline = Default::default();
                    state.ui.timeline.open = true;
                    state.ui.timeline.in_scene = in_scene;
                    if let Some(t) = time {
                        state.ui.timeline.seek(t);
                    }
                }
            }
            Request::SaveAnimation { name, clip } if editor => {
                clip.validate_any()?;
                commands.push(UiCommand::SaveAnimation(name, clip));
            }
            Request::LoadAnimation { name } => return Ok(json!(state.manager.animation(&name)?)),
            Request::CloseEditor if editor => {
                state.ui.timeline = Default::default();
                state.ui.studio = Default::default();
                state.ui.assets.terrain_open = false;
                state.ui.assets.material_open = false;
            }
            Request::PressButton { id, key } if !editor => {
                ensure!(entity(id)?.components.canvas.is_some(), "Expected canvas");
                commands.push(UiCommand::Click(id, key));
            }
            Request::Undo if editor => commands.push(UiCommand::Undo),
            Request::Redo if editor => commands.push(UiCommand::Redo),
            Request::TerrainNoise {
                id,
                noise,
                strength,
            } if editor => {
                ensure!((0.0..=2048.).contains(&strength), "Invalid noise strength");
                let mut e = entity(id)?.clone();
                e.components
                    .terrain
                    .as_mut()
                    .context("Expected terrain")?
                    .generate(noise, strength);
                validate(&e)?;
                commands.push(UiCommand::UpdateEntity(e));
            }
            Request::Context { name, settings } if editor => {
                state.ui.preferences.choose(&name, settings)?
            }
            Request::Autosave if editor => {
                crate::project::autosave(&state.ui.scene, state.entities, state.ui.assets.lighting)?
            }
            Request::RecoverScene { name } if editor => {
                commands.push(UiCommand::Scene(crate::project::Operation::Recover(name)))
            }
            Request::Inspect => {
                return Ok(
                    json!({"playing":!editor,"context":state.ui.preferences.current(),"scene":state.ui.scene,"status":state.status,"local":state.ui.local,"runtime_images":state.manager.graphs,"entities":state.entities,"assets":state.catalog,"scripts":state.scripts,
                "selection":state.frame.selection,"animation_panel":state.ui.timeline.open,"animation_time":state.ui.timeline.time,"scene_panel":state.ui.assets.lighting_open,"material_panel":state.ui.assets.material_open,"editor_eye":state.ui.camera().position,"lighting":state.ui.assets.lighting,"selected":state.frame.selected_entity_id,
                "viewport":[state.frame.viewport_rect.width(),state.frame.viewport_rect.height()],
                "console":state.debug.console_lines.iter().map(|l|&l.message).collect::<Vec<_>>()}),
                );
            }
            Request::ImportRig { name } if editor => {
                ensure!(state.catalog.meshes.contains(&name), "Unknown mesh");
                commands.push(UiCommand::ImportRig(name));
            }
            Request::SavePrefab { id, path } if editor => {
                entity(id)?;
                commands.push(UiCommand::SavePrefab(id, path));
            }
            Request::Instantiate { path } if editor => {
                commands.push(UiCommand::Instantiate(path));
            }
            Request::Add {
                name,
                mesh,
                camera,
                transform,
                appearance,
                scripts,
                components,
            } if editor => {
                ensure!(
                    camera.is_none() || mesh.is_none(),
                    "camera cannot also be a mesh"
                );
                let id = state
                    .entities
                    .iter()
                    .map(|e| e.id)
                    .max()
                    .map_or(0, |i| i + 1);
                let key = mesh.map(mesh_key).transpose()?;
                let mut e = ui::new_entity(id, &name, key.as_deref(), camera.is_some());
                e.components = components.unwrap_or_default();
                e.transform = transform.unwrap_or_default();
                e.appearance = appearance.unwrap_or_default();
                e.camera = camera.unwrap_or_default();
                e.scripts = scripts_for(scripts.unwrap_or_default())?;
                validate(&e)?;
                commands.push(UiCommand::AddEntity(e));
                return Ok(json!({"id":id}));
            }
            Request::Edit {
                id,
                name,
                mesh,
                enabled,
                camera,
                transform,
                appearance,
                scripts,
                components,
            } if editor => {
                let mut e = entity(id)?.clone();
                if let Some(c) = components {
                    e.components = c;
                }
                if let Some(n) = name {
                    e.name = n;
                }
                if let Some(key) = mesh {
                    ensure!(!e.is_camera, "camera cannot also be a mesh");
                    let key = mesh_key(key)?;
                    e.mesh_primitive = (!key.starts_with("asset:")).then(|| key.clone());
                    e.components.embedded_obj = None;
                    e.components.operands.clear();
                    e.mesh_kind = Some(key);
                }
                if let Some(v) = enabled {
                    e.enabled = v;
                }
                if let Some(v) = transform {
                    e.transform = v;
                }
                if let Some(v) = appearance {
                    e.appearance = v;
                }
                if let Some(v) = camera {
                    ensure!(e.is_camera, "expected camera");
                    e.camera = v;
                }
                if let Some(v) = scripts {
                    e.scripts = scripts_for(v)?;
                }
                validate(&e)?;
                commands.push(UiCommand::UpdateEntity(e));
            }
            Request::PlayInput { code, down } if !editor => {
                ensure!(
                    code.starts_with("Key.") || code.starts_with("Mouse."),
                    "Use a key or mouse button code"
                );
                state
                    .inputs
                    .push(json!({"kind":if down{"Down"}else{"Up"},"code":code}));
            }
            Request::Key {
                key,
                ctrl,
                shift,
                alt,
            } => state.ui.key_stroke(
                egui::Key::from_name(&key).context("Unknown editor key")?,
                ctrl,
                shift,
                alt,
            ),
            Request::Pointer {
                x,
                y,
                pressed,
                ctrl,
                shift,
                alt,
            } => {
                let (w, h) = state.window.size();
                ensure!(
                    (0.0..w as f32).contains(&x) && (0.0..h as f32).contains(&y),
                    "point outside window"
                );
                state.ui.pointer_modifiers(ctrl, shift, alt);
                state.ui.pointer(egui::pos2(x, y), pressed);
                if pressed == Some(false) {
                    state.ui.pointer_modifiers(false, false, false);
                }
            }
            Request::Click { x, y, secondary } => {
                let (w, h) = state.window.size();
                ensure!(
                    (0.0..w as f32).contains(&x) && (0.0..h as f32).contains(&y),
                    "point outside window"
                );
                state.ui.click(egui::pos2(x, y), secondary);
            }
            Request::Pick { x, y } if editor => {
                ensure!(
                    (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y),
                    "expected normalized viewport coordinates"
                );
                let rect = state.frame.viewport_rect;
                let point = rect.min + rect.size() * egui::vec2(x, y);
                let id = ui::pick_scene_entity(
                    point,
                    rect,
                    state.entities,
                    state.ui.camera(),
                    state.mesh_library,
                );
                state.ui.select(id);
                return Ok(json!({"id":id}));
            }
            Request::Gizmo { mode, local } if editor => {
                state.ui.set_gizmo(mode);
                if let Some(v) = local {
                    state.ui.local = v;
                }
            }
            Request::Property {
                id,
                script,
                name,
                value,
            } => {
                let mut e = entity(id)?.clone();
                let prop = e
                    .scripts
                    .iter_mut()
                    .find(|s| s.name == script)
                    .context("script is not attached")?
                    .properties
                    .iter_mut()
                    .find(|p| p.name == name)
                    .context("unknown property")?;
                let valid = match prop.property_type.as_str() {
                    "number" => value.is_number(),
                    "string" | "asset" => value.is_string(),
                    "enum" => prop.options["choices"]
                        .as_array()
                        .is_some_and(|c| c.contains(&value)),
                    "Color" => value
                        .as_array()
                        .is_some_and(|v| v.len() == 4 && v.iter().all(Value::is_number)),
                    "array" => value.as_array().is_some_and(|v| {
                        v.iter()
                            .all(|i| i.is_boolean() || i.is_number() || i.is_string())
                    }),
                    "entity" => {
                        value.is_null()
                            || value
                                .as_u64()
                                .is_some_and(|id| state.entities.iter().any(|e| e.id as u64 == id))
                    }
                    "boolean" => value.is_boolean(),
                    "Vector3" => value
                        .as_array()
                        .is_some_and(|v| v.len() == 3 && v.iter().all(Value::is_number)),
                    _ => false,
                };
                ensure!(valid, "expected {}", prop.property_type);
                prop.value = value;
                commands.push(UiCommand::UpdateEntity(e));
            }
            Request::Select { id } if editor => {
                if let Some(id) = id {
                    entity(id)?;
                }
                state.ui.select(id);
            }
            Request::Delete { id } if editor => {
                entity(id)?;
                commands.push(UiCommand::DeleteEntity(id));
            }
            Request::Play if editor => commands.push(UiCommand::StartPlay),
            Request::Stop if !editor => commands.push(UiCommand::StopPlay),
            Request::Console { source } if !editor => {
                commands.push(UiCommand::ExecuteConsole(source))
            }
            Request::Lighting { settings } => state.ui.assets.lighting = settings,
            Request::Resize { width, height } => {
                ensure!(
                    (720..=7680).contains(&width) && (480..=4320).contains(&height),
                    "invalid window size"
                );
                state.window.set_size(width, height)?;
            }
            Request::Measure { frames } => {
                ensure!(
                    (1..=100000).contains(&frames),
                    "expected 1 to 100000 frames"
                );
                self.remaining = frames;
                self.samples.clear();
            }
            Request::Capture { name, editor } => {
                ensure!(
                    !name.is_empty()
                        && name.len() < 100
                        && name
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')),
                    "expected simple capture name"
                );
                self.capture = Some((name.clone(), editor));
                return Ok(json!(format!("target/captures/{name}.png")));
            }
            Request::Quit => self.quit = true,
            _ => bail!("command unavailable in current mode"),
        }
        Ok(Value::Null)
    }

    pub fn failed(&mut self, reason: &str) {
        if self.reply.is_some() {
            self.reply = Some(json!({"ok":false,"error":reason}));
        }
    }
    pub fn finish(&mut self, stats: ProfilerSnapshot, presented: bool) {
        if !presented && (self.remaining > 0 || self.capture.is_some()) {
            self.remaining = 0;
            self.reply = Some(json!({"ok":false,"error":"frame was not presented"}));
        }
        self.capture = None;
        if self.remaining > 0 {
            self.samples.push(stats);
            self.remaining -= 1;
            if self.remaining > 0 {
                return;
            }
            let n = self.samples.len();
            self.samples
                .sort_by(|a, b| a.frame_ms.total_cmp(&b.frame_ms));
            let avg = |f: fn(&ProfilerSnapshot) -> f64| {
                self.samples.iter().map(f).sum::<f64>() / n as f64
            };
            let ms = avg(|s| s.frame_ms);
            self.reply = Some(
                json!({"ok":true,"result":{"frames":n,"fps":1000./ms,"mean_ms":ms,
                "p99_ms":self.samples[(n-1)*99/100].frame_ms,"worst_ms":self.samples[n-1].frame_ms,"over_budget":self.samples.iter().filter(|s|s.frame_ms>1000./60.).count(),"p95_ms":self.samples[(n-1)*95/100].frame_ms,"script_ms":avg(|s|s.script_update_ms),
                "ui_ms":avg(|s|s.ui_ms),"materials_ms":avg(|s|s.material_ms),"render_ms":avg(|s|s.render_ms),"peak_materials_ms":self.samples.iter().map(|s|s.material_ms).fold(0.,f64::max),"peak_script_ms":self.samples.iter().map(|s|s.script_update_ms).fold(0.,f64::max),"snapshot_ms":avg(|s|s.scene_snapshot_ms),"meshes":stats.renderable_entities,"mesh_draws":stats.mesh_draws,"particle_slots":stats.particle_slots}}),
            );
        }
        if let Some(value) = self.reply.take() {
            println!("{value}");
        }
    }
}
