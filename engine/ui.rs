mod editing;
mod theme;
use crate::icons::{self, BLUE, GOLD, Icon, RED, TEAL, TEXT, VIOLET};
use crate::{
    geometry::MeshData,
    material::{Catalog, Material},
    renderer::{EngineCamera, EngineTransform},
    script::{
        ConsoleEntry, ConsoleSeverity, RuntimeDebugState, SceneEntity, SceneProperty, SceneScript,
    },
    ui_assets::{AssetDrop, AssetEditor, Kind},
};
use anyhow::Result;
use egui::{
    Color32, Context as EguiContext, Event as EguiEvent, Frame, Id, Key, Modifiers,
    MouseWheelSource, MouseWheelUnit, Order, Pos2, RawInput, Rect, TouchPhase, Vec2,
};
use sdl3::{
    event::{Event, WindowEvent},
    keyboard::{Keycode, Mod},
    mouse::{MouseButton, MouseWheelDirection},
};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EngineMode {
    Editor,
    Playing,
}

pub enum UiCommand {
    ImportRig(String),
    OpenRig,
    SelectTerrain(u32),
    DeleteAsset(String),
    RefreshShaders,
    StaticSky(bool),
    ExportBoolean(u32),
    Boolean(crate::csg::Operation, Vec<u32>),
    Scene(crate::project::Operation),
    SavePrefab(u32, String),
    Instantiate(String),
    SaveAnimation(String, crate::motion::Clip),
    SaveGraph(String, crate::node_image::Graph, bool),
    Click(u32, String),
    Widget(u32, String, serde_json::Value),
    Insert(Vec<SceneEntity>),
    ReplaceScene(Vec<SceneEntity>),
    TransformSelection(u32, Vec<SceneEntity>),
    Status(String),
    SaveMaterial(String, Material, bool),
    StartPlay,
    StopPlay,
    AddEntity(SceneEntity),
    CreateAssetFolder(String),
    RemoveEmptyFolder(String),
    PickImportAsset(String),
    DeleteEntity(u32),
    UpdateEntity(SceneEntity),
    SetViewportDebug {
        show_wireframe: bool,
        show_normals: bool,
        show_colliders: bool,
    },
    ExecuteConsole(String),
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum DebugPanel {
    Profiler,
    Viewport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum DockSlot {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DockPanel {
    Explorer,
    Inspector,
    Console,
    Assets,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct DockLayout {
    explorer: DockSlot,
    inspector: DockSlot,
    console: DockSlot,
    assets: DockSlot,
    left_width: f32,
    right_width: f32,
    top_height: f32,
    bottom_height: f32,
    #[serde(skip)]
    dragging: Option<DockPanel>,
}

impl Default for DockLayout {
    fn default() -> Self {
        Self {
            explorer: DockSlot::Left,
            inspector: DockSlot::Right,
            console: DockSlot::Bottom,
            assets: DockSlot::Bottom,
            left_width: 250.0,
            right_width: 270.0,
            top_height: 150.0,
            bottom_height: 210.0,
            dragging: None,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewportDebugSettings {
    pub show_wireframe: bool,
    pub show_normals: bool,
    pub show_colliders: bool,
    pub hide_bones: bool,
    pub scene_bones: bool,
    pub hide_curves: bool,
    pub hide_lights: bool,
    pub hide_cameras: bool,
}

#[derive(Clone, Copy, Default)]
pub struct ProfilerSnapshot {
    pub frame_ms: f64,
    pub ui_ms: f64,
    pub material_ms: f64,
    pub render_ms: f64,
    pub entities: usize,
    pub script_update_ms: f64,
    pub scene_snapshot_ms: f64,
    pub renderable_entities: usize,
    pub mesh_draws: usize,
    pub particle_slots: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GizmoMode {
    Move,
    Rotate,
    Scale,
}

pub struct UiFrame {
    pub paint_jobs: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
    pub viewport_rect: Rect,
    pub viewport_debug: ViewportDebugSettings,
    pub selected_entity_id: Option<u32>,
    pub selection: HashSet<u32>,
    pub stage: bool,
    pub clipboard_text: Option<String>,
    pub open_url: Option<String>,
    pub commands: Vec<UiCommand>,
}

pub struct UiRunInput<'a> {
    pub manager: Option<&'a crate::assets::AssetManager>,
    pub entities: &'a [SceneEntity],
    pub mode: EngineMode,
    pub script_catalog: &'a [SceneScript],
    pub asset_catalog: &'a Catalog,
    pub mesh_library: &'a HashMap<String, MeshData>,
    pub asset_status: &'a str,
    pub runtime_debug: &'a RuntimeDebugState,
    pub profiler: ProfilerSnapshot,
    pub logical_size: [u32; 2],
    pub pixels_per_point: f32,
}

impl Drop for UiFrame {
    fn drop(&mut self) {
        self.textures_delta.clear();
    }
}

pub struct EngineUi {
    pub preferences: crate::preferences::Preferences,
    base_style: egui::Style,
    loaded_fonts: (String, Vec<String>),
    started: std::time::Instant,
    pub scene: String,
    pub scene_input: String,
    pending_scene: Option<crate::project::Operation>,
    pub local: bool,
    pub timeline: crate::motion::Timeline,
    rig: crate::rig::Sheet,
    shaders: crate::shader_editor::Editor,
    pub studio: crate::studio::Studio,
    context: EguiContext,
    pending_events: Vec<EguiEvent>,
    modifiers: Modifiers,
    focused: bool,
    selected_entity_id: Option<u32>,
    multiple: HashSet<u32>,
    command_query: String,
    gizmo_mode: GizmoMode,
    active_gizmo_axis: Option<usize>,
    camera: EngineCamera,
    camera_yaw_goal: f32,
    camera_pitch_goal: f32,
    camera_target: [f32; 3],
    camera_target_goal: [f32; 3],
    camera_distance_goal: f32,
    menu_anchor: Pos2,
    rename: bool,
    copied: Option<SceneEntity>,
    transform_clipboard: Option<(EngineTransform, usize)>,
    pan_down: bool,
    drag_origin: Option<Pos2>,
    editor_active: bool,
    pressed_keys: HashSet<Keycode>,
    right_mouse_down: bool,
    viewport_rect: Option<Rect>,
    active_debug_panel: Option<DebugPanel>,
    viewport_debug: ViewportDebugSettings,
    console_input: String,
    explorer_filter: String,
    dock_layout: DockLayout,
    pending_tab: Option<EditorTab>,
    pub assets: AssetEditor,
    pub asset_folder: String,
    profiler_history: VecDeque<f64>,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Workspace {
    library: crate::palette::Library,
    preferences: crate::preferences::Preferences,
    tab: Option<EditorTab>,
    dock: DockLayout,
    lighting: bool,
    debug: Option<DebugPanel>,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct EditorTab {
    scene: String,
    canvas: Option<u32>,
    graph: Option<String>,
}
pub fn workspace_path() -> std::path::PathBuf {
    if std::env::args().any(|a| a == "--agent") || cfg!(test) {
        return std::path::PathBuf::from("target/agent-layout.json");
    }
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        })
        .join("Aghari/layout.json")
}
impl EngineUi {
    pub fn interacting(&self) -> bool {
        self.timeline.playing
            || self.studio.animating()
            || !self.pressed_keys.is_empty()
            || self.context.input(|i| i.pointer.any_down())
    }
    pub fn profiling(&self) -> bool {
        self.active_debug_panel == Some(DebugPanel::Profiler)
    }
    pub fn particle_time(&self, id: u32, time: f32) {
        self.context
            .data_mut(|d| d.insert_temp(egui::Id::unique(("particle_time", id)), time));
    }
    pub fn save_layout(&self) -> Result<()> {
        let path = workspace_path();
        std::fs::create_dir_all(path.parent().unwrap())?;
        let layout = Workspace {
            library: crate::palette::Library::current(&self.context),
            preferences: self.preferences.clone(),
            tab: self.studio.active().then(|| EditorTab {
                scene: self.scene.clone(),
                canvas: self.studio.canvas,
                graph: self.studio.saved_image().map(str::to_owned),
            }),
            dock: self.dock_layout,
            lighting: self.assets.lighting_open,
            debug: self.active_debug_panel,
        };
        crate::project::atomic_write(&path, &serde_json::to_vec_pretty(&layout)?)
    }
    pub fn reset_scene(&mut self, name: String, lighting: crate::material::Lighting) {
        self.timeline = Default::default();
        self.rig = Default::default();
        self.multiple.clear();
        self.scene_input = name.clone();
        self.scene = name;
        let lighting_open = self.assets.lighting_open;
        self.assets = Default::default();
        self.assets.lighting_open = lighting_open;
        self.assets.lighting = lighting;
        self.studio = Default::default();
        self.copied = None;
        self.selected_entity_id = None;
        self.asset_folder.clear();
    }
    pub fn new() -> Self {
        let path = workspace_path();
        let mut layout: Workspace = if path.exists() && !cfg!(test) {
            std::fs::read(path)
                .map_err(anyhow::Error::from)
                .and_then(|b| Ok(serde_json::from_slice(&b)?))
                .unwrap_or_else(|e| {
                    eprintln!("Cannot restore editor layout: {e}");
                    Workspace::default()
                })
        } else {
            Workspace::default()
        };
        layout.preferences.migrate_keys();
        layout.preferences.dirty_style = true;
        let mut assets = AssetEditor::default();
        assets.lighting_open = layout.lighting;
        let context = EguiContext::default();
        layout.library.load(&context);
        context.set_visuals(egui::Visuals::dark());
        crate::canvas::fonts(&context, vec![]);
        let mut style = (*context.style_of(egui::Theme::Dark)).clone();
        for font in style.text_styles.values_mut() {
            font.size *= 1.07;
        }
        theme::apply(&mut style);
        Self {
            preferences: layout.preferences,
            base_style: style,
            loaded_fonts: Default::default(),
            context,
            started: std::time::Instant::now(),
            scene: String::new(),
            scene_input: "Main".into(),
            pending_scene: None,
            local: false,
            timeline: Default::default(),
            rig: Default::default(),
            shaders: Default::default(),
            studio: Default::default(),
            pending_events: Vec::new(),
            modifiers: Modifiers::default(),
            focused: true,
            selected_entity_id: None,
            multiple: HashSet::new(),
            command_query: String::new(),
            gizmo_mode: GizmoMode::Move,
            active_gizmo_axis: None,
            camera: EngineCamera::default(),
            camera_yaw_goal: 0.0,
            camera_pitch_goal: 0.0,
            camera_target: [0.0; 3],
            camera_target_goal: [0.0; 3],
            camera_distance_goal: 8.0,
            menu_anchor: Pos2::ZERO,
            rename: false,
            copied: None,
            transform_clipboard: None,
            pan_down: false,
            drag_origin: None,
            editor_active: true,
            pressed_keys: HashSet::new(),
            right_mouse_down: false,
            viewport_rect: None,
            active_debug_panel: layout.debug,
            viewport_debug: ViewportDebugSettings::default(),
            console_input: String::new(),
            explorer_filter: String::new(),
            pending_tab: layout.tab,
            dock_layout: layout.dock,
            assets,
            asset_folder: String::new(),
            profiler_history: VecDeque::with_capacity(120),
        }
    }

    pub fn handle_event(
        &mut self,
        event: &Event,
        clipboard: &sdl3::clipboard::ClipboardUtil,
    ) -> Result<()> {
        match event {
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => {
                self.focused = false;
                self.pending_events.push(EguiEvent::PointerGone);
                self.pressed_keys.clear();
                self.modifiers = Modifiers::default();
                self.pending_events
                    .push(EguiEvent::ModifiersChanged(self.modifiers));
                self.right_mouse_down = false;
                self.pan_down = false;
                self.drag_origin = None;
                self.active_gizmo_axis = None;
                self.dock_layout.dragging = None;
            }
            Event::Window {
                win_event: WindowEvent::FocusGained,
                ..
            } => self.focused = true,
            Event::GamepadButtonDown { button, .. } | Event::GamepadButtonUp { button, .. }
                if !self.editor_active =>
            {
                use sdl3::gamepad::Button::*;
                let (key, reverse) = match button {
                    DPadUp | DPadLeft => (Key::Tab, true),
                    DPadDown | DPadRight => (Key::Tab, false),
                    South => (Key::Enter, false),
                    _ => return Ok(()),
                };
                self.pending_events.push(EguiEvent::Key {
                    key,
                    physical_key: None,
                    pressed: matches!(event, Event::GamepadButtonDown { .. }),
                    repeat: false,
                    modifiers: Modifiers {
                        shift: reverse,
                        ..Default::default()
                    },
                });
            }
            Event::KeyDown {
                keycode,
                keymod,
                repeat,
                ..
            } => {
                if *repeat && !self.context.egui_wants_keyboard_input() {
                    return Ok(());
                }
                self.modifiers = modifiers_from_sdl(*keymod);
                self.pending_events
                    .push(EguiEvent::ModifiersChanged(self.modifiers));
                if let Some(keycode) = keycode {
                    self.pressed_keys.insert(*keycode);
                }
                if self.modifiers.command && self.context.egui_wants_keyboard_input() {
                    match keycode {
                        Some(Keycode::C) => self.pending_events.push(EguiEvent::Copy),
                        Some(Keycode::X) => self.pending_events.push(EguiEvent::Cut),
                        Some(Keycode::V) => self
                            .pending_events
                            .push(EguiEvent::Paste(clipboard.clipboard_text()?)),
                        _ => {}
                    }
                }
                if let Some(key) = keycode.and_then(egui_key) {
                    self.pending_events.push(EguiEvent::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: self.modifiers,
                    });
                }
            }
            Event::KeyUp {
                keycode, keymod, ..
            } => {
                self.modifiers = modifiers_from_sdl(*keymod);
                self.pending_events
                    .push(EguiEvent::ModifiersChanged(self.modifiers));
                if let Some(keycode) = keycode {
                    self.pressed_keys.remove(keycode);
                }
                if let Some(key) = keycode.and_then(egui_key) {
                    self.pending_events.push(EguiEvent::Key {
                        key,
                        physical_key: None,
                        pressed: false,
                        repeat: false,
                        modifiers: self.modifiers,
                    });
                }
            }
            Event::TextInput { text, .. } => {
                self.pending_events.push(EguiEvent::Text(text.clone()))
            }
            Event::MouseMotion {
                x, y, xrel, yrel, ..
            } => {
                let position = Pos2::new(*x, *y);
                self.pending_events.push(EguiEvent::PointerMoved(position));
                if self.right_mouse_down
                    && self.focused
                    && self.drag_origin.is_none_or(|p| p.distance(position) > 5.)
                {
                    self.drag_origin = None;
                    self.camera_yaw_goal += *xrel * 0.004 * self.preferences.sensitivity;
                    self.camera_pitch_goal = (self.camera_pitch_goal
                        - *yrel * 0.004 * self.preferences.sensitivity)
                        .clamp(-1.555, 1.555);
                    if !self.modifiers.alt {
                        self.look_from_eye();
                    }
                }
                if self.pan_down
                    && let Some(viewport) = self.viewport_rect
                {
                    let unit = 2.
                        * (self.camera.vertical_fov_radians * 0.5).tan()
                        * self.camera_distance_goal
                        / viewport.height().max(1.);
                    let (sy, cy) = self.camera.yaw.sin_cos();
                    let (sp, cp) = self.camera.pitch.sin_cos();
                    let right = [cy, 0., -sy];
                    let up = [-sp * sy, cp, -sp * cy];
                    for i in 0..3 {
                        self.camera_target_goal[i] += unit * (up[i] * *yrel - right[i] * *xrel);
                    }
                }
            }
            Event::MouseButtonDown {
                mouse_btn, x, y, ..
            } => {
                let pos = Pos2::new(*x, *y);
                let viewport = self.editor_active
                    && self.viewport_rect.is_some_and(|rect| rect.contains(pos))
                    && viewport_input(&self.context, pos);
                if *mouse_btn == MouseButton::Right {
                    self.right_mouse_down = viewport;
                    self.drag_origin = Some(pos);
                }
                if *mouse_btn == MouseButton::Middle {
                    self.pan_down = viewport;
                }
                self.push_pointer_button(*mouse_btn, *x, *y, true)
            }
            Event::MouseButtonUp {
                mouse_btn, x, y, ..
            } => {
                if *mouse_btn == MouseButton::Right {
                    self.right_mouse_down = false;
                }
                if *mouse_btn == MouseButton::Middle {
                    self.pan_down = false;
                }
                self.push_pointer_button(*mouse_btn, *x, *y, false)
            }
            Event::MouseWheel {
                x,
                y,
                direction,
                mouse_x,
                mouse_y,
                ..
            } => {
                let position = Pos2::new(*mouse_x, *mouse_y);
                let sign = if *direction == MouseWheelDirection::Flipped {
                    -1.0
                } else {
                    1.0
                };
                self.pending_events.push(EguiEvent::PointerMoved(position));
                self.pending_events.push(EguiEvent::MouseWheel {
                    unit: MouseWheelUnit::Line,
                    delta: Vec2::new(*x, *y) * sign,
                    phase: TouchPhase::Move,
                    source: MouseWheelSource::Wheel,
                    modifiers: self.modifiers,
                });
                if self.editor_active
                    && viewport_input(&self.context, position)
                    && self
                        .viewport_rect
                        .is_some_and(|viewport| viewport.contains(position))
                {
                    self.camera_distance_goal =
                        dolly_distance(self.camera_distance_goal, *y * sign, MIN_CAMERA_DISTANCE);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn look_from_eye(&mut self) {
        let distance = camera_distance(self.camera, self.camera_target);
        self.camera.yaw = self.camera_yaw_goal;
        self.camera.pitch = self.camera_pitch_goal;
        let dir = camera_forward(self.camera);
        let pivot = std::array::from_fn(|i| self.camera.position[i] + dir[i] * distance);
        // Keep pending keyboard travel even when mouse motion arrives every frame.
        for (i, goal) in self.camera_target_goal.iter_mut().enumerate() {
            *goal += pivot[i] - self.camera_target[i];
        }
        self.camera_target = pivot;
    }

    fn home(&mut self) {
        self.camera_yaw_goal = 0.;
        self.camera_pitch_goal = 0.;
        self.camera_target_goal = [0.; 3];
        self.camera_distance_goal = 8.;
    }

    pub fn update_camera(&mut self, delta_seconds: f32, mode: EngineMode) {
        if mode != EngineMode::Editor {
            return;
        }
        let distance = camera_distance(self.camera, self.camera_target);
        let smoothing = 1.0 - (-CAMERA_SMOOTHING * delta_seconds.max(0.0)).exp();
        self.camera.yaw += angle_delta(self.camera.yaw, self.camera_yaw_goal) * smoothing;
        self.camera.pitch += (self.camera_pitch_goal - self.camera.pitch) * smoothing;
        for axis in 0..3 {
            self.camera_target[axis] +=
                (self.camera_target_goal[axis] - self.camera_target[axis]) * smoothing;
        }
        let distance = distance + (self.camera_distance_goal - distance) * smoothing;
        set_camera_orbit(&mut self.camera, self.camera_target, distance);
        if !self.focused
            || self.modifiers.ctrl
            || self.modifiers.alt
            || self.preferences.capturing()
            || self.context.egui_wants_keyboard_input()
        {
            return;
        }
        let speed = self.preferences.speed * if self.modifiers.shift { 16.0 } else { 5.0 };
        let mut travel = [0.; 3];
        let mut goal_camera = self.camera;
        goal_camera.yaw = self.camera_yaw_goal;
        goal_camera.pitch = self.camera_pitch_goal;
        let forward = camera_forward(goal_camera);
        let right = [goal_camera.yaw.cos(), 0.0, -goal_camera.yaw.sin()];
        for (key, direction) in [
            (Keycode::W, forward),
            (Keycode::S, forward.map(|value| -value)),
            (Keycode::D, right),
            (Keycode::A, right.map(|value| -value)),
            (Keycode::E, [0.0, 1.0, 0.0]),
            (Keycode::Q, [0.0, -1.0, 0.0]),
        ] {
            if self
                .pressed_keys
                .iter()
                .filter_map(|&k| egui_key(k))
                .any(|k| k.name() == self.preferences.binding(egui_key(key).unwrap().name()))
            {
                for (target, component) in travel.iter_mut().zip(direction) {
                    *target += component;
                }
            }
        }
        let step = speed * delta_seconds.min(0.08) / dot(travel, travel).sqrt().max(1.);
        for (target, component) in self.camera_target_goal.iter_mut().zip(travel) {
            *target += component * step;
        }
    }

    pub fn set_gizmo(&mut self, mode: GizmoMode) {
        self.gizmo_mode = mode;
        self.active_gizmo_axis = None;
    }
    pub fn select_many(&mut self, ids: Vec<u32>) {
        self.selected_entity_id = ids.last().copied();
        self.multiple = ids.into_iter().collect();
    }
    pub fn animation_scene(
        &self,
        all: &[SceneEntity],
        mode: EngineMode,
    ) -> Option<Vec<SceneEntity>> {
        if mode != EngineMode::Editor || !self.timeline.open || self.studio.active() {
            return None;
        }
        let id = self.selected_entity_id?;
        let mut scene = all.to_vec();
        if self.timeline.preview {
            for (source, _) in hierarchy(all) {
                if source.components.animation.is_none() {
                    continue;
                }
                let mut entity = scene.iter().find(|e| e.id == source.id)?.clone();
                let clip = source.components.animation.as_deref()?;
                let t = if !source.components.bone
                    && clip.looping
                    && self.timeline.time > clip.duration
                {
                    self.timeline.time % clip.duration
                } else {
                    self.timeline.time
                };
                crate::motion::pose(&mut entity, t);
                apply_update(&mut scene, entity);
            }
        }
        if !self.timeline.in_scene {
            // A bone or animator may have no drawable descendants of its own.
            // Keep the closest rig or mesh in view while editing one of its helpers.
            let mut root = all.iter().find(|e| e.id == id)?;
            if root.components.bone
                || root.components.skeleton
                || (root.components.group && root.components.animation.is_some())
            {
                while root.mesh_kind.is_none()
                    && let Some(parent) = root
                        .components
                        .parent
                        .and_then(|id| all.iter().find(|e| e.id == id))
                {
                    root = parent;
                }
            }
            let id = root.id;
            let ids = crate::project::descendants(all, id);
            scene.retain(|e| ids.contains(&e.id));
            if let Some(e) = scene.iter_mut().find(|e| e.id == id) {
                e.components.parent = None;
            }
        }
        Some(scene)
    }
    pub fn select(&mut self, id: Option<u32>) {
        self.multiple.clear();
        self.selected_entity_id = id;
    }
    pub fn camera(&self) -> EngineCamera {
        self.camera
    }

    pub fn run(&mut self, frame: UiRunInput<'_>) -> Result<UiFrame> {
        if std::mem::take(&mut self.preferences.dirty_style) {
            let mut style = self.base_style.clone();
            let scale = self.preferences.scale.clamp(0.8, 1.5);
            for font in style.text_styles.values_mut() {
                font.size *= scale;
                if font.family == egui::FontFamily::Proportional
                    && crate::canvas::FONTS.contains(&self.preferences.font.as_str())
                {
                    font.family = egui::FontFamily::Name(self.preferences.font.clone().into());
                }
            }
            style.spacing.item_spacing *= scale;
            style.spacing.button_padding *= scale;
            style.spacing.interact_size *= scale;
            if !self.preferences.animations {
                style.animation_time = 0.;
            }
            if self.preferences.contrast {
                style.visuals.override_text_color = Some(Color32::WHITE);
                style.visuals.window_fill = Color32::BLACK;
                style.visuals.panel_fill = Color32::BLACK;
                style.visuals.widgets.noninteractive.bg_stroke =
                    egui::Stroke::new(1., Color32::GRAY);
            }
            self.context.set_style_of(egui::Theme::Dark, style);
        }
        self.context.data_mut(|d| {
            d.insert_temp(egui::Id::unique("timestamps"), self.preferences.timestamps);
            d.insert_temp(
                egui::Id::unique("grid-step"),
                if self.preferences.snap {
                    [
                        self.preferences.grid.clamp(0.01, 10.),
                        self.preferences.angle_step.to_radians(),
                        self.preferences.scale_step,
                    ]
                } else {
                    [0.; 3]
                },
            );
        });
        let UiRunInput {
            manager,
            entities,
            mode,
            script_catalog,
            asset_catalog,
            mesh_library,
            asset_status,
            runtime_debug,
            profiler,
            logical_size,
            pixels_per_point,
        } = frame;
        if let Some(assets) = manager
            && (self.loaded_fonts.0 != self.scene || self.loaded_fonts.1 != asset_catalog.fonts)
        {
            let mut custom = Vec::new();
            for key in &asset_catalog.fonts {
                match assets
                    .resolve(key)
                    .and_then(|path| crate::assets::font_bytes(&path))
                {
                    Ok(bytes) => custom.push((key.clone(), bytes)),
                    Err(err) => eprintln!("Font {key}: {err:#}"),
                }
            }
            if !custom.is_empty() || !self.loaded_fonts.1.is_empty() {
                crate::canvas::fonts(&self.context, custom);
            }
            self.loaded_fonts = (self.scene.clone(), asset_catalog.fonts.clone());
        }
        if mode == EngineMode::Playing {
            self.viewport_debug = ViewportDebugSettings {
                show_wireframe: runtime_debug.show_wireframe,
                show_normals: runtime_debug.show_normals,
                show_colliders: runtime_debug.show_colliders,
                ..self.viewport_debug
            };
        }
        if !runtime_debug.enabled {
            self.active_debug_panel = None;
        }
        if self
            .selected_entity_id
            .is_some_and(|selected| !entities.iter().any(|entity| entity.id == selected))
        {
            self.selected_entity_id = None;
        }
        self.editor_active = mode == EngineMode::Editor && !self.studio.active();
        if !self.editor_active {
            self.right_mouse_down = false;
            self.pan_down = false;
        }
        let mut dock_layout = self.dock_layout;
        let animating = mode == EngineMode::Editor && self.timeline.open && !self.studio.active();
        let original_slots = (
            dock_layout.console,
            dock_layout.assets,
            dock_layout.bottom_height,
        );
        if animating {
            dock_layout.console = DockSlot::Bottom;
            dock_layout.assets = DockSlot::Bottom;
            dock_layout.bottom_height = if self.timeline.height > 0. {
                self.timeline.height
            } else {
                (logical_size[1] as f32 * 0.33).clamp(240., 430.)
            };
        }
        let panels = panel_layout(logical_size, dock_layout);
        let track_rect = panels.console.union(panels.assets);
        self.viewport_rect = Some(panels.viewport);
        if self.profiler_history.len() == 120 {
            self.profiler_history.pop_front();
        }
        self.profiler_history.push_back(profiler.frame_ms);
        let mut input = RawInput {
            time: Some(self.started.elapsed().as_secs_f64()),
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(logical_size[0] as f32, logical_size[1] as f32),
            )),
            events: std::mem::take(&mut self.pending_events),
            focused: self.focused,
            ..Default::default()
        };
        if input
            .events
            .iter()
            .any(|e| matches!(e,EguiEvent::ModifiersChanged(m) if *m!=self.modifiers))
        {
            self.pending_events
                .push(EguiEvent::ModifiersChanged(self.modifiers));
        }
        if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(pixels_per_point);
        }

        let mut commands = Vec::new();
        let next_entity_id = entities
            .iter()
            .map(|entity| entity.id)
            .max()
            .map_or(0, |id| id.saturating_add(1));
        let posed = self.animation_scene(entities, mode);
        let preview = posed.as_deref().unwrap_or(entities);
        let rig_root = self
            .selected_entity_id
            .filter(|_| animating)
            .and_then(|id| crate::rig::skeleton(entities, id));
        let selected_id = &mut self.selected_entity_id;
        if let Some(root) = rig_root {
            self.multiple.retain(|id| {
                *id == root
                    || entities.iter().any(|e| {
                        e.id == *id
                            && e.components.bone
                            && crate::rig::skeleton(entities, *id) == Some(root)
                    })
            });
        }
        self.multiple
            .retain(|id| entities.iter().any(|e| e.id == *id));
        if selected_id.is_none_or(|id| !self.multiple.contains(&id)) {
            self.multiple.clear();
            self.multiple.extend(*selected_id);
        }
        let mut gizmo_mode = self.gizmo_mode;
        let mut active_gizmo_axis = self.active_gizmo_axis;
        let mut active_debug_panel = self.active_debug_panel;
        let mut viewport_debug = self.viewport_debug;
        let viewport_debug_before = viewport_debug;
        let debug_enabled = runtime_debug.enabled;
        let console_input = &mut self.console_input;
        let explorer_filter = &mut self.explorer_filter;
        let camera = if mode == EngineMode::Playing {
            crate::scene_camera(entities).unwrap_or(self.camera)
        } else {
            self.camera
        };
        let mut focus_requested = false;
        let mut home = false;
        let mut action = None;
        let menu_id = Id::unique("editor menu");
        let mut menu_visible = false;
        if mode == EngineMode::Editor
            && let Some(manager) = manager
            && self
                .pending_tab
                .as_ref()
                .is_some_and(|tab| tab.scene == self.scene)
            && let Some(tab) = self.pending_tab.take()
        {
            if let Some(id) = tab.canvas.filter(|id| {
                entities
                    .iter()
                    .any(|e| e.id == *id && e.components.canvas.is_some())
            }) {
                self.studio.edit_canvas(id);
            } else if let Some(graph) = tab.graph
                && let Err(err) = self.studio.edit_image(&graph, manager, "")
            {
                eprintln!("Cannot restore graph tab: {err}");
            }
        }
        let editing = self.studio.active();
        let recording = self.preferences.capturing();
        let timeline_keys = (animating || self.studio.animating())
            && !self.context.egui_wants_keyboard_input()
            && !egui::Popup::is_any_open(&self.context)
            && !self.preferences.open;
        let output = self.context.run_pass(input, |context| {
            if timeline_keys {
                // Tab and the arrow keys belong to the dope sheet until a field takes focus.
                context.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            if let Some(manager) = manager
                && (mode == EngineMode::Playing || editing)
            {
                self.studio.run(
                    context,
                    &crate::studio::Frame {
                        camera,
                        mode,
                        prefs: &self.preferences,
                        scene_name: if self.scene.is_empty() {
                            &self.scene_input
                        } else {
                            &self.scene
                        },
                        viewport: panels.viewport,
                        entities,
                        assets: manager,
                        catalog: asset_catalog,
                        status: asset_status,
                    },
                    &mut commands,
                );
                if editing {
                    return;
                }
            }
            for entity in preview {
                if mode == EngineMode::Editor
                    && !self.assets.editing_material()
                    && crate::project::visible(entities, entity)
                    && ((!viewport_debug.hide_lights && entity.components.light.is_some())
                        || (!viewport_debug.hide_cameras && entity.is_camera))
                    && let Some((point, _)) =
                        project_to_viewport(entity.transform.position, camera, panels.viewport)
                {
                    let p = context
                        .layer_painter(egui::LayerId::background())
                        .with_clip_rect(panels.viewport);
                    if entity.components.light.is_some() {
                        p.circle_stroke(point, 5., (1.4, GOLD));
                        for i in 0..8 {
                            let d = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                            p.line_segment([point + d * 7., point + d * 10.], (1., GOLD));
                        }
                    } else {
                        p.rect_stroke(
                            Rect::from_center_size(point, egui::vec2(16., 11.)),
                            2.,
                            (1.5, BLUE),
                            egui::StrokeKind::Inside,
                        );
                        p.circle_stroke(point, 3., (1., BLUE));
                    }
                }
                if entity.components.bone
                    && if animating {
                        !viewport_debug.hide_bones
                    } else {
                        viewport_debug.scene_bones
                    }
                    && !self.assets.editing_material()
                    && mode == EngineMode::Editor
                    && crate::project::visible(entities, entity)
                    && let Some((p, _)) =
                        project_to_viewport(entity.transform.position, camera, panels.viewport)
                {
                    let draw = context
                        .layer_painter(egui::LayerId::background())
                        .with_clip_rect(panels.viewport);
                    let active = Some(entity.id) == *selected_id;
                    let tint = if active { GOLD } else { TEAL };
                    if let Some(parent) = preview
                        .iter()
                        .find(|e| Some(e.id) == entity.components.parent && e.components.bone)
                        && let Some((q, _)) =
                            project_to_viewport(parent.transform.position, camera, panels.viewport)
                    {
                        let d = p - q;
                        let w = egui::vec2(-d.y, d.x).normalized() * 6.;
                        draw.add(egui::Shape::convex_polygon(
                            vec![q, q + d * 0.25 + w, p, q + d * 0.25 - w],
                            tint.gamma_multiply(if active { 0.72 } else { 0.35 }),
                            (if active { 2. } else { 1. }, tint),
                        ));
                    }
                    draw.circle(p, if active { 5. } else { 3. }, tint, (1., theme::INK));
                }
                if let Some(curve) = &entity.components.curve
                    && !viewport_debug.hide_curves
                    && mode == EngineMode::Editor
                    && crate::project::visible(entities, entity)
                    && !self.assets.editing_material()
                {
                    show_curve(
                        context,
                        panels.viewport,
                        camera,
                        entity,
                        curve,
                        mode == EngineMode::Editor && *selected_id == Some(entity.id),
                        &mut commands,
                    );
                }
            }
            let mut reset_layout = false;
            show_toolbar(
                context,
                panels.toolbar,
                mode,
                ToolbarState {
                    animating,
                    boolean: (!animating).then_some(&mut action),
                    preferences: &mut self.preferences,
                    reset_layout: &mut reset_layout,
                    scene: &self.scene,
                    pending: &mut self.pending_scene,
                    input: &mut self.scene_input,
                    local: &mut self.local,
                    next_entity_id,
                    entities,
                    selected_id,
                    gizmo_mode: &mut gizmo_mode,
                    debug_enabled,
                    active_debug_panel: &mut active_debug_panel,
                },
                &mut commands,
            );
            self.preferences.window(context, &mut reset_layout);
            if let Some(manager) = manager
                && mode == EngineMode::Editor
                && self.preferences.shaders_open
            {
                self.shaders.show(
                    context,
                    manager,
                    &mut self.preferences.shaders_open,
                    &mut commands,
                );
            }
            if reset_layout {
                self.pending_tab = None;
                dock_layout = DockLayout::default();
                self.assets.lighting_open = false;
                self.assets.terrain_open = false;
                self.assets.material_open = false;
                active_debug_panel = None;
            }
            if self.pending_scene.is_some() {
                if entities.is_empty() {
                    commands.push(UiCommand::Scene(self.pending_scene.take().unwrap()));
                } else {
                    egui::Window::new("Replace the current scene?")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                        .show(context, |ui| {
                            ui.label("Unsaved changes will be lost.");
                            ui.horizontal(|ui| {
                                if ui.button("Cancel").clicked() {
                                    self.pending_scene = None;
                                } else if ui.button("Continue").clicked() {
                                    commands
                                        .push(UiCommand::Scene(self.pending_scene.take().unwrap()));
                                }
                            });
                        });
                }
            }
            show_explorer(
                context,
                panels.explorer,
                entities,
                ExplorerState {
                    rig_root,
                    multiple: &mut self.multiple,
                    assets: &mut self.assets,
                    catalog: asset_catalog,
                    selected_id,
                    focus_requested: &mut focus_requested,
                    filter: explorer_filter,
                },
                &mut dock_layout.dragging,
                &mut commands,
            );
            if animating {
                panel_area(context, "animation-track", track_rect, theme::PANEL, |ui| {
                    ui.horizontal(|ui| {
                        icons::mark(ui, Icon::Animation, TEAL);
                        ui.strong("Animation");
                        ui.separator();
                        for (m, name) in [
                            (GizmoMode::Move, "Move"),
                            (GizmoMode::Rotate, "Rotate"),
                            (GizmoMode::Scale, "Scale"),
                        ] {
                            ui.selectable_value(&mut gizmo_mode, m, name);
                        }

                        if asset_status.contains(".ahmotion") {
                            ui.small(asset_status);
                        }
                        ui.separator();
                        ui.selectable_value(&mut self.timeline.in_scene, false, "Studio");
                        ui.selectable_value(&mut self.timeline.in_scene, true, "In scene");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                self.timeline.open = false;
                                self.timeline.playing = false;
                            }
                        });
                    });
                    if let Some(mut entity) = entities
                        .iter()
                        .find(|e| Some(e.id) == *selected_id && !e.components.folder)
                        .cloned()
                    {
                        if crate::rig::skeleton(entities, entity.id).is_some() {
                            self.rig.draw(
                                ui,
                                entities,
                                selected_id,
                                &mut self.timeline,
                                &self.preferences,
                                &mut commands,
                            );
                            return;
                        }
                        if entity.components.animation.is_none()
                            || entity.components.bone
                            || entity.components.group
                        {
                            ui.weak("Select a skeleton with bones to animate.");
                            return;
                        }
                        let values = crate::motion::scene_values(&entity);
                        if self.timeline.draw(
                            ui,
                            format!("entity-{}", entity.id),
                            &mut entity.components.animation,
                            &crate::motion::SCENE,
                            values,
                            (manager, asset_catalog, &mut commands, &self.preferences),
                        ) {
                            commands.push(UiCommand::UpdateEntity(entity));
                        }
                    } else {
                        ui.label("Select a subject in Explorer to start a clip.");
                    }
                });
            } else {
                show_console(
                    context,
                    if mode == EngineMode::Playing && dock_layout.console == dock_layout.assets {
                        panels.console.union(panels.assets)
                    } else {
                        panels.console
                    },
                    mode,
                    &runtime_debug.console_lines,
                    console_input,
                    &mut dock_layout.dragging,
                    &mut commands,
                );
            }
            let side = panels.inspector;
            let pos = if side.left() > 50. {
                side.left_top() + Vec2::new(-48., 10.)
            } else {
                side.right_top() + Vec2::new(6., 10.)
            };
            egui::Area::new(Id::unique("Inspector tools"))
                .constrain(false)
                .default_size(Vec2::new(37., 96.))
                .fixed_pos(pos)
                .order(Order::Foreground)
                .movable(false)
                .show(context, |ui| {
                    Frame::new()
                        .fill(theme::PANEL)
                        .inner_margin(5.)
                        .stroke((1., theme::LINE))
                        .corner_radius(14.)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                for (icon, label, value, tint) in [
                                    (Icon::Inspector, "Inspector", 0, BLUE),
                                    (Icon::Terrain, "Terrain", 5, TEAL),
                                    (Icon::Sun, "Lighting", 1, GOLD),
                                    (Icon::Material, "Material Editor", 2, crate::icons::VIOLET),
                                    (Icon::Animation, "Animation", 3, TEAL),
                                    (Icon::Image, "Node Image", 4, RED),
                                ] {
                                    if value > 2 && mode != EngineMode::Editor {
                                        continue;
                                    }
                                    let active = if animating {
                                        3
                                    } else if self.assets.terrain_open {
                                        5
                                    } else if self.assets.material_open {
                                        2
                                    } else {
                                        u8::from(self.assets.lighting_open)
                                    };
                                    if icons::button(
                                        ui,
                                        icon,
                                        &format!(
                                            "{label}   {}",
                                            self.preferences.binding(
                                                [
                                                    "Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4",
                                                    "Ctrl+5", "Ctrl+6"
                                                ]
                                                    [value as usize]
                                            )
                                        ),
                                        active == value,
                                        tint,
                                    ) {
                                        self.timeline.open = value == 3;
                                        self.assets.terrain_open = value == 5;
                                        if value == 4 {
                                            self.assets.open_image = Some(String::new());
                                        }
                                        self.assets.lighting_open = value == 1;
                                        self.assets.material_open = value == 2;
                                    }
                                }
                            });
                        });
                });
            show_inspector(
                context,
                panels.inspector,
                InspectorState {
                    assets: &mut self.assets,
                    status: asset_status,
                    rename: &mut self.rename,
                    catalog: asset_catalog,
                    entities,
                    selected_id: *selected_id,
                    mode,
                    script_catalog,
                    dragging: &mut dock_layout.dragging,
                    commands: &mut commands,
                },
            );
            if !animating
                && (mode == EngineMode::Editor || dock_layout.console != dock_layout.assets)
            {
                if context.input(|i| i.pointer.secondary_clicked()) {
                    self.assets.image_menu = None;
                    self.assets.context_asset = None;
                    self.assets.folder_menu = None;
                }
                panel_area(
                    context,
                    "asset-manager",
                    panels.assets,
                    theme::PANEL,
                    |ui| {
                        ui.horizontal(|ui| {
                            show_dockable_title(
                                ui,
                                "Asset Manager",
                                DockPanel::Assets,
                                &mut dock_layout.dragging,
                            );
                        });
                        ui.separator();
                        ui.add_enabled_ui(mode == EngineMode::Editor, |ui| {
                            self.assets.panel(
                                ui,
                                &mut self.asset_folder,
                                asset_catalog,
                                (manager, mesh_library),
                                asset_status,
                                &mut commands,
                            )
                        });
                    },
                );
            }

            if mode == EngineMode::Editor
                && !animating
                && let Some(pointer) = context.input(|i| {
                    i.pointer
                        .any_released()
                        .then(|| i.pointer.interact_pos())
                        .flatten()
                })
                && panels.viewport.contains(pointer)
                && viewport_input(context, pointer)
                && let Some(payload) = egui::DragAndDrop::take_payload::<AssetDrop>(context)
            {
                let path = &payload.1;
                if payload.0 == Kind::Prefab {
                    commands.push(UiCommand::Instantiate(path.clone()));
                } else if payload.0 == Kind::Mesh {
                    let mut entity = new_entity(
                        next_entity_id,
                        path.rsplit('/').next().unwrap_or(path),
                        Some(&format!("asset:{path}")),
                        false,
                    );
                    let ray = viewport_ray(pointer, panels.viewport, camera);
                    let depth =
                        self.camera_distance_goal / dot(ray, camera_forward(camera)).max(0.01);
                    entity.transform.position =
                        std::array::from_fn(|i| camera.position[i] + depth * ray[i]);
                    commands.push(UiCommand::AddEntity(entity));
                    *selected_id = Some(next_entity_id);
                } else {
                    let hit =
                        pick_scene_entity(pointer, panels.viewport, entities, camera, mesh_library);
                    if payload.0 == Kind::Material
                        && let Some(mut e) = entities
                            .iter()
                            .find(|e| Some(e.id) == hit && e.components.terrain.is_some())
                            .cloned()
                    {
                        let t = e.components.terrain.as_mut().unwrap();
                        let ray = viewport_ray(pointer, panels.viewport, camera);
                        if let Some((_, pos)) = t.hit(camera.position, ray, e.transform) {
                            if t.drop_material(pos, path) {
                                *selected_id = hit;
                                commands.push(UiCommand::UpdateEntity(e));
                            } else {
                                commands.push(UiCommand::Status("Terrain has 32 layers".into()));
                            }
                        }
                    } else {
                        let mesh = entities
                            .iter()
                            .find(|e| Some(e.id) == hit && e.mesh_kind.is_some());
                        if mesh.is_some() {
                            *selected_id = hit;
                        }
                        self.assets
                            .apply_drop(&payload, mesh, asset_catalog, &mut commands);
                    }
                }
            }
            if debug_enabled && let Some(panel) = active_debug_panel {
                show_debug_panel(
                    context,
                    panels.debug_panel,
                    panel,
                    &mut active_debug_panel,
                    &mut viewport_debug,
                    profiler,
                    (&self.profiler_history, runtime_debug),
                );
            }
            if debug_enabled && !runtime_debug.lines.is_empty() {
                let painter = context
                    .layer_painter(egui::LayerId::background())
                    .with_clip_rect(panels.viewport);
                for l in &runtime_debug.lines {
                    if let (Some((a, _)), Some((b, _))) = (
                        project_to_viewport(l.a, camera, panels.viewport),
                        project_to_viewport(l.b, camera, panels.viewport),
                    ) {
                        let [r, g, b1, alpha] = l.color;
                        painter.line_segment(
                            [a, b],
                            egui::Stroke::new(
                                1.7,
                                egui::Color32::from_rgba_unmultiplied(r, g, b1, alpha),
                            ),
                        );
                    }
                }
            }
            for e in entities.iter().filter(|e| {
                e.components.body.is_some()
                    && (viewport_debug.show_colliders
                        || (mode == EngineMode::Editor && Some(e.id) == *selected_id))
                    && crate::project::visible(entities, e)
            }) {
                show_collider(context, panels.viewport, camera, e);
            }
            if mode == EngineMode::Editor && self.assets.editing_material() {
                egui::Area::new(Id::unique("preview-rotation"))
                    .movable(false)
                    .order(Order::Background)
                    .fixed_pos(panels.viewport.min)
                    .show(context, |ui| {
                        let response =
                            ui.allocate_response(panels.viewport.size(), egui::Sense::drag());
                        if response.dragged() {
                            self.assets.rotate(response.drag_delta());
                        }
                        response
                            .on_hover_cursor(egui::CursorIcon::Grab)
                            .on_hover_text("Drag to rotate preview");
                    });
            } else if mode == EngineMode::Editor {
                let selected = entities
                    .iter()
                    .find(|entity| Some(entity.id) == *selected_id);

                let painting = self.assets.terrain_open
                    && selected.is_some_and(|e| {
                        crate::project::visible(entities, e)
                            && crate::terrain::Terrain::paint_viewport(
                                context,
                                panels.viewport,
                                camera,
                                e,
                                &mut commands,
                            )
                    });
                if !painting
                    && (animating
                        || !editing::marquee(
                            context,
                            panels.viewport,
                            camera,
                            entities,
                            selected_id,
                            &mut self.multiple,
                        ))
                {
                    let before = commands.len();
                    show_gizmo(
                        context,
                        panels.viewport,
                        preview.iter().find(|e| {
                            Some(e.id) == *selected_id
                                && !e.components.folder
                                && (!animating || e.components.bone || !self.timeline.preview)
                        }),
                        (gizmo_mode, self.local, mesh_library, animating),
                        camera,
                        &mut active_gizmo_axis,
                        &mut commands,
                    );
                    if gizmo_mode == GizmoMode::Move && !animating && active_gizmo_axis.is_none() {
                        let drag = Id::unique("free-mesh");
                        let (pressed, down, p, origin, shift) = context.input(|i| {
                            (
                                i.pointer.primary_pressed(),
                                i.pointer.primary_down(),
                                i.pointer.interact_pos(),
                                i.pointer.press_origin(),
                                i.modifiers.shift,
                            )
                        });
                        if pressed || !down {
                            context.data_mut(|d| d.remove::<u32>(drag));
                        }
                        if pressed
                            && !shift
                            && let Some(o) = origin.filter(|p| {
                                panels.viewport.contains(*p) && viewport_input(context, *p)
                            })
                            && let Some(id) = pick_scene_entity(
                                o,
                                panels.viewport,
                                entities,
                                camera,
                                mesh_library,
                            )
                            && entities.iter().any(|e| e.id == id && e.mesh_kind.is_some())
                        {
                            context.data_mut(|d| {
                                d.insert_temp(drag, id);
                            });
                        }
                        if let Some(id) = context.data(|d| d.get_temp::<u32>(drag))
                            && let Some(p) = p.filter(|p| {
                                panels.viewport.contains(*p)
                                    && origin.is_some_and(|o| o.distance(*p) > 4.)
                            })
                            && let Some(source) = entities.iter().find(|e| e.id == id)
                        {
                            if *selected_id != Some(id) {
                                editing::choose(Some(id), selected_id, &mut self.multiple, false);
                            }
                            if let Some(updated) = editing::place(
                                source,
                                p,
                                panels.viewport,
                                camera,
                                entities,
                                mesh_library,
                                &self.multiple,
                            ) {
                                commands.push(UiCommand::UpdateEntity(updated));
                            }
                        }
                    }
                    if gizmo_mode == GizmoMode::Move
                        && active_gizmo_axis.is_some()
                        && commands.len() > before
                        && let Some(UiCommand::UpdateEntity(updated)) = commands.last_mut()
                    {
                        let (pointer, surface, vertex) = context.input(|i| {
                            (
                                i.pointer.interact_pos(),
                                self.preferences.held(i, "B"),
                                self.preferences.held(i, "V"),
                            )
                        });
                        if let Some(p) = pointer
                            && !context.input(|i| i.modifiers.ctrl)
                            && (surface || vertex)
                        {
                            editing::snap(
                                updated,
                                p,
                                panels.viewport,
                                camera,
                                entities,
                                mesh_library,
                                vertex,
                            );
                        }
                    }
                    if animating
                        && commands.len() > before
                        && let Some(original) = selected.filter(|e| {
                            e.components.bone && crate::rig::skeleton(entities, e.id).is_some()
                        })
                        && let Some(UiCommand::UpdateEntity(pose)) = commands.last_mut()
                    {
                        if self.rig.ik
                            && gizmo_mode == GizmoMode::Move
                            && let Some(batch) =
                                self.rig
                                    .record_chain(entities, preview, pose, self.timeline.time)
                        {
                            *commands.last_mut().unwrap() = UiCommand::ReplaceScene(batch);
                        } else {
                            *pose = self.rig.record(original, pose, self.timeline.time);
                        }
                        self.timeline.seek(self.timeline.time);
                    } else if self.multiple.len() > 1
                        && commands.len() > before
                        && let Some(old) = selected
                        && let Some(UiCommand::UpdateEntity(next)) = commands.last()
                    {
                        let batch =
                            editing::transform_selection(entities, &self.multiple, old, next);
                        *commands.last_mut().unwrap() =
                            UiCommand::TransformSelection(old.id, batch);
                    }
                    let viewport_clicked = context.input(|input| {
                        input
                            .pointer
                            .button_clicked(egui::PointerButton::Primary)
                            .then(|| input.pointer.interact_pos())
                            .flatten()
                    });
                    if let Some(pointer) = viewport_clicked.filter(|pointer| {
                        panels.viewport.contains(*pointer)
                            && (!context.is_pointer_over_egui()
                                || context
                                    .layer_id_at(*pointer)
                                    .is_some_and(|layer| layer.id == Id::unique("transform-gizmo")))
                    }) {
                        let joint = preview
                            .iter()
                            .filter(|e| {
                                animating
                                    && !viewport_debug.hide_bones
                                    && e.components.bone
                                    && crate::rig::skeleton(entities, e.id) == rig_root
                            })
                            .find(|e| {
                                project_to_viewport(e.transform.position, camera, panels.viewport)
                                    .is_some_and(|(p, _)| p.distance(pointer) < 10.)
                            });
                        if animating {
                            if let Some(bone) = joint {
                                editing::choose(
                                    Some(bone.id),
                                    selected_id,
                                    &mut self.multiple,
                                    false,
                                );
                            }
                        } else {
                            editing::choose(
                                pick_scene_entity(
                                    pointer,
                                    panels.viewport,
                                    entities,
                                    camera,
                                    mesh_library,
                                ),
                                selected_id,
                                &mut self.multiple,
                                context.input(|i| i.modifiers.shift || i.modifiers.command),
                            );
                        }
                        active_gizmo_axis = None;
                    }
                }
                if !self.preferences.open {
                    show_viewport_hint(context, panels.viewport, entities.is_empty());
                }
            }
            if mode == EngineMode::Editor && !recording {
                editing::palette(
                    context,
                    &mut self.command_query,
                    &mut action,
                    &mut commands,
                    &mut self.preferences,
                );
            }
            let typing = context.egui_wants_keyboard_input();
            let open = !animating
                && !egui::Popup::is_any_open(context)
                && context.input(|i| {
                    i.pointer.secondary_clicked()
                        || (mode == EngineMode::Playing
                            && !typing
                            && self.preferences.pressed(i, "Ctrl+Space"))
                });
            if open {
                self.menu_anchor = context
                    .pointer_interact_pos()
                    .unwrap_or(panels.viewport.center());
                if mode == EngineMode::Editor
                    && panels.viewport.contains(self.menu_anchor)
                    && viewport_input(context, self.menu_anchor)
                    && context.input(|i| i.pointer.secondary_clicked())
                    && let Some(id) = pick_scene_entity(
                        self.menu_anchor,
                        panels.viewport,
                        entities,
                        camera,
                        mesh_library,
                    )
                {
                    *selected_id = Some(id);
                }
                egui::Popup::open_id(context, menu_id);
            }
            menu_visible = egui::Popup::is_id_open(context, menu_id);
            let at = self.menu_anchor;
            egui::Popup::new(menu_id, context.clone(), at, egui::LayerId::background())
                .kind(egui::PopupKind::Menu)
                .layout(egui::Layout::top_down_justified(egui::Align::Min))
                .style(egui::containers::menu::menu_style)
                .open_memory(None)
                .show(|ui| {
                    ui.set_min_width(182.);
                    if panels.console.contains(at) {
                        if ui.button("Clear input").clicked() {
                            console_input.clear();
                        }
                        if ui.button("Copy output").clicked() {
                            context.copy_text(
                                runtime_debug
                                    .console_lines
                                    .iter()
                                    .map(|line| line.message.as_str())
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            );
                        }
                        return;
                    }
                    if mode == EngineMode::Editor {
                        let scene_target =
                            panels.viewport.contains(at) || panels.explorer.contains(at);
                        if scene_target {
                            egui::containers::menu::SubMenuButton::new("Add construct")
                                .config(
                                    egui::containers::menu::MenuConfig::default().close_behavior(
                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                    ),
                                )
                                .ui(ui, |ui| {
                                    add_construct_menu(
                                        ui,
                                        next_entity_id,
                                        selected_id,
                                        entities,
                                        &mut commands,
                                    )
                                });
                        }
                        if !animating && panels.assets.contains(at) {
                            if let Some(path) = self.assets.folder_menu.clone() {
                                ui.colored_label(GOLD, &path);
                                if ui.button("Open folder").clicked() {
                                    self.assets.open_folder(&path);
                                }
                                if ui.button("Copy folder path").clicked() {
                                    ui.ctx().copy_text(path.clone());
                                }
                                if ui.button("Import here…").clicked() {
                                    commands.push(UiCommand::PickImportAsset(path.clone()));
                                }
                                if ui.button("New material here").clicked() {
                                    self.assets.new_material(&path);
                                }
                                if ui.button("New node image here").clicked() {
                                    self.assets.open_image = Some(String::new());
                                }
                                if ui.button("New subfolder…").clicked() {
                                    self.asset_folder = format!("{path}/");
                                }
                                if ui.button("Delete empty folder").clicked() {
                                    commands.push(UiCommand::RemoveEmptyFolder(path));
                                }
                                return;
                            }
                            if let Some(path) = &self.assets.context_asset {
                                if (path.ends_with(".glb") || path.ends_with(".gltf"))
                                    && ui.button("Insert animated rig").clicked()
                                {
                                    commands.push(UiCommand::ImportRig(path.clone()));
                                }
                                if path.ends_with(".ahprefab")
                                    && ui.button("Instantiate prefab").clicked()
                                {
                                    commands.push(UiCommand::Instantiate(path.clone()));
                                }
                                ui.menu_button("Delete asset…", |ui| {
                                    ui.label(path);
                                    ui.label("Other scenes may reference this file.");
                                    if ui.button("Delete permanently").clicked() {
                                        commands.push(UiCommand::DeleteAsset(path.clone()));
                                        ui.close();
                                    }
                                });
                            }
                            if ui.button("New Node Image").clicked() {
                                self.assets.open_image = Some(String::new());
                            }
                            if let Some(path) = &self.assets.image_menu
                                && ui.button("Open in node editor").clicked()
                            {
                                self.assets.open_image = Some(path.clone());
                            }
                            if !self.scene.is_empty()
                                && ui.button("Use scene asset folder").clicked()
                            {
                                self.asset_folder = "scene/".into();
                            }
                            if ui.button("Use global asset folder").clicked() {
                                self.asset_folder.clear();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Import files…")
                                        .shortcut_text(self.preferences.binding("Ctrl+I")),
                                )
                                .clicked()
                            {
                                action = Some(Action::Import);
                            }
                            if ui.button("New material").clicked() {
                                self.assets.new_material(&self.asset_folder);
                            }
                        } else if panels.explorer.contains(at) {
                            if let Some(e) = entities.iter().find(|e| Some(e.id) == *selected_id) {
                                if e.components.canvas.is_some()
                                    && ui.button("Edit canvas").clicked()
                                {
                                    self.assets.open_canvas = Some(e.id);
                                }
                                if e.components.parent.is_some()
                                    && ui.button("Move to root").clicked()
                                {
                                    let mut updated = e.clone();
                                    updated.components.parent = None;
                                    commands.push(UiCommand::UpdateEntity(updated));
                                }
                            }
                            if ui.button("Clear filter").clicked() {
                                explorer_filter.clear();
                            }
                            if ui.button("Select first match").clicked() {
                                *selected_id = entities
                                    .iter()
                                    .find(|e| {
                                        e.name
                                            .to_lowercase()
                                            .contains(&explorer_filter.to_lowercase())
                                    })
                                    .map(|e| e.id);
                            }
                        } else if panels.inspector.contains(at) {
                            if entities
                                .iter()
                                .any(|e| Some(e.id) == *selected_id && !e.components.folder)
                                && ui.button("Reset transform").clicked()
                            {
                                action = Some(Action::Reset);
                            }
                        } else if panels.viewport.contains(at)
                            && ui
                                .add(
                                    egui::Button::new("Reset view")
                                        .shortcut_text(self.preferences.binding("Home")),
                                )
                                .clicked()
                        {
                            home = true;
                        }
                        ui.separator();
                        if !scene_target && !panels.inspector.contains(at) {
                            return;
                        }
                        if let Some(e) = entities
                            .iter()
                            .find(|e| Some(e.id) == *selected_id && !e.components.folder)
                        {
                            if e.components.embedded_obj.is_some()
                                && ui.button("Save mesh to assets").clicked()
                            {
                                commands.push(UiCommand::ExportBoolean(e.id));
                            }
                            ui.menu_button("Copy transform", |ui| {
                                for (i, label) in ["Transform", "Position", "Rotation", "Scale"]
                                    .iter()
                                    .enumerate()
                                {
                                    if ui.button(*label).clicked() {
                                        self.transform_clipboard = Some((e.transform, i));
                                        ui.close();
                                    }
                                }
                            });
                            if let Some((t, part)) = self.transform_clipboard {
                                ui.menu_button("Apply", |ui| {
                                    for (i, label) in ["Transform", "Position", "Rotation", "Scale"]
                                        .iter()
                                        .enumerate()
                                    {
                                        if ui
                                            .add_enabled(
                                                part == 0 || part == i,
                                                egui::Button::new(*label),
                                            )
                                            .clicked()
                                        {
                                            let mut edited = e.clone();
                                            match i {
                                                1 => edited.transform.position = t.position,
                                                2 => edited.transform.rotation = t.rotation,
                                                3 => edited.transform.scale = t.scale,
                                                _ => edited.transform = t,
                                            }
                                            commands.push(UiCommand::UpdateEntity(edited));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        }
                        if !scene_target {
                            return;
                        }
                        if selected_id.is_some() {
                            if self.multiple.len() >= 2
                                || entities.iter().any(|e| {
                                    Some(e.id) == *selected_id && !e.components.operands.is_empty()
                                })
                            {
                                ui.menu_button("Boolean", |ui| {
                                    for (op, label, key) in crate::csg::TOOLS {
                                        if ui
                                            .add(
                                                egui::Button::new(label)
                                                    .shortcut_text(self.preferences.binding(key)),
                                            )
                                            .clicked()
                                        {
                                            action = Some(Action::Boolean(op));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            for (label, key, a) in [
                                ("Focus", "F", Action::Focus),
                                ("Rename", "F2", Action::Rename),
                                ("Hide / show", "H", Action::Visibility),
                                ("Duplicate", "Ctrl+D", Action::Duplicate),
                                ("Save as prefab", "", Action::Prefab),
                                ("Copy", "Ctrl+C", Action::Copy),
                                ("Group", "Ctrl+G", Action::Group),
                                ("Ungroup", "Ctrl+Shift+G", Action::Ungroup),
                                ("Delete", "Delete", Action::Delete),
                            ] {
                                if ui
                                    .add(
                                        egui::Button::new(label)
                                            .shortcut_text(self.preferences.binding(key)),
                                    )
                                    .clicked()
                                {
                                    action = Some(a);
                                }
                            }
                        }
                        if ui
                            .add_enabled(
                                self.copied.is_some(),
                                egui::Button::new("Paste")
                                    .shortcut_text(self.preferences.binding("Ctrl+V")),
                            )
                            .clicked()
                        {
                            action = Some(Action::Paste);
                        }
                        ui.separator();
                        if ui
                            .add(
                                egui::Button::new("Undo")
                                    .shortcut_text(self.preferences.binding("Ctrl+Z")),
                            )
                            .clicked()
                        {
                            commands.push(UiCommand::Undo);
                        }
                        if ui
                            .add(
                                egui::Button::new("Redo")
                                    .shortcut_text(self.preferences.binding("Ctrl+Y")),
                            )
                            .clicked()
                        {
                            commands.push(UiCommand::Redo);
                        }
                        if ui
                            .add(
                                egui::Button::new("Play")
                                    .shortcut_text(self.preferences.binding("F5")),
                            )
                            .clicked()
                        {
                            commands.push(UiCommand::StartPlay);
                        }
                    } else if ui
                        .add(
                            egui::Button::new("Stop")
                                .shortcut_text(self.preferences.binding("Shift+F5")),
                        )
                        .clicked()
                    {
                        commands.push(UiCommand::StopPlay);
                    }
                });
            if let Some(id) = self.assets.open_canvas.take()
                && mode == EngineMode::Editor
            {
                self.studio.edit_canvas(id);
            }
            if let Some(path) = self.assets.open_image.take()
                && let Some(manager) = manager
                && let Err(e) = self.studio.edit_image(&path, manager, &self.asset_folder)
            {
                self.assets.image_menu = None;
                commands.push(UiCommand::Status(format!("Image error: {e:#}")));
            }
            if !self.preferences.open
                && !self.preferences.shaders_open
                && !egui::Popup::is_any_open(context)
            {
                show_resize_handles(context, panels, logical_size, &mut dock_layout);
            }
            show_docking_targets(context, panels, &mut dock_layout);
        });
        if animating {
            self.timeline.height = dock_layout
                .bottom_height
                .clamp(210., (logical_size[1] as f32 - 200.).max(210.));
            (
                dock_layout.console,
                dock_layout.assets,
                dock_layout.bottom_height,
            ) = original_slots;
        }
        self.dock_layout = dock_layout;
        let wants_keyboard_input = self.context.egui_wants_keyboard_input();
        let popup_active = egui::Popup::is_any_open(&self.context);
        let mut escape = false;
        self.context.input(|input| {
            if recording
                || self.preferences.capturing()
                || wants_keyboard_input
                || menu_visible
                || editing
                || popup_active
            {
                return;
            }
            let key = |s| self.preferences.pressed(input, s);
            if debug_enabled {
                if key("Shift+F2") {
                    active_debug_panel =
                        toggle_debug_panel(active_debug_panel, DebugPanel::Profiler);
                } else if key("Shift+F3") {
                    active_debug_panel =
                        toggle_debug_panel(active_debug_panel, DebugPanel::Viewport);
                }
            }
            if key("F5") || key("Shift+F5") {
                commands.push(if key("Shift+F5") {
                    UiCommand::StopPlay
                } else {
                    UiCommand::StartPlay
                });
                return;
            }
            if key("Ctrl+1")
                || key("Ctrl+2")
                || key("Ctrl+3")
                || key("Ctrl+4")
                || key("Ctrl+5")
                || key("Ctrl+6")
            {
                self.assets.terrain_open = key("Ctrl+6") && mode == EngineMode::Editor;
                self.timeline.open = mode == EngineMode::Editor && key("Ctrl+4") && !animating;
                if mode == EngineMode::Editor && key("Ctrl+5") {
                    self.assets.open_image = Some(String::new());
                }
                self.assets.lighting_open = key("Ctrl+2");
                self.assets.material_open = key("Ctrl+3");
                return;
            }
            if mode != EngineMode::Editor {
                return;
            }
            if !animating && key("Ctrl+A") {
                self.multiple = entities.iter().map(|e| e.id).collect();
                *selected_id = entities.last().map(|e| e.id);
            }
            if key("L") {
                self.local = !self.local;
            }
            if key("Ctrl+S") {
                commands.push(UiCommand::Scene(crate::project::Operation::Save(
                    if self.scene.is_empty() {
                        self.scene_input.clone()
                    } else {
                        self.scene.clone()
                    },
                )));
            }
            if !animating
                && (key("Ctrl+R") || key("Ctrl+T"))
                && let Some(mut entity) = entities
                    .iter()
                    .find(|e| Some(e.id) == *selected_id)
                    .filter(|e| !e.components.folder)
                    .cloned()
            {
                entity.transform.rotation = rotate_world(
                    entity.transform.rotation,
                    usize::from(key("Ctrl+T")),
                    std::f32::consts::FRAC_PI_2,
                );
                commands.push(UiCommand::UpdateEntity(entity));
            }
            if key("Ctrl+Z") {
                commands.push(UiCommand::Undo);
                return;
            }
            if key("Ctrl+Y") || key("Ctrl+Shift+Z") {
                commands.push(UiCommand::Redo);
                return;
            }
            escape = key("Escape");
            if animating && key("F") {
                focus_requested = true;
            }
            if key("1") {
                gizmo_mode = GizmoMode::Move;
            } else if key("2") {
                gizmo_mode = GizmoMode::Rotate;
            } else if key("3") {
                gizmo_mode = GizmoMode::Scale;
            }
            if animating {
                return;
            }
            for (op, _, binding) in crate::csg::TOOLS {
                if key(binding) {
                    action = Some(Action::Boolean(op));
                }
            }
            for (binding, choice) in [
                ("F", Action::Focus),
                ("H", Action::Visibility),
                ("F2", Action::Rename),
                ("Delete", Action::Delete),
                ("Ctrl+D", Action::Duplicate),
                ("Ctrl+C", Action::Copy),
                ("Ctrl+V", Action::Paste),
                ("Ctrl+I", Action::Import),
                ("Ctrl+G", Action::Group),
                ("Ctrl+Shift+G", Action::Ungroup),
            ] {
                if key(binding) {
                    action = Some(choice);
                }
            }
            home = key("Home");
        });
        // Context::input holds a read lock. Defer all context writes until it returns.
        if escape
            && self
                .context
                .data_mut(|d| d.remove_temp::<u32>(Id::unique("pick-parent")))
                .is_none()
            && !animating
        {
            *selected_id = None;
            self.multiple.clear();
            active_gizmo_axis = None;
        }
        if let Some(action) = action {
            let selected = entities.iter().find(|e| Some(e.id) == *selected_id);
            match action {
                Action::Boolean(op) => {
                    let mut ids = self
                        .multiple
                        .iter()
                        .copied()
                        .filter(|id| Some(*id) != *selected_id)
                        .collect::<Vec<_>>();
                    ids.extend(*selected_id);
                    commands.push(UiCommand::Boolean(op, ids));
                }
                Action::Group => {
                    self.multiple.extend(*selected_id);
                    if let Some(batch) = editing::group(entities, &self.multiple, next_entity_id) {
                        commands.push(UiCommand::ReplaceScene(batch));
                        *selected_id = Some(next_entity_id);
                        self.multiple.clear();
                    }
                }
                Action::Ungroup => {
                    if let Some(batch) = selected_id.and_then(|id| editing::ungroup(entities, id)) {
                        commands.push(UiCommand::ReplaceScene(batch));
                        *selected_id = None;
                        self.multiple.clear();
                    }
                }
                Action::Focus => focus_requested = true,
                Action::Rename => {
                    self.assets.lighting_open = false;
                    self.assets.terrain_open = false;
                    self.assets.material_open = false;
                    self.rename = selected.is_some();
                }
                Action::Prefab => {
                    if let Some(e) = selected {
                        let folder = if self.scene.is_empty() { "" } else { "scene/" };
                        let name: String = e
                            .name
                            .chars()
                            .filter(|c| c.is_alphanumeric() || " _-".contains(*c))
                            .collect();
                        commands.push(UiCommand::SavePrefab(
                            e.id,
                            format!("{folder}{name}.ahprefab"),
                        ));
                    }
                }
                Action::Copy => self.copied = selected.cloned(),
                Action::Paste | Action::Duplicate => {
                    let source = if action == Action::Paste {
                        self.copied.as_ref()
                    } else {
                        selected
                    };
                    if let Some(entity) = source {
                        commands.push(UiCommand::Insert(duplicate(
                            entities,
                            entity,
                            next_entity_id,
                        )));
                        *selected_id = Some(next_entity_id);
                    }
                }
                Action::Import => {
                    commands.push(UiCommand::PickImportAsset(self.asset_folder.clone()))
                }
                Action::Delete if self.multiple.len() > 1 => {
                    let removed = self
                        .multiple
                        .iter()
                        .flat_map(|&id| crate::project::descendants(entities, id))
                        .collect::<HashSet<_>>();
                    commands.push(UiCommand::ReplaceScene(
                        entities
                            .iter()
                            .filter(|e| !removed.contains(&e.id))
                            .cloned()
                            .collect(),
                    ));
                    *selected_id = None;
                    self.multiple.clear();
                }
                Action::Delete => {
                    if let Some(id) = selected_id.take() {
                        commands.push(UiCommand::DeleteEntity(id));
                    }
                }
                Action::Visibility | Action::Reset => {
                    if let Some(mut entity) = selected.cloned() {
                        if action == Action::Reset {
                            entity.transform = Default::default();
                        } else {
                            entity.enabled = !entity.enabled;
                        }
                        commands.push(UiCommand::UpdateEntity(entity));
                    }
                }
            }
        }
        if focus_requested
            && let Some(entity) = entities
                .iter()
                .find(|entity| Some(entity.id) == *selected_id)
        {
            (self.camera_target_goal, self.camera_distance_goal) =
                focus_bounds(entity, mesh_library, camera, panels.viewport.aspect_ratio());
        }
        if home {
            self.home();
        }
        self.gizmo_mode = gizmo_mode;
        self.active_gizmo_axis = active_gizmo_axis;
        self.active_debug_panel = active_debug_panel;
        self.viewport_debug = viewport_debug;
        if mode == EngineMode::Playing && viewport_debug != viewport_debug_before {
            commands.push(UiCommand::SetViewportDebug {
                show_wireframe: viewport_debug.show_wireframe,
                show_normals: viewport_debug.show_normals,
                show_colliders: viewport_debug.show_colliders,
            });
        }
        let paint_jobs = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        let clipboard_text = output
            .platform_output
            .commands
            .iter()
            .rev()
            .find_map(|command| match command {
                egui::OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            });
        let open_url =
            output
                .platform_output
                .commands
                .iter()
                .rev()
                .find_map(|command| match command {
                    egui::OutputCommand::OpenUrl(url) => Some(url.url.clone()),
                    _ => None,
                });
        Ok(UiFrame {
            paint_jobs,
            textures_delta: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
            viewport_rect: panels.viewport,
            viewport_debug,
            selection: if mode == EngineMode::Editor {
                self.multiple.clone()
            } else {
                HashSet::new()
            },
            stage: mode == EngineMode::Editor
                && self.timeline.open
                && !self.timeline.in_scene
                && self.selected_entity_id.is_some()
                && !self.studio.active(),
            selected_entity_id: (mode == EngineMode::Editor)
                .then_some(self.selected_entity_id)
                .flatten(),
            clipboard_text,
            open_url,
            commands,
        })
    }

    pub fn pointer_modifiers(&mut self, ctrl: bool, shift: bool, alt: bool) {
        self.modifiers = Modifiers {
            ctrl,
            command: ctrl,
            shift,
            alt,
            ..Default::default()
        };
        self.pending_events
            .push(EguiEvent::ModifiersChanged(self.modifiers));
    }
    pub fn key_stroke(&mut self, key: Key, ctrl: bool, shift: bool, alt: bool) {
        let modifiers = Modifiers {
            command: ctrl,
            ctrl,
            shift,
            alt,
            ..Modifiers::default()
        };
        self.pending_events
            .push(EguiEvent::ModifiersChanged(modifiers));
        for pressed in [true, false] {
            self.pending_events.push(EguiEvent::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
    }
    pub fn pointer(&mut self, point: Pos2, pressed: Option<bool>) {
        if let Some(value) = pressed {
            self.push_pointer_button(MouseButton::Left, point.x, point.y, value);
        } else {
            self.pending_events.push(EguiEvent::PointerMoved(point));
        }
    }
    pub fn click(&mut self, point: Pos2, secondary: bool) {
        let button = if secondary {
            MouseButton::Right
        } else {
            MouseButton::Left
        };
        for pressed in [true, false] {
            self.push_pointer_button(button, point.x, point.y, pressed);
        }
    }
    fn push_pointer_button(&mut self, button: MouseButton, x: f32, y: f32, pressed: bool) {
        let button = match button {
            MouseButton::Left => egui::PointerButton::Primary,
            MouseButton::Right => egui::PointerButton::Secondary,
            MouseButton::Middle => egui::PointerButton::Middle,
            MouseButton::X1 => egui::PointerButton::Extra1,
            MouseButton::X2 => egui::PointerButton::Extra2,
            MouseButton::Unknown => return,
        };
        let position = Pos2::new(x, y);
        self.pending_events.push(EguiEvent::PointerMoved(position));
        self.pending_events.push(EguiEvent::PointerButton {
            pos: position,
            button,
            pressed,
            modifiers: self.modifiers,
        });
    }
}

#[derive(Clone, Copy)]
struct PanelRects {
    toolbar: Rect,
    explorer: Rect,
    console: Rect,
    viewport: Rect,
    inspector: Rect,
    assets: Rect,
    debug_panel: Rect,
}

fn panel_layout(size: [u32; 2], layout: DockLayout) -> PanelRects {
    let width = size[0] as f32;
    let height = size[1] as f32;
    let toolbar_height = 48.0_f32.min(height);
    let slots = [
        layout.explorer,
        layout.inspector,
        layout.console,
        layout.assets,
    ];
    let count = |dock| slots.iter().filter(|slot| **slot == dock).count();
    let has_left = count(DockSlot::Left) > 0;
    let has_right = count(DockSlot::Right) > 0;
    let top_count = count(DockSlot::Top);
    let bottom_count = count(DockSlot::Bottom);
    let vertical_budget = (height - toolbar_height - 120.0).max(0.0);
    let desired_top = if top_count > 0 {
        layout.top_height
    } else {
        0.0
    };
    let desired_bottom = if bottom_count > 0 {
        layout.bottom_height
    } else {
        0.0
    };
    let desired_vertical = desired_top + desired_bottom;
    let vertical_scale = if desired_vertical > vertical_budget && desired_vertical > 0.0 {
        vertical_budget / desired_vertical
    } else {
        1.0
    };
    let top_height = desired_top * vertical_scale;
    let bottom_height = desired_bottom * vertical_scale;
    let body_top = toolbar_height + top_height;
    let body_bottom = height - bottom_height;
    let body_height = (body_bottom - body_top).max(0.0);
    let desired_left = if has_left { layout.left_width } else { 0.0 };
    let desired_right = if has_right { layout.right_width } else { 0.0 };
    let desired_total = desired_left + desired_right;
    let side_budget = (width - 150.0).max(0.0);
    let side_scale = if desired_total > side_budget && desired_total > 0.0 {
        side_budget / desired_total
    } else {
        1.0
    };
    let left_width = desired_left * side_scale;
    let right_width = desired_right * side_scale;
    let viewport_left = left_width;
    let viewport_right = (width - right_width).max(viewport_left);
    let viewport_rect = Rect::from_min_max(
        Pos2::new(viewport_left, body_top),
        Pos2::new(viewport_right, body_bottom.max(body_top)),
    );
    let mut rects = [Rect::NOTHING; 4];
    for (dock, dock_count, origin, extent, vertical) in [
        (
            DockSlot::Left,
            count(DockSlot::Left),
            Pos2::new(0.0, body_top),
            Vec2::new(left_width, body_height),
            true,
        ),
        (
            DockSlot::Right,
            count(DockSlot::Right),
            Pos2::new(viewport_right, body_top),
            Vec2::new(right_width, body_height),
            true,
        ),
        (
            DockSlot::Top,
            top_count,
            Pos2::new(0.0, toolbar_height),
            Vec2::new(width, top_height),
            false,
        ),
        (
            DockSlot::Bottom,
            bottom_count,
            Pos2::new(0.0, body_bottom),
            Vec2::new(width, bottom_height),
            false,
        ),
    ] {
        if dock_count == 0 {
            continue;
        }
        let mut offset = 0.0;
        for index in 0..slots.len() {
            if slots[index] != dock {
                continue;
            }
            let segment = if vertical {
                extent.y / dock_count as f32
            } else {
                extent.x / dock_count as f32
            };
            let min = if vertical {
                Pos2::new(origin.x, origin.y + offset)
            } else {
                Pos2::new(origin.x + offset, origin.y)
            };
            let max = if vertical {
                Pos2::new(origin.x + extent.x, origin.y + offset + segment)
            } else {
                Pos2::new(origin.x + offset + segment, origin.y + extent.y)
            };
            rects[index] = Rect::from_min_max(min, max);
            offset += segment;
        }
    }
    let toolbar_rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(width, toolbar_height));
    let debug_panel_top = (viewport_rect.max.y - 360.0).max(viewport_rect.min.y);
    let debug_panel_rect = Rect::from_min_max(
        Pos2::new(viewport_rect.min.x, debug_panel_top),
        viewport_rect.max,
    );
    PanelRects {
        toolbar: toolbar_rect,
        explorer: rects[0],
        console: rects[2],
        viewport: viewport_rect,
        inspector: rects[1],
        assets: rects[3],
        debug_panel: debug_panel_rect,
    }
}

struct ToolbarState<'a> {
    animating: bool,
    boolean: Option<&'a mut Option<Action>>,
    preferences: &'a mut crate::preferences::Preferences,
    reset_layout: &'a mut bool,
    scene: &'a str,
    pending: &'a mut Option<crate::project::Operation>,
    input: &'a mut String,
    local: &'a mut bool,
    next_entity_id: u32,
    entities: &'a [SceneEntity],
    selected_id: &'a mut Option<u32>,
    gizmo_mode: &'a mut GizmoMode,
    debug_enabled: bool,
    active_debug_panel: &'a mut Option<DebugPanel>,
}

fn show_toolbar(
    context: &EguiContext,
    rect: Rect,
    mode: EngineMode,
    state: ToolbarState<'_>,
    commands: &mut Vec<UiCommand>,
) {
    panel_area(context, "engine-toolbar", rect, theme::INK, |ui| {
        ui.horizontal(|ui| {
            if mode == EngineMode::Editor {
                theme::brand(ui);
                egui::containers::menu::MenuButton::new("File")
                    .config(
                        egui::containers::menu::MenuConfig::default()
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                    )
                    .ui(ui, |ui| {
                        state.preferences.file(
                            ui,
                            state.scene,
                            state.input,
                            state.pending,
                            commands,
                            state.reset_layout,
                        )
                    })
                    .0
                    .on_hover_text("Scenes, recovery and playtest contexts");
                let prefs = ui
                    .selectable_label(state.preferences.open, "Preferences")
                    .on_hover_text("Appearance, navigation, shortcuts and autosave");
                if prefs.clicked() {
                    state.preferences.open = !state.preferences.open;
                }
                prefs.context_menu(|ui| {
                    if ui.button("Reset layout").clicked() {
                        *state.reset_layout = true;
                        ui.close();
                    }
                });
                ui.separator();
                ui.label(
                    egui::RichText::new(if state.scene.is_empty() {
                        "Untitled"
                    } else {
                        state.scene
                    })
                    .color(BLUE),
                )
                .on_hover_text(format!("Playtest context · {}", state.preferences.active));
                if icons::button(
                    ui,
                    Icon::Save,
                    &format!("Save scene   {}", state.preferences.binding("Ctrl+S")),
                    false,
                    TEXT,
                ) {
                    commands.push(UiCommand::Scene(crate::project::Operation::Save(
                        if state.scene.is_empty() {
                            state.input.clone()
                        } else {
                            state.scene.into()
                        },
                    )));
                }
                ui.separator();
                if icons::button(
                    ui,
                    Icon::Play,
                    &format!("Play   {}", state.preferences.binding("F5")),
                    false,
                    TEAL,
                ) {
                    commands.push(UiCommand::StartPlay);
                }
                ui.separator();
                if let Some(action) = state.boolean
                    && ui.available_width() > 420.
                {
                    for ((op, name, binding), icon) in crate::csg::TOOLS.into_iter().zip([
                        Icon::Union,
                        Icon::Subtract,
                        Icon::Intersect,
                        Icon::Separate,
                    ]) {
                        if icons::button(ui, icon, &format!("{name}   {binding}"), false, VIOLET) {
                            *action = Some(Action::Boolean(op));
                        }
                    }
                    ui.separator();
                }
                for (icon, label, m) in [
                    (Icon::Move, "Move   1", GizmoMode::Move),
                    (Icon::Rotate, "Rotate   2", GizmoMode::Rotate),
                    (Icon::Scale, "Scale   3", GizmoMode::Scale),
                ] {
                    let (label, key) = label.split_once("   ").unwrap();
                    if icons::button(
                        ui,
                        icon,
                        &format!("{label}   {}", state.preferences.binding(key)),
                        *state.gizmo_mode == m,
                        TEXT,
                    ) {
                        *state.gizmo_mode = m;
                    }
                }
                if icons::button(
                    ui,
                    if *state.local {
                        Icon::Local
                    } else {
                        Icon::World
                    },
                    &format!(
                        "{} axes   {}",
                        if *state.local { "Local" } else { "World" },
                        state.preferences.binding("L")
                    ),
                    *state.local,
                    BLUE,
                ) {
                    *state.local = !*state.local;
                }
                if !state.animating
                    && let Some(selected) = state
                        .entities
                        .iter()
                        .find(|e| Some(e.id) == *state.selected_id)
                {
                    ui.separator();
                    if icons::button(
                        ui,
                        Icon::Copy,
                        &format!("Duplicate   {}", state.preferences.binding("Ctrl+D")),
                        false,
                        TEXT,
                    ) {
                        commands.push(UiCommand::Insert(duplicate(
                            state.entities,
                            selected,
                            state.next_entity_id,
                        )));
                        *state.selected_id = Some(state.next_entity_id);
                    }
                    if icons::button(
                        ui,
                        Icon::Trash,
                        &format!("Delete   {}", state.preferences.binding("Delete")),
                        false,
                        RED,
                    ) {
                        commands.push(UiCommand::DeleteEntity(selected.id));
                    }
                }
            } else {
                if icons::button(
                    ui,
                    Icon::Stop,
                    &format!("Stop   {}", state.preferences.binding("Shift+F5")),
                    false,
                    RED,
                ) {
                    commands.push(UiCommand::StopPlay);
                }
                ui.colored_label(TEAL, format!("Playing   {}", state.scene));
            }
            if state.debug_enabled {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .selectable_label(
                            *state.active_debug_panel == Some(DebugPanel::Viewport),
                            "View",
                        )
                        .on_hover_text("Viewport   Shift+F3")
                        .clicked()
                    {
                        *state.active_debug_panel =
                            toggle_debug_panel(*state.active_debug_panel, DebugPanel::Viewport);
                    }
                    {
                        let (icon, label, panel) =
                            (Icon::Chart, "Profiler   Shift+F2", DebugPanel::Profiler);
                        if icons::button(
                            ui,
                            icon,
                            &state.preferences.hint(label),
                            *state.active_debug_panel == Some(panel),
                            TEXT,
                        ) {
                            *state.active_debug_panel =
                                toggle_debug_panel(*state.active_debug_panel, panel);
                        }
                    }
                });
            }
        });
    });
}
pub fn duplicate(all: &[SceneEntity], root: &SceneEntity, next: u32) -> Vec<SceneEntity> {
    let ids = crate::project::descendants(all, root.id);
    let mut batch = vec![root.clone()];
    batch.extend(
        all.iter()
            .filter(|e| e.id != root.id && ids.contains(&e.id))
            .cloned(),
    );
    let map: HashMap<_, _> = batch
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id, next + i as u32))
        .collect();
    for e in &mut batch {
        e.id = map[&e.id];
        for p in e.scripts.iter_mut().flat_map(|s| &mut s.properties) {
            if p.property_type == "entity"
                && let Some(id) = p.value.as_u64().and_then(|id| map.get(&(id as u32)))
            {
                p.value = serde_json::json!(id);
            }
        }
        e.camera.active = false;
        if let Some(p) = e.components.parent {
            e.components.parent = map
                .get(&p)
                .copied()
                .or_else(|| all.iter().any(|e| e.id == p).then_some(p));
        }
    }
    batch
}
fn toggle_debug_panel(active: Option<DebugPanel>, selected: DebugPanel) -> Option<DebugPanel> {
    if active == Some(selected) {
        None
    } else {
        Some(selected)
    }
}

fn show_dockable_title(
    ui: &mut egui::Ui,
    title: &str,
    panel: DockPanel,
    dragging: &mut Option<DockPanel>,
) -> egui::Response {
    theme::title(ui, title);
    let response = ui.add(
        egui::Label::new(
            egui::RichText::new(title)
                .font(egui::FontId::new(
                    16.,
                    egui::FontFamily::Name("Outfit".into()),
                ))
                .strong()
                .color(Color32::WHITE),
        )
        .sense(egui::Sense::click_and_drag()),
    );
    if response.drag_started() {
        *dragging = Some(panel);
    }
    response.on_hover_text("Drag to dock this panel")
}

fn add_construct_menu(
    ui: &mut egui::Ui,
    next_entity_id: u32,
    selected_id: &mut Option<u32>,
    entities: &[SceneEntity],
    commands: &mut Vec<UiCommand>,
) {
    let constructs = [
        "Animator",
        "Skeleton",
        "Bone",
        "Group",
        "Canvas",
        "BillboardCanvas",
        "Decal",
        "BezierCurve",
        "CircularCurve",
        "PolylineCurve",
        "Folder",
        "InputBinding",
        "AudioSource",
        "Terrain",
        "ParticleSystem",
        "Point Light",
        "Spot Light",
        "Directional Light",
        "Rigid Body",
        "Capsule Collider",
        "Dynamic",
        "Box Collider",
        "Sphere Collider",
    ];
    let Some(name) = crate::palette::show(
        ui,
        "Constructs",
        constructs.into_iter().chain([
            "Cube", "Plane", "Sphere", "Cylinder", "Torus", "Camera", "Empty",
        ]),
    ) else {
        return;
    };
    if name == "Animator" {
        let bones = selected_id
            .map(|id| crate::rig::bones(entities, id))
            .unwrap_or_default();
        if let Some(b) = bones
            .iter()
            .find(|b| Some(b.id) == *selected_id)
            .or_else(|| bones.first())
        {
            let mut bone = (*b).clone();
            bone.components.animation.get_or_insert_default();
            *selected_id = Some(bone.id);
            commands.push(UiCommand::UpdateEntity(bone));
            commands.push(UiCommand::OpenRig);
        } else {
            commands.push(UiCommand::Status(
                "Animator requires a skeleton with bones".into(),
            ));
        }
        return;
    }
    if constructs.contains(&name) {
        let mut e = new_entity(
            next_entity_id,
            name,
            (name == "Decal").then_some("plane"),
            false,
        );
        match name {
            "BillboardCanvas" => {
                e.components.billboard = true;
                e.components.canvas = Some(crate::canvas::Canvas {
                    width: 200.,
                    height: 60.,
                    children: vec![],
                });
            }
            "Point Light" | "Spot Light" | "Directional Light" => {
                e.components.light = Some(crate::project::Light {
                    kind: name.trim_end_matches(" Light").into(),
                    ..Default::default()
                });
                e.transform.position = [0., 3., -2.];
                e.transform.rotation[0] = 0.85;
            }
            "Decal" => e.components.decal = true,
            "Folder" => e.components.folder = true,
            "InputBinding" => e.components.input_binding = Some(Default::default()),
            "AudioSource" => e.components.audio = Some(Default::default()),
            "Terrain" => e.components.terrain = Some(Default::default()),
            "ParticleSystem" => e.components.particles = Some(Default::default()),
            "CircularCurve" => {
                e.components.curve = Some(crate::project::BezierCurve {
                    kind: crate::project::CurveKind::Circle,
                    points: [[0.; 3], [2., 0., 0.], [0., 0., 2.], [0.; 3]],
                    ..Default::default()
                })
            }
            "PolylineCurve" => {
                e.components.curve = Some(crate::project::BezierCurve {
                    kind: crate::project::CurveKind::Polyline,
                    ..Default::default()
                })
            }
            "BezierCurve" => e.components.curve = Some(Default::default()),
            "Skeleton" => e.components.skeleton = true,
            "Bone" => e.components.bone = true,
            "Group" => e.components.group = true,
            "Canvas" => e.components.canvas = Some(Default::default()),
            _ => {
                e.components.body = Some(crate::project::Body {
                    mode: if name == "Rigid Body" {
                        "Dynamic"
                    } else {
                        "Static"
                    }
                    .into(),
                    contour: name == "Dynamic",
                    shape: if name == "Capsule Collider" {
                        "Capsule"
                    } else if name == "Sphere Collider" {
                        "Sphere"
                    } else {
                        "Box"
                    }
                    .into(),
                    ..Default::default()
                })
            }
        }
        commands.push(UiCommand::AddEntity(e));
    } else {
        let mesh = name.to_lowercase();
        commands.push(UiCommand::AddEntity(new_entity(
            next_entity_id,
            name,
            (!matches!(name, "Camera" | "Empty")).then_some(mesh.as_str()),
            name == "Camera",
        )));
    }
    if let Some(parent) = entities.iter().find(|e| Some(e.id) == *selected_id)
        && let Some(UiCommand::AddEntity(child)) = commands.last_mut()
    {
        child.components.parent = Some(parent.id);
        child.transform.position = parent.transform.position;
    }
    *selected_id = Some(next_entity_id);
}

fn show_docking_targets(context: &EguiContext, panels: PanelRects, layout: &mut DockLayout) {
    let Some(dragged_panel) = layout.dragging else {
        return;
    };
    let (pointer, released) = context.input(|input| {
        (
            input.pointer.interact_pos(),
            input.pointer.button_released(egui::PointerButton::Primary),
        )
    });
    let center = panels.viewport.center();
    let targets = [
        (
            DockSlot::Top,
            Rect::from_center_size(
                Pos2::new(center.x, panels.viewport.top() + 24.0),
                Vec2::new(68.0, 34.0),
            ),
        ),
        (
            DockSlot::Right,
            Rect::from_center_size(
                Pos2::new(panels.viewport.right() - 34.0, center.y),
                Vec2::new(68.0, 34.0),
            ),
        ),
        (
            DockSlot::Bottom,
            Rect::from_center_size(
                Pos2::new(center.x, panels.viewport.bottom() - 24.0),
                Vec2::new(68.0, 34.0),
            ),
        ),
        (
            DockSlot::Left,
            Rect::from_center_size(
                Pos2::new(panels.viewport.left() + 34.0, center.y),
                Vec2::new(68.0, 34.0),
            ),
        ),
    ];
    let painter = context.layer_painter(egui::LayerId::new(
        Order::Foreground,
        Id::unique("dock-drop-targets"),
    ));
    for (slot, rect) in targets {
        let hovered = pointer.is_some_and(|position| rect.contains(position));
        painter.rect_filled(
            rect,
            5.0,
            if hovered {
                Color32::from_rgba_unmultiplied(77, 154, 224, 225)
            } else {
                Color32::from_rgba_unmultiplied(43, 62, 82, 205)
            },
        );
        painter.rect_stroke(
            rect,
            5.0,
            egui::Stroke::new(1.0, Color32::from_rgb(150, 195, 235)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            match slot {
                DockSlot::Left => "Left",
                DockSlot::Right => "Right",
                DockSlot::Top => "Top",
                DockSlot::Bottom => "Bottom",
            },
            egui::FontId::proportional(12.0),
            Color32::WHITE,
        );
    }
    if released {
        if let Some((slot, _)) = targets
            .into_iter()
            .find(|(_, rect)| pointer.is_some_and(|position| rect.contains(position)))
        {
            *dock_slot_mut(layout, dragged_panel) = slot;
        }
        layout.dragging = None;
    }
}

fn dock_slot_mut(layout: &mut DockLayout, panel: DockPanel) -> &mut DockSlot {
    match panel {
        DockPanel::Explorer => &mut layout.explorer,
        DockPanel::Inspector => &mut layout.inspector,
        DockPanel::Console => &mut layout.console,
        DockPanel::Assets => &mut layout.assets,
    }
}

fn show_profiler_graph(ui: &mut egui::Ui, history: &VecDeque<f64>) {
    ui.small("Frame time history (ms)");
    let graph_size = Vec2::new(ui.available_width().max(120.0), 92.0);
    let (rect, _) = ui.allocate_exact_size(graph_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, Color32::from_rgb(20, 24, 30));
    let maximum = history
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .fold(16.7_f64, f64::max)
        .max(1.0);
    for division in 1..4 {
        let y = rect.top() + rect.height() * division as f32 / 4.0;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            egui::Stroke::new(1.0, Color32::from_rgb(47, 55, 66)),
        );
    }
    if history.len() < 2 {
        return;
    }
    let points = history
        .iter()
        .enumerate()
        .map(|(index, frame_ms)| {
            let x = rect.left() + rect.width() * index as f32 / (history.len() - 1) as f32;
            let normalized = (*frame_ms / maximum).clamp(0.0, 1.0) as f32;
            Pos2::new(
                rect.left() + (x - rect.left()),
                rect.bottom() - normalized * rect.height(),
            )
        })
        .collect::<Vec<_>>();
    for segment in points.windows(2) {
        painter.line_segment(
            [segment[0], segment[1]],
            egui::Stroke::new(2.0, Color32::from_rgb(100, 195, 255)),
        );
    }
}

pub(crate) fn vscode_file_url(path: &str, line: u32, column: u32) -> String {
    let normalized = path.replace('\\', "/");
    let encoded = normalized
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b':' | b'.' | b'_' | b'-') {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect::<String>();
    format!("vscode://file/{encoded}:{line}:{column}")
}

fn show_console(
    context: &EguiContext,
    rect: Rect,
    mode: EngineMode,
    console_lines: &[ConsoleEntry],
    console_input: &mut String,
    dragging: &mut Option<DockPanel>,
    commands: &mut Vec<UiCommand>,
) {
    panel_area(context, "runtime-console", rect, theme::PANEL, |ui| {
        ui.horizontal(|ui| {
            show_dockable_title(ui, "Console", DockPanel::Console, dragging);
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .max_height((rect.height() - 72.0).max(40.0))
            .show(ui, |ui| {
                if console_lines.is_empty() {
                    ui.monospace(if mode == EngineMode::Playing {
                        "No runtime output yet."
                    } else {
                        "Start Play to view runtime output."
                    });
                } else {
                    for entry in console_lines {
                        let color = match entry.severity {
                            ConsoleSeverity::Info => Color32::LIGHT_GRAY,
                            ConsoleSeverity::Warning => Color32::YELLOW,
                            ConsoleSeverity::Error => Color32::LIGHT_RED,
                        };
                        let message = if ui.ctx().data(|d| {
                            d.get_temp::<bool>(egui::Id::unique("timestamps"))
                                .unwrap_or(true)
                        }) {
                            format!("[{}] {}", entry.timestamp, entry.message)
                        } else {
                            entry.message.clone()
                        };
                        if let Some(details) = &entry.details {
                            let response = ui.colored_label(color, &message);
                            response.on_hover_text(details);
                        } else {
                            ui.colored_label(color, &message);
                        }
                        if let (Some(source), Some(line)) = (&entry.source, entry.line) {
                            ui.horizontal(|ui| {
                                ui.add_space(12.0);
                                let location = format!("{source}:{line}");
                                let url = vscode_file_url(source, line, entry.column.unwrap_or(1));
                                ui.hyperlink_to(location, url);
                            });
                        }
                    }
                }
            });
        ui.horizontal(|ui| {
            let input_width = (ui.available_width() - 48.0).max(80.0);
            let response = ui.add_enabled(
                mode == EngineMode::Playing,
                egui::TextEdit::singleline(console_input)
                    .desired_width(input_width)
                    .hint_text("Enter JavaScript..."),
            );
            let submit = ui.button("Run").clicked()
                || (response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)));
            if submit && mode == EngineMode::Playing {
                commands.push(UiCommand::ExecuteConsole(console_input.clone()));
                console_input.clear();
            }
        });
    });
}

fn show_debug_panel(
    context: &EguiContext,
    rect: Rect,
    panel: DebugPanel,
    active_panel: &mut Option<DebugPanel>,
    viewport_debug: &mut ViewportDebugSettings,
    profiler: ProfilerSnapshot,
    (profiler_history, runtime): (&VecDeque<f64>, &RuntimeDebugState),
) {
    panel_area(context, "runtime-debug-panel", rect, theme::PANEL, |ui| {
        ui.horizontal(|ui| {
            ui.heading(match panel {
                DebugPanel::Profiler => "Profiler",
                DebugPanel::Viewport => "View",
            });
            if ui.small_button("Close").clicked() {
                *active_panel = None;
            }
        });
        ui.separator();
        match panel {
            DebugPanel::Profiler => {
                let key = ui.scope_id().with("resources");
                let mut detail = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut detail, false, "Frame");
                    ui.selectable_value(&mut detail, true, "Resources");
                });
                ui.data_mut(|d| d.insert_temp(key, detail));
                if detail {
                    let resources = &runtime.resources;
                    let [used, capacity, allocated] = runtime.heap.map(|n| n as f64 / 1048576.);
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(TEAL, format!("V8 heap {used:.2} / {capacity:.2} MiB"));
                        ui.label(format!("Scene buffers {allocated:.2} MiB"));
                    });
                    ui.weak("Native CPU · last frame");
                    ui.horizontal_wrapped(|ui| {
                        for (label, ms) in [
                            ("Interface", profiler.ui_ms),
                            ("Scripts", profiler.script_update_ms),
                            ("Snapshot", profiler.scene_snapshot_ms),
                            ("Materials", profiler.material_ms),
                            ("Render + present", profiler.render_ms),
                        ] {
                            ui.monospace(format!("{label} {ms:.3} ms   "));
                        }
                    });
                    ui.separator();
                    ui.weak("Calls · inclusive milliseconds · script methods and object snapshots");
                    egui::ScrollArea::both().show_rows(ui, 18., resources.len(), |ui, range| {
                        for (label, count, total) in &resources[range] {
                            ui.monospace(format!("{count:6}  {total:8.3} ms   {label}"));
                        }
                    });
                    return;
                }
                let fps = if profiler.frame_ms > 0.0 {
                    1000.0 / profiler.frame_ms
                } else {
                    0.0
                };
                let mut sorted = profiler_history.iter().copied().collect::<Vec<_>>();
                sorted.sort_by(f64::total_cmp);
                let at = |n: usize| {
                    sorted
                        .get(sorted.len().saturating_sub(1) * n / 100)
                        .copied()
                        .unwrap_or_default()
                };
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(TEAL, format!("{fps:.0} fps    {:.2} ms", profiler.frame_ms));
                    ui.colored_label(GOLD, format!("p95 {:.2}    peak {:.2} ms", at(95), at(100)));
                    ui.label(format!(
                        "{} entities   {} meshes   {} draws   {} particle slots",
                        profiler.entities,
                        profiler.renderable_entities,
                        profiler.mesh_draws,
                        profiler.particle_slots
                    ));
                });
                ui.horizontal_wrapped(|ui| {
                    for (name, value, color) in [
                        ("UI", profiler.ui_ms, BLUE),
                        ("Script", profiler.script_update_ms, VIOLET),
                        ("Snapshot", profiler.scene_snapshot_ms, TEAL),
                        ("Materials", profiler.material_ms, GOLD),
                        ("Render + present", profiler.render_ms, RED),
                    ] {
                        ui.colored_label(color, format!("{name} {value:.2} ms"));
                    }
                });
                show_profiler_graph(ui, profiler_history);
            }
            DebugPanel::Viewport => {
                ui.checkbox(&mut viewport_debug.show_wireframe, "Wireframe");
                ui.checkbox(&mut viewport_debug.show_normals, "Show normals");
                ui.checkbox(&mut viewport_debug.show_colliders, "Colliders")
                    .on_hover_text("Outline active physics shapes");
                ui.separator();
                ui.strong("Editor guides");
                ui.checkbox(&mut viewport_debug.scene_bones, "Bones outside animation");
                for (hide, name) in [
                    (&mut viewport_debug.hide_curves, "Bézier curves"),
                    (&mut viewport_debug.hide_bones, "Animation bones"),
                    (&mut viewport_debug.hide_lights, "Lights"),
                    (&mut viewport_debug.hide_cameras, "Cameras"),
                ] {
                    let mut visible = !*hide;
                    if ui.checkbox(&mut visible, name).changed() {
                        *hide = !visible;
                    }
                }
            }
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Boolean(crate::csg::Operation),
    Group,
    Ungroup,
    Focus,
    Rename,
    Copy,
    Paste,
    Duplicate,
    Prefab,
    Visibility,
    Delete,
    Import,
    Reset,
}

struct ExplorerState<'a> {
    rig_root: Option<u32>,
    multiple: &'a mut HashSet<u32>,
    assets: &'a mut AssetEditor,
    catalog: &'a Catalog,
    selected_id: &'a mut Option<u32>,
    focus_requested: &'a mut bool,
    filter: &'a mut String,
}

pub(crate) fn hierarchy(all: &[SceneEntity]) -> Vec<(&SceneEntity, usize)> {
    let mut children: HashMap<Option<u32>, Vec<&SceneEntity>> = HashMap::new();
    for e in all {
        children.entry(e.components.parent).or_default().push(e);
    }
    let mut result = vec![];
    let mut stack = children
        .remove(&None)
        .unwrap_or_default()
        .into_iter()
        .rev()
        .map(|e| (e, 0))
        .collect::<Vec<_>>();
    while let Some((e, depth)) = stack.pop() {
        result.push((e, depth));
        stack.extend(
            children
                .remove(&Some(e.id))
                .unwrap_or_default()
                .into_iter()
                .rev()
                .map(|e| (e, depth + 1)),
        );
    }
    result
}
fn show_explorer(
    context: &EguiContext,
    rect: Rect,
    entities: &[SceneEntity],
    state: ExplorerState<'_>,
    dragging: &mut Option<DockPanel>,
    commands: &mut Vec<UiCommand>,
) {
    panel_area(context, "scene-explorer", rect, theme::PANEL, |ui| {
        ui.horizontal(|ui| {
            show_dockable_title(ui, "Explorer", DockPanel::Explorer, dragging);
            if state.rig_root.is_some() {
                ui.colored_label(TEAL, "Rig");
            } else {
                ui.colored_label(TEAL, format!("{}", entities.len()));
            }
            if state.multiple.len() > 1 {
                ui.small(format!("{} selected", state.multiple.len()));
            }
        });
        ui.separator();
        ui.add(
            egui::TextEdit::singleline(state.filter)
                .hint_text("Filter objects...")
                .desired_width(f32::INFINITY),
        );
        if let Some(source) = egui::DragAndDrop::payload::<u32>(ui.ctx())
            && entities
                .iter()
                .any(|e| e.id == *source && e.components.parent.is_some())
        {
            let zone = ui.add_sized(
                [ui.available_width(), 25.],
                egui::Button::new("Drop at scene root"),
            );
            if let Some(id) = zone.dnd_release_payload::<u32>()
                && let Some(mut item) = entities
                    .iter()
                    .find(|e| e.id == *id && e.components.parent.is_some())
                    .cloned()
            {
                item.components.parent = None;
                commands.push(UiCommand::UpdateEntity(item));
            }
        }
        let query = state.filter.trim().to_lowercase();
        let mut rows = hierarchy(entities);
        if let Some(root) = state.rig_root {
            let depth = rows.iter().find(|(e, _)| e.id == root).map_or(0, |r| r.1);
            rows.retain(|(e, _)| {
                e.id == root
                    || (e.components.bone && crate::rig::skeleton(entities, e.id) == Some(root))
            });
            for (_, d) in &mut rows {
                *d = d.saturating_sub(depth);
            }
        }
        if !query.is_empty() {
            rows.retain(|(e, _)| e.name.to_lowercase().contains(&query));
        }
        if rows.is_empty() {
            ui.weak(if entities.is_empty() {
                "No objects yet. Right-click Explorer to add one."
            } else {
                "No matches"
            });
            return;
        }
        let height = ui.spacing().interact_size.y.max(19.);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, height, rows.len(), |ui, range| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                for &(entity, depth) in &rows[range] {
                    ui.push_id(entity.id, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(height);
                            ui.set_min_width(ui.available_width());
                            let p = ui.cursor().min;
                            for level in 0..depth {
                                let x = p.x + 5. + level as f32 * 13.;
                                ui.painter().vline(
                                    x,
                                    (p.y - 3.)..=(p.y + 21.),
                                    (1., egui::Color32::from_gray(74)),
                                );
                                if level + 1 == depth {
                                    ui.painter().hline(
                                        x..=x + 8.,
                                        p.y + 9.,
                                        (1., egui::Color32::from_gray(74)),
                                    );
                                }
                            }
                            ui.add_space(depth as f32 * 13.);
                            let eye = ui
                                .allocate_response(Vec2::splat(18.), egui::Sense::click())
                                .on_hover_text("Hide / show subtree   H");
                            let center = eye.rect.center();
                            let stroke = egui::Stroke::new(
                                1.3,
                                if eye.hovered() { BLUE } else { Color32::GRAY },
                            );
                            ui.painter().add(egui::epaint::EllipseShape::stroke(
                                center,
                                Vec2::new(7., 4.5),
                                stroke,
                            ));
                            if entity.enabled {
                                ui.painter().circle_filled(center, 2., stroke.color);
                            } else {
                                ui.painter().line_segment(
                                    [center - Vec2::new(6., -6.), center + Vec2::new(6., -6.)],
                                    stroke,
                                );
                            }
                            if eye.clicked() {
                                let mut updated = entity.clone();
                                updated.enabled = !updated.enabled;
                                commands.push(UiCommand::UpdateEntity(updated));
                            }
                            let (icon, color) = if entity.components.skeleton {
                                (Icon::Skeleton, GOLD)
                            } else if entity.components.bone {
                                (Icon::Bone, GOLD)
                            } else if entity.components.animation.is_some() {
                                (Icon::Animation, TEAL)
                            } else if entity.components.canvas.is_some() {
                                (Icon::Canvas, VIOLET)
                            } else if entity.components.folder {
                                (Icon::Folder, GOLD)
                            } else if entity.components.group {
                                (Icon::Group, GOLD)
                            } else if entity.components.terrain.is_some() {
                                (Icon::Terrain, TEAL)
                            } else if entity.components.decal {
                                (Icon::Image, VIOLET)
                            } else if entity.components.curve.is_some() {
                                (Icon::Curve, GOLD)
                            } else if entity.components.audio.is_some() {
                                (Icon::Audio, TEAL)
                            } else if entity.components.input_binding.is_some() {
                                (Icon::Keyboard, BLUE)
                            } else if entity.components.particles.is_some() {
                                (Icon::Particles, VIOLET)
                            } else if entity.components.light.is_some() {
                                (Icon::Sun, GOLD)
                            } else if entity.components.body.is_some() {
                                (Icon::Body, TEAL)
                            } else if entity.is_camera {
                                (Icon::Camera, RED)
                            } else if entity.mesh_kind.is_some() {
                                (Icon::Cube, BLUE)
                            } else {
                                (Icon::Empty, TEXT)
                            };
                            icons::mark(ui, icon, color);
                            let response = ui.add(
                                egui::Button::selectable(
                                    *state.selected_id == Some(entity.id)
                                        || state.multiple.contains(&entity.id),
                                    &entity.name,
                                )
                                .sense(egui::Sense::click_and_drag()),
                            );
                            response.dnd_set_drag_payload(entity.id);
                            if response.dnd_hover_payload::<u32>().is_some()
                                && let Some(child) = response.dnd_release_payload::<u32>()
                                && !crate::project::descendants(entities, *child)
                                    .contains(&entity.id)
                                && let Some(mut updated) =
                                    entities.iter().find(|e| e.id == *child).cloned()
                            {
                                updated.components.parent = Some(entity.id);
                                commands.push(UiCommand::UpdateEntity(updated));
                            }
                            let pick = Id::unique("pick-parent");
                            if let Some(source) = ui.data(|d| d.get_temp::<u32>(pick))
                                && Some(source) == *state.selected_id
                                && response.clicked()
                            {
                                if !crate::project::descendants(entities, source)
                                    .contains(&entity.id)
                                    && let Some(mut updated) =
                                        entities.iter().find(|e| e.id == source).cloned()
                                {
                                    updated.components.parent = Some(entity.id);
                                    commands.push(UiCommand::UpdateEntity(updated));
                                    ui.data_mut(|d| d.remove::<u32>(pick));
                                } else {
                                    commands.push(UiCommand::Status(
                                        "A parent cannot be inside its own subtree".into(),
                                    ));
                                }
                            } else if response.clicked() || response.secondary_clicked() {
                                if response.secondary_clicked()
                                    && state.multiple.contains(&entity.id)
                                {
                                    *state.selected_id = Some(entity.id);
                                } else {
                                    editing::choose(
                                        Some(entity.id),
                                        state.selected_id,
                                        state.multiple,
                                        ui.input(|i| i.modifiers.shift || i.modifiers.command),
                                    );
                                }
                            }
                            if (entity.mesh_kind.is_some() || entity.components.terrain.is_some())
                                && let Some(drop) = response.dnd_release_payload::<AssetDrop>()
                                && (entity.components.terrain.is_none() || drop.0 == Kind::Material)
                            {
                                *state.selected_id = Some(entity.id);
                                state.assets.apply_drop(
                                    &drop,
                                    Some(entity),
                                    state.catalog,
                                    commands,
                                );
                            }
                            if response.double_clicked() {
                                if entity.components.canvas.is_some() {
                                    state.assets.open_canvas = Some(entity.id);
                                } else {
                                    *state.focus_requested = true;
                                }
                            }
                        });
                    });
                }
            });
    });
}

struct InspectorState<'a> {
    status: &'a str,
    assets: &'a mut AssetEditor,
    rename: &'a mut bool,
    catalog: &'a Catalog,
    entities: &'a [SceneEntity],
    selected_id: Option<u32>,
    mode: EngineMode,
    script_catalog: &'a [SceneScript],
    dragging: &'a mut Option<DockPanel>,
    commands: &'a mut Vec<UiCommand>,
}

fn show_inspector(context: &EguiContext, rect: Rect, state: InspectorState<'_>) {
    let InspectorState {
        status,
        assets,
        rename,
        catalog,
        entities,
        selected_id,
        mode,
        script_catalog,
        dragging,
        commands,
    } = state;
    panel_area(context, "entity-inspector", rect, theme::PANEL, |ui| {
        ui.horizontal(|ui| {
            show_dockable_title(
                ui,
                if assets.terrain_open && mode == EngineMode::Editor {
                    "Terrain"
                } else if assets.material_open {
                    "Material Editor"
                } else if assets.lighting_open {
                    "Lighting"
                } else {
                    "Inspector"
                },
                DockPanel::Inspector,
                dragging,
            );
        });
        ui.separator();
        if assets.terrain_open && mode == EngineMode::Editor {
            egui::ScrollArea::vertical()
                .id_salt("terrain-properties")
                .show(ui, |ui| {
                    let terrain = entities
                        .iter()
                        .find(|e| Some(e.id) == selected_id && e.components.terrain.is_some());
                    assets.terrain_general(ui, terrain.is_none());
                    ui.separator();
                    let Some(mut entity) = terrain.cloned() else {
                        ui.weak("Select a terrain");
                        for e in entities.iter().filter(|e| e.components.terrain.is_some()) {
                            if ui.button(&e.name).clicked() {
                                commands.push(UiCommand::SelectTerrain(e.id));
                            }
                        }
                        return;
                    };
                    if entity
                        .components
                        .terrain
                        .as_mut()
                        .unwrap()
                        .editor(ui, entity.id, catalog)
                    {
                        commands.push(UiCommand::UpdateEntity(entity));
                    }
                });
            return;
        }
        if assets.lighting_open || assets.material_open {
            assets.scene_panel(ui, catalog, status, commands);
            return;
        }
        let Some(entity) = entities
            .iter()
            .find(|entity| Some(entity.id) == selected_id)
        else {
            ui.label("Select an entity to inspect it.");
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut updated = entity.clone();
            let mut changed = false;
            ui.add_enabled_ui(mode == EngineMode::Editor, |ui| {
                let name = ui.text_edit_singleline(&mut updated.name);
                if std::mem::take(rename) {
                    name.request_focus();
                }
                if name.has_focus() {
                    ui.painter().rect_stroke(
                        name.rect.expand(1.),
                        4.,
                        (1.5, TEAL),
                        egui::StrokeKind::Outside,
                    );
                    ui.colored_label(TEAL, "Editing name");
                }
                changed |= name.changed();
            });
            ui.colored_label(
                TEAL,
                if entity.components.skeleton {
                    "Skeleton"
                } else if entity.components.bone {
                    "Bone"
                } else if entity.components.group && entity.components.animation.is_some() {
                    "Animator"
                } else if entity.components.folder {
                    "Folder"
                } else if entity.components.audio.is_some() {
                    "AudioSource"
                } else if entity.components.input_binding.is_some() {
                    "InputBinding"
                } else if entity.components.terrain.is_some() {
                    "Terrain"
                } else if entity.components.billboard {
                    "BillboardCanvas"
                } else if entity.components.decal {
                    "Decal"
                } else if let Some(curve) = &entity.components.curve {
                    match curve.kind {
                        crate::project::CurveKind::Circle => "CircularCurve",
                        crate::project::CurveKind::Polyline => "PolylineCurve",
                        _ => "BezierCurve",
                    }
                } else if entity.components.group {
                    "Group"
                } else if entity.components.canvas.is_some() {
                    "Canvas"
                } else if entity.components.particles.is_some() {
                    "ParticleSystem"
                } else if entity.components.light.is_some() {
                    "Light"
                } else if entity.components.body.is_some() {
                    if entity.components.body.as_ref().is_some_and(|b| b.contour) {
                        "Dynamic"
                    } else {
                        "RigidBody"
                    }
                } else if entity.is_camera {
                    "Camera"
                } else {
                    entity
                        .mesh_kind
                        .as_deref()
                        .map_or("Empty construct", |kind| {
                            if kind.starts_with("asset:") {
                                "Imported mesh"
                            } else {
                                "Mesh"
                            }
                        })
                },
            );
            ui.separator();

            ui.add_enabled_ui(mode == EngineMode::Editor, |ui| {
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(&mut updated.enabled, "Enabled").changed();
                    changed |= ui
                        .checkbox(&mut updated.components.queryable.0, "Queryable")
                        .on_hover_text("Include in searches and physics queries")
                        .changed();
                });
                changed |= crate::ui_assets::properties(ui, &mut updated, catalog);
                changed |= ui
                    .checkbox(&mut updated.components.persistent, "Persistent")
                    .on_hover_text("Keep subtree when switching scenes during Play")
                    .changed();
                if updated.components.canvas.is_some() && ui.button("Edit canvas").clicked() {
                    assets.open_canvas = Some(entity.id);
                }
                if let Some(curve) = &mut updated.components.curve {
                    ui.label("Parameter range");
                    let mut range = curve.range;
                    ui.horizontal(|ui| {
                        for v in &mut range {
                            ui.add(egui::DragValue::new(v).speed(0.01));
                        }
                    });
                    if range[0] < range[1] && range != curve.range {
                        curve.range = range;
                        changed = true;
                    }
                    let count = if curve.kind == crate::project::CurveKind::Circle {
                        ui.weak("Center and two axis endpoints");
                        3
                    } else {
                        4
                    };
                    for (i, p) in curve.points[..count].iter_mut().enumerate() {
                        ui.label(format!("Point {}", i + 1));
                        changed |= edit_vector3(ui, format!("curve{i}"), p);
                    }
                }
                if !updated.components.folder
                    && (updated.components.canvas.is_none() || updated.components.billboard)
                {
                    ui.separator();
                    ui.colored_label(TEAL, "Position");
                    changed |= edit_vector3(ui, "position", &mut updated.transform.position);
                    ui.colored_label(VIOLET, "Rotation   ·   °");
                    let mut deg = updated.transform.rotation.map(f32::to_degrees);
                    if edit_vector3(ui, "rotation", &mut deg) {
                        updated.transform.rotation = deg.map(f32::to_radians);
                        changed = true;
                    }
                    ui.colored_label(GOLD, "Scale");
                    changed |= edit_vector3(ui, "scale", &mut updated.transform.scale);
                    if let Some(b) = updated.components.body.as_mut() {
                        changed |= body_editor(ui, b);
                    }
                }
                let parent = updated.components.parent;
                let picker = Id::unique("pick-parent");
                let picking = ui.data(|d| d.get_temp::<u32>(picker)) == Some(entity.id);
                ui.horizontal(|ui| {
                    ui.colored_label(BLUE, "Parent");
                    let label = if picking {
                        "Pick in Explorer…"
                    } else {
                        entities
                            .iter()
                            .find(|e| Some(e.id) == parent)
                            .map_or("Root", |e| &e.name)
                    };
                    if ui
                        .add(egui::Button::selectable(picking, label).truncate())
                        .on_hover_text("Click a parent in Explorer · Esc cancels")
                        .clicked()
                    {
                        ui.data_mut(|d| {
                            if picking {
                                d.remove::<u32>(picker)
                            } else {
                                d.insert_temp(picker, entity.id);
                            }
                        });
                    }
                    if parent.is_some()
                        && ui.small_button("×").on_hover_text("Move to root").clicked()
                    {
                        updated.components.parent = None;
                        changed = true;
                        ui.data_mut(|d| d.remove::<u32>(picker));
                    }
                });
            });
            ui.separator();
            ui.colored_label(TEAL, "Scripts");
            ui.add_enabled_ui(mode == EngineMode::Editor, |ui| {
                let mut selected_script = None;
                crate::palette::menu(ui, "Add script…", |ui| {
                    let choices = script_catalog
                        .iter()
                        .filter(|definition| {
                            !updated.scripts.iter().any(|s| s.name == definition.name)
                        })
                        .map(|d| d.name.as_str());
                    if let Some(name) = crate::palette::show(ui, "Scripts", choices) {
                        selected_script = script_catalog.iter().find(|d| d.name == name).cloned();
                    }
                })
                .on_hover_text("Attach a registered class to this construct");
                if let Some(script) = selected_script {
                    updated.scripts.push(script);
                    changed = true;
                }
                if script_catalog.is_empty() {
                    ui.small("No @Script classes found in the game script.");
                }
            });
            let mut detach_script = None;
            for script in &mut updated.scripts {
                ui.horizontal(|ui| {
                    ui.collapsing(&script.name, |ui| {
                        if script.properties.is_empty() {
                            ui.small("This script has no editable properties.");
                        }
                        let mut groups = Vec::<(Option<String>, Vec<&mut SceneProperty>)>::new();
                        for p in &mut script.properties {
                            let group = p.options["group"].as_str().map(str::to_owned);
                            if let Some((_, properties)) =
                                groups.iter_mut().find(|(g, _)| *g == group)
                            {
                                properties.push(p);
                            } else {
                                groups.push((group, vec![p]));
                            }
                        }
                        for (group, mut properties) in groups {
                            let mut edit = |ui: &mut egui::Ui| {
                                for property in &mut properties {
                                    let response = ui.push_id(property.name.clone(), |ui| {
                                        edit_script_property(ui, property, entities, catalog)
                                    });
                                    changed |= response.inner;
                                    if let Some(tip) = property.options["tooltip"].as_str() {
                                        response.response.on_hover_text(tip);
                                    }
                                }
                            };
                            if let Some(group) = group {
                                ui.collapsing(group, &mut edit);
                            } else {
                                edit(ui);
                            }
                        }
                    });
                    ui.add_enabled_ui(mode == EngineMode::Editor, |ui| {
                        if ui.small_button("Remove").clicked() {
                            detach_script = Some(script.name.clone());
                        }
                    });
                });
            }
            if let Some(script_name) = detach_script {
                updated.scripts.retain(|script| script.name != script_name);
                changed = true;
            }

            if changed {
                commands.push(UiCommand::UpdateEntity(updated));
            }
        });
    });
}

fn body_editor(ui: &mut egui::Ui, b: &mut crate::project::Body) -> bool {
    let mut changed = false;
    ui.collapsing(
        if b.contour {
            "Dynamic surface"
        } else {
            "Rigid body"
        },
        |ui| {
            if b.contour {
                ui.label("Uses triangle contacts from child meshes.")
                    .on_hover_text("Drag a mesh onto this construct in Explorer.");
            }
            for (label, field, choices) in [
                ("Mode", &mut b.mode, &["Static", "Dynamic", "Kinematic"][..]),
                ("Collider", &mut b.shape, &["Box", "Sphere", "Capsule"][..]),
            ] {
                if label == "Collider" && b.contour {
                    continue;
                }
                egui::ComboBox::from_label(label)
                    .selected_text(field.as_str())
                    .show_ui(ui, |ui| {
                        for &name in choices {
                            changed |= ui.selectable_value(field, name.into(), name).changed();
                        }
                    });
            }
            changed |= ui.checkbox(&mut b.sensor, "Sensor").changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut b.layer)
                        .prefix("Collision layer  ")
                        .range(0..=31),
                )
                .on_hover_text("Layer index from 0 to 31")
                .changed();
            changed |= ui
                .add(egui::DragValue::new(&mut b.collides_with).prefix("Mask  "))
                .on_hover_text("One bit per collision layer")
                .changed();
            if !b.contour {
                changed |= ui
                    .checkbox(&mut b.continuous, "Continuous")
                    .on_hover_text("Sweep fast bodies before resolving contacts")
                    .changed();
                ui.label("Size");
                changed |= edit_vector3(ui, "size", &mut b.size);
                b.size = b.size.map(|v| v.max(0.001));
            }
            ui.label("Velocity");
            changed |= edit_vector3(ui, "velocity", &mut b.velocity);
            ui.colored_label(VIOLET, "Angular velocity · °/s");
            let mut deg = b.angular_velocity.map(f32::to_degrees);
            if edit_vector3(ui, "angular", &mut deg) {
                b.angular_velocity = deg.map(f32::to_radians);
                changed = true;
            }
            for (name, mask) in [
                ("Lock position", &mut b.lock_position),
                ("Lock rotation", &mut b.lock_rotation),
            ] {
                ui.horizontal(|ui| {
                    ui.label(name);
                    for (axis, locked) in ["X", "Y", "Z"].into_iter().zip(mask) {
                        changed |= ui.checkbox(locked, axis).changed();
                    }
                });
            }
            for (label, v, min, max) in [
                ("Mass", &mut b.mass, 0.001, 1e6),
                ("Gravity", &mut b.gravity, -100., 100.),
                ("Bounce", &mut b.bounce, 0., 1.),
                ("Friction", &mut b.friction, 0., 1.),
            ] {
                changed |= ui
                    .add(
                        egui::DragValue::new(v)
                            .prefix(format!("{label}  "))
                            .speed(0.02)
                            .range(min..=max),
                    )
                    .changed();
            }
        },
    );
    changed
}
pub fn new_entity(id: u32, name: &str, mesh_kind: Option<&str>, is_camera: bool) -> SceneEntity {
    let mesh_primitive = mesh_kind
        .filter(|kind| matches!(*kind, "cube" | "torus" | "cylinder" | "sphere" | "plane"))
        .map(str::to_owned);
    SceneEntity {
        components: Default::default(),
        id,
        name: name.to_owned(),
        enabled: true,
        mesh_kind: mesh_kind.map(str::to_owned),
        mesh_primitive,
        mesh_data: None,
        appearance: Default::default(),
        camera: Default::default(),
        is_camera,
        scripts: Vec::new(),
        transform: Default::default(),
    }
}

pub fn apply_update(all: &mut [SceneEntity], next: SceneEntity) {
    let Some(idx) = all.iter().position(|e| e.id == next.id) else {
        return;
    };
    let old = all[idx].transform;
    let new = next.transform;
    if old != new && !next.components.folder {
        let ids = crate::project::descendants(all, next.id);
        let ratios: [f32; 3] = std::array::from_fn(|i| {
            if old.scale[i].abs() < 1e-6 {
                1.
            } else {
                new.scale[i] / old.scale[i]
            }
        });
        for e in all
            .iter_mut()
            .filter(|e| ids.contains(&e.id) && e.id != next.id && !e.components.folder)
        {
            let t = &mut e.transform;
            let v = inverse_rotate_euler(
                std::array::from_fn(|i| t.position[i] - old.position[i]),
                old.rotation,
            );
            let r = rotate_euler(std::array::from_fn(|i| v[i] * ratios[i]), new.rotation);
            t.position = std::array::from_fn(|i| new.position[i] + r[i]);
            t.rotation = compose(AXES.map(|axis| {
                rotate_euler(
                    inverse_rotate_euler(rotate_euler(axis, t.rotation), old.rotation),
                    new.rotation,
                )
            }));
            t.scale = std::array::from_fn(|i| t.scale[i] * ratios[i]);
        }
    }
    all[idx] = next;
}
pub(crate) fn viewport_input(context: &EguiContext, pointer: Pos2) -> bool {
    !context.is_pointer_over_egui()
        || context
            .layer_id_at(pointer)
            .is_some_and(|layer| layer.id == Id::unique("transform-gizmo"))
}
fn show_curve(
    ctx: &EguiContext,
    viewport: Rect,
    camera: EngineCamera,
    entity: &SceneEntity,
    curve: &crate::project::BezierCurve,
    editing: bool,
    commands: &mut Vec<UiCommand>,
) {
    let tr = entity.transform;
    let world = curve.points.map(|p| {
        let v = rotate_euler(std::array::from_fn(|i| p[i] * tr.scale[i]), tr.rotation);
        std::array::from_fn::<_, 3, _>(|i| tr.position[i] + v[i])
    });
    let painter = ctx
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(viewport);
    let mut previous = None;
    use crate::project::CurveKind;
    let count = if curve.kind == CurveKind::Circle {
        3
    } else {
        4
    };
    for step in 0..=96 {
        let t = step as f32 / 96.;
        let s = 1. - t;
        let p = std::array::from_fn(|i| {
            if curve.kind == CurveKind::Circle {
                let (sin, cos) = (t * std::f32::consts::TAU).sin_cos();
                let c = world[0][i];
                return c + (world[1][i] - c) * cos + (world[2][i] - c) * sin;
            }
            if curve.kind == CurveKind::Polyline {
                let k = (step / 32).min(2);
                return world[k][i] + (world[k + 1][i] - world[k][i]) * (t * 3. - k as f32);
            }
            s * s * s * world[0][i]
                + 3. * s * s * t * world[1][i]
                + 3. * s * t * t * world[2][i]
                + t * t * t * world[3][i]
        });
        let current = project_to_viewport(p, camera, viewport).map(|p| p.0);
        if let (Some(a), Some(b)) = (previous, current) {
            painter.line_segment([a, b], egui::Stroke::new(2.5, TEAL));
        }
        previous = current;
    }
    if !editing {
        return;
    }
    let handles = world.map(|p| project_to_viewport(p, camera, viewport));
    for pair in handles[..count].windows(2) {
        if let [Some((a, _)), Some((b, _))] = pair {
            painter.line_segment([*a, *b], egui::Stroke::new(1., VIOLET));
        }
    }
    for (index, handle) in handles.into_iter().take(count).enumerate() {
        let Some((center, depth)) = handle else {
            continue;
        };
        if !viewport.contains(center) {
            continue;
        }
        egui::Area::new(Id::unique(("curve", entity.id, index)))
            .order(egui::Order::Foreground)
            .fixed_pos(center - egui::vec2(8., 8.))
            .movable(false)
            .constrain(false)
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::drag());
                ui.painter().circle_filled(
                    rect.center(),
                    6.,
                    if index == 0 || index == 3 {
                        TEAL
                    } else {
                        VIOLET
                    },
                );
                if response.dragged() {
                    let d = response.drag_delta()
                        * (2. * depth * (camera.vertical_fov_radians * 0.5).tan()
                            / viewport.height());
                    let (sy, cy) = camera.yaw.sin_cos();
                    let (sp, cp) = camera.pitch.sin_cos();
                    let local = inverse_rotate_euler(
                        [
                            cy * d.x + sy * sp * d.y,
                            -cp * d.y,
                            -sy * d.x + cy * sp * d.y,
                        ],
                        tr.rotation,
                    );
                    let mut next = entity.clone();
                    let point = &mut next.components.curve.as_mut().unwrap().points[index];
                    for i in 0..3 {
                        if tr.scale[i].abs() > 1e-6 {
                            point[i] += local[i] / tr.scale[i];
                        }
                    }
                    commands.push(UiCommand::UpdateEntity(next));
                }
            });
    }
}

fn show_collider(
    context: &EguiContext,
    viewport: Rect,
    camera: EngineCamera,
    entity: &SceneEntity,
) {
    if let Some(body) = &entity.components.body {
        let painter = context
            .layer_painter(egui::LayerId::background())
            .with_clip_rect(viewport);
        let half: [f32; 3] =
            std::array::from_fn(|i| body.size[i] * entity.transform.scale[i].abs() * 0.5);
        let center = entity.transform.position;
        let draw = |a: Pos2, b: Pos2| {
            painter.line_segment(
                [a, b],
                egui::Stroke::new(1.25, if body.sensor { VIOLET } else { TEAL }),
            );
        };
        if body.shape == "Capsule" {
            let radius = half[0].max(half[2]);
            let span = (half[1] - radius).max(0.);
            let project = |offset| {
                let v = rotate_euler(offset, entity.transform.rotation);
                project_to_viewport(std::array::from_fn(|i| center[i] + v[i]), camera, viewport)
                    .map(|p| p.0)
            };
            for axis in [0, 2] {
                let mut last = None;
                for i in 0..=50 {
                    let a = (i % 25) as f32 * std::f32::consts::PI / 24.;
                    let sign = if (25..50).contains(&i) { -1. } else { 1. };
                    let mut offset = [0., sign * (span + radius * a.sin()), 0.];
                    offset[axis] = sign * radius * a.cos();
                    let current = project(offset);
                    if let (Some(a), Some(b)) = (last, current) {
                        draw(a, b)
                    }
                    last = current;
                }
            }
        } else if body.shape == "Sphere" {
            for ring in projected_rings(
                entity.transform.rotation,
                center,
                camera,
                viewport,
                half.into_iter().fold(0., f32::max),
            ) {
                for points in ring.windows(2) {
                    draw(points[0], points[1]);
                }
            }
        } else {
            let corners: [_; 8] = std::array::from_fn(|k: usize| {
                let v = rotate_euler(
                    std::array::from_fn(|i| if k & (1 << i) == 0 { -half[i] } else { half[i] }),
                    entity.transform.rotation,
                );
                project_to_viewport(std::array::from_fn(|i| center[i] + v[i]), camera, viewport)
            });
            for k in 0..8 {
                for bit in [1, 2, 4] {
                    if k & bit == 0
                        && let (Some((a, _)), Some((b, _))) = (corners[k], corners[k | bit])
                    {
                        draw(a, b);
                    }
                }
            }
        }
    }
}
fn show_gizmo(
    context: &EguiContext,
    viewport: Rect,
    selected: Option<&SceneEntity>,
    (mode, local, library, posing): (GizmoMode, bool, &HashMap<String, MeshData>, bool),
    camera: EngineCamera,
    active_axis: &mut Option<usize>,
    commands: &mut Vec<UiCommand>,
) {
    let ghost = Id::unique("last-gizmo");
    let Some(entity) = selected else {
        if context.style_of(egui::Theme::Dark).animation_time > 0.
            && let Some((center, ends, time)) =
                context.data(|d| d.get_temp::<(Pos2, [Pos2; 3], f64)>(ghost))
        {
            let shrink = (1. - (context.input(|i| i.time) - time) * 8.).clamp(0., 1.) as f32;
            if shrink > 0. {
                let p = context
                    .layer_painter(egui::LayerId::background())
                    .with_clip_rect(viewport);
                for (end, color) in ends.into_iter().zip([RED, TEAL, BLUE]) {
                    p.line_segment(
                        [center, center + (end - center) * shrink],
                        (shrink * 3., color.gamma_multiply(shrink)),
                    );
                }
            }
        }
        context.data_mut(|d| d.remove::<(Id, f64)>(Id::unique("active-pop")));
        return;
    };
    let Some((origin, view_depth)) =
        project_to_viewport(entity.transform.position, camera, viewport)
    else {
        return;
    };
    let animation = Id::unique(("gizmo-pop", entity.id, mode));
    let now = context.input(|i| i.time);
    let progress = context.data_mut(|d| {
        let prev = d.get_temp::<(Id, f64)>(Id::unique("active-pop"));
        let start = prev.filter(|(id, _)| *id == animation).map_or(now, |s| s.1);
        d.insert_temp(Id::unique("active-pop"), (animation, start));
        ((now - start) * 5.5).clamp(0., 1.) as f32
    });
    let animated = context.style_of(egui::Theme::Dark).animation_time > 0. && active_axis.is_none();
    let size = if animated {
        1. + (progress - 1.).powi(2) * (2.1 * (progress - 1.) + 1.5)
    } else {
        1.
    };
    let world_axis_length =
        gizmo_axis_world_length(camera, viewport, view_depth) * if posing { 0.57 } else { size };

    let rotation = if local {
        entity.transform.rotation
    } else {
        [0.; 3]
    };
    let axes = AXES.map(|axis| rotate_euler(axis, rotation));
    let axis_ends = projected_axes(
        axes,
        entity.transform.position,
        camera,
        viewport,
        origin,
        world_axis_length,
    );
    let rotation_rings = projected_rings(
        rotation,
        entity.transform.position,
        camera,
        viewport,
        world_axis_length * 0.82,
    );
    context.data_mut(|d| d.insert_temp(ghost, (origin, axis_ends, now)));
    let interaction_rect = gizmo_interaction_rect(origin, &axis_ends, &rotation_rings);
    if !interaction_rect.intersects(viewport) {
        return;
    }
    let interaction_rect = interaction_rect.intersect(viewport);
    egui::Area::new(Id::unique("transform-gizmo"))
        .constrain(false)
        .movable(false)
        .fixed_pos(interaction_rect.min)
        .order(Order::Foreground)
        .show(context, |ui| {
            ui.set_min_size(interaction_rect.size());
            ui.set_max_size(interaction_rect.size());
            ui.set_clip_rect(viewport);
            let response = ui.allocate_response(interaction_rect.size(), egui::Sense::drag());
            let center = origin;
            let painter = ui.painter();
            let colors = [
                Color32::from_rgb(238, 92, 82),
                Color32::from_rgb(91, 207, 123),
                Color32::from_rgb(92, 157, 241),
            ];
            let labels = ["X", "Y", "Z"];
            let ends = axis_ends;
            let drag_id = response.id.with(("start", entity.id, mode));
            if response.drag_started_by(egui::PointerButton::Primary) {
                let pointer = ui
                    .input(|i| i.pointer.press_origin())
                    .or_else(|| response.interact_pointer_pos())
                    .unwrap_or(center);
                *active_axis = pick_gizmo_axis(pointer, center, &ends, &rotation_rings, mode, 11.0);
                ui.data_mut(|d| d.insert_temp(drag_id, (entity.transform, 0f32)));
            }
            if let Some(axis) = *active_axis
                && !posing
            {
                let dir = (ends[axis] - center).normalized() * viewport.size().length();
                painter.line_segment(
                    [center - dir, center + dir],
                    (1., colors[axis].gamma_multiply(0.65)),
                );
            }
            for axis in 0..3 {
                if posing {
                    let stroke = egui::Stroke::new(
                        if *active_axis == Some(axis) { 2.8 } else { 1.5 },
                        colors[axis],
                    );
                    if mode == GizmoMode::Rotate {
                        painter.add(egui::Shape::line(rotation_rings[axis].to_vec(), stroke));
                    } else {
                        let dir = (ends[axis] - center).normalized();
                        painter.line_segment([center + dir * 6., ends[axis]], stroke);
                        if mode == GizmoMode::Scale {
                            painter.rect_filled(
                                Rect::from_center_size(ends[axis], Vec2::splat(6.)),
                                1.,
                                colors[axis],
                            );
                        } else {
                            painter.circle_filled(ends[axis], 3., colors[axis]);
                        }
                    }
                    continue;
                }
                let stroke_width = if *active_axis == Some(axis) { 4.5 } else { 3.0 };
                match mode {
                    GizmoMode::Move => {
                        if ends[axis].distance_sq(center) > 1.0 {
                            let direction = (ends[axis] - center).normalized();
                            painter.line_segment(
                                [center, ends[axis]],
                                egui::Stroke::new(stroke_width, colors[axis]),
                            );
                            painter.line_segment(
                                [
                                    ends[axis],
                                    ends[axis] - direction * 9.0
                                        + Vec2::new(-direction.y, direction.x) * 4.0,
                                ],
                                egui::Stroke::new(stroke_width, colors[axis]),
                            );
                            painter.line_segment(
                                [
                                    ends[axis],
                                    ends[axis]
                                        - direction * 9.0
                                        - Vec2::new(-direction.y, direction.x) * 4.0,
                                ],
                                egui::Stroke::new(stroke_width, colors[axis]),
                            );
                        }
                        painter.circle_filled(ends[axis], 4.0, colors[axis]);
                    }
                    GizmoMode::Rotate => {
                        for segment in rotation_rings[axis].windows(2) {
                            painter.line_segment(
                                [segment[0], segment[1]],
                                egui::Stroke::new(stroke_width, colors[axis]),
                            );
                        }
                    }
                    GizmoMode::Scale => {
                        painter.line_segment(
                            [center, ends[axis]],
                            egui::Stroke::new(stroke_width, colors[axis]),
                        );
                        painter.rect_filled(
                            Rect::from_center_size(ends[axis], Vec2::splat(8.0)),
                            1.0,
                            colors[axis],
                        );
                    }
                }
                if mode != GizmoMode::Rotate && ends[axis].distance(center) < 1. {
                    continue;
                }
                let label_pos = if mode == GizmoMode::Rotate {
                    let ring = &rotation_rings[axis];
                    let point = ring
                        .iter()
                        .copied()
                        .max_by(|a, b| {
                            let score = |p: Pos2| {
                                (0..3)
                                    .filter(|other| *other != axis)
                                    .flat_map(|other| rotation_rings[other].iter())
                                    .map(|q| q.distance_sq(p))
                                    .fold(f32::INFINITY, f32::min)
                            };
                            score(*a).total_cmp(&score(*b))
                        })
                        .unwrap_or(center);
                    point + (point - center).normalized() * 12.
                } else {
                    ends[axis] + (ends[axis] - center).normalized() * 12.
                };
                painter.circle_filled(label_pos, 9.0, theme::PANEL);
                painter.text(
                    label_pos,
                    egui::Align2::CENTER_CENTER,
                    labels[axis],
                    egui::FontId::proportional(14.0),
                    colors[axis],
                );
            }
            if !posing {
                painter.circle_filled(center, 5.0, Color32::WHITE);
            }
            if response.dragged_by(egui::PointerButton::Primary) {
                let (start, mut amount) = ui
                    .data(|d| d.get_temp::<(EngineTransform, f32)>(drag_id))
                    .unwrap_or((entity.transform, 0.));
                let (delta, mods) = ui.input(|i| (i.pointer.delta(), i.modifiers));
                let steps = if mods.ctrl {
                    [0.; 3]
                } else {
                    ui.data(|d| d.get_temp::<[f32; 3]>(Id::unique("grid-step")))
                        .unwrap_or_default()
                };
                let quantize = |x: f32, step: f32| {
                    if step > 0. {
                        (x / step).round() * step
                    } else {
                        x
                    }
                };
                {
                    let mut updated = entity.clone();
                    match mode {
                        GizmoMode::Move => {
                            if let Some(axis) = *active_axis {
                                let projected = ends[axis] - center;
                                let projected_length_sq = projected.length_sq();
                                if projected_length_sq > 1.0 {
                                    let world_delta = delta.dot(projected) / projected_length_sq
                                        * world_axis_length;
                                    for (v, dir) in
                                        updated.transform.position.iter_mut().zip(axes[axis])
                                    {
                                        *v += dir * world_delta;
                                    }
                                }
                            } else if entity.mesh_kind.is_some() {
                                return;
                            } else {
                                let focal_length = 1.0 / (camera.vertical_fov_radians * 0.5).tan();
                                let world_per_pixel =
                                    2.0 * view_depth / (focal_length * viewport.height().max(1.0));
                                updated.transform.position[0] += delta.x * world_per_pixel;
                                updated.transform.position[1] -= delta.y * world_per_pixel;
                            }
                            let step = steps[0];
                            let key = drag_id.with("translation");
                            let mut offset = if response.drag_started() {
                                [0.; 3]
                            } else {
                                ui.data(|d| d.get_temp::<[f32; 3]>(key)).unwrap_or_default()
                            };
                            for (i, v) in offset.iter_mut().enumerate() {
                                *v += updated.transform.position[i] - entity.transform.position[i];
                            }
                            ui.data_mut(|d| d.insert_temp(key, offset));
                            updated.transform.position = std::array::from_fn(|i| {
                                start.position[i] + quantize(offset[i], step)
                            });
                        }
                        GizmoMode::Rotate => {
                            let axis = (*active_axis).unwrap_or(1);
                            let pointer = response.interact_pointer_pos().unwrap_or(center);
                            if active_axis.is_some() {
                                let view = normalize(std::array::from_fn(|i| {
                                    camera.position[i] - entity.transform.position[i]
                                }));
                                let angle = if dot(view, axes[axis]).abs() < 0.075 {
                                    // Both halves of an edge-on ring project to the same line.
                                    // Follow its near edge, irrespective of segment ordering.
                                    let a = (ends[axis] - center).normalized();
                                    delta.dot(Vec2::new(a.y, -a.x)) / (GIZMO_AXIS_PIXELS * 0.82)
                                } else {
                                    ring_delta(&rotation_rings[axis], pointer, delta)
                                };
                                amount += angle;
                                let angle = quantize(amount, steps[1]);
                                updated.transform.rotation = if local {
                                    let mut turn = [0.; 3];
                                    turn[axis] = angle;
                                    compose(AXES.map(|v| {
                                        rotate_euler(rotate_euler(v, turn), start.rotation)
                                    }))
                                } else {
                                    rotate_world(start.rotation, axis, angle)
                                };
                            }
                        }
                        GizmoMode::Scale => {
                            let distance = ui.input(|i| {
                                i.pointer
                                    .press_origin()
                                    .zip(i.pointer.interact_pos())
                                    .map_or(0., |(a, b)| a.distance(b))
                            });
                            let speed = (world_axis_length / GIZMO_AXIS_PIXELS).max(0.008)
                                * (1. + (distance / 110.).min(5.));
                            let factor = active_axis.map_or((delta.x - delta.y) * speed, |axis| {
                                let projected = ends[axis] - center;
                                if projected.length_sq() > 1.0 {
                                    delta.dot(projected.normalized()) * speed
                                } else {
                                    0.0
                                }
                            });
                            amount += factor;
                            let factor = quantize(amount, steps[2]);
                            updated.transform = start;
                            if let Some(axis) = *active_axis
                                && !mods.alt
                            {
                                for (i, v) in updated.transform.scale.iter_mut().enumerate() {
                                    let weight = if local {
                                        (axis == i) as u8 as f32
                                    } else {
                                        rotate_euler(AXES[i], start.rotation)[axis].powi(2)
                                    };
                                    *v = (*v + weight * factor).max(0.05);
                                }
                                if mods.shift {
                                    let axis = axes[axis];
                                    let minimum = |scale: [f32; 3]| {
                                        let project = |p: [f32; 3]| {
                                            dot(
                                                axis,
                                                rotate_euler(
                                                    std::array::from_fn(|i| p[i] * scale[i]),
                                                    start.rotation,
                                                ),
                                            )
                                        };
                                        entity
                                            .mesh_data
                                            .as_deref()
                                            .or_else(|| {
                                                entity
                                                    .mesh_kind
                                                    .as_ref()
                                                    .and_then(|k| library.get(k))
                                            })
                                            .map_or_else(
                                                || {
                                                    -AXES
                                                        .iter()
                                                        .map(|&a| project(a).abs())
                                                        .sum::<f32>()
                                                },
                                                |mesh| {
                                                    mesh.vertices
                                                        .iter()
                                                        .map(|v| project(v.position))
                                                        .fold(f32::INFINITY, f32::min)
                                                },
                                            )
                                    };
                                    let shift =
                                        minimum(start.scale) - minimum(updated.transform.scale);
                                    updated.transform.position = std::array::from_fn(|i| {
                                        start.position[i] + axis[i] * shift
                                    });
                                }
                            } else {
                                let reference =
                                    start.scale[active_axis.unwrap_or(0)].abs().max(0.05);
                                let ratio = (1. + factor / reference).max(0.05 / reference);
                                updated.transform.scale = start.scale.map(|x| x * ratio);
                            }
                        }
                    }
                    ui.data_mut(|d| d.insert_temp(drag_id, (start, amount)));
                    let info = match mode {
                        GizmoMode::Rotate => {
                            format!("{:+.2}°", quantize(amount, steps[1]).to_degrees())
                        }
                        _ => {
                            let (a, b) = if mode == GizmoMode::Move {
                                (start.position, updated.transform.position)
                            } else {
                                (start.scale, updated.transform.scale)
                            };
                            format!(
                                "{}  {:+.2}   {:+.2}   {:+.2}",
                                if mode == GizmoMode::Move {
                                    "Move"
                                } else {
                                    "Scale"
                                },
                                b[0] - a[0],
                                b[1] - a[1],
                                b[2] - a[2]
                            )
                        }
                    };
                    let at = viewport
                        .shrink2(egui::vec2(125f32.min(viewport.width() * 0.45), 18.))
                        .clamp(
                            response.interact_pointer_pos().unwrap_or(center)
                                + egui::vec2(0., -33.),
                        );
                    let text = painter.layout_no_wrap(info, egui::FontId::monospace(13.), TEAL);
                    painter.rect_filled(
                        Rect::from_center_size(at, text.size() + egui::vec2(20., 12.)),
                        8.,
                        Color32::from_rgb(10, 25, 32),
                    );
                    painter.galley(at - text.size() * 0.5, text, TEAL);
                    if updated.transform != entity.transform {
                        commands.push(UiCommand::UpdateEntity(updated));
                    }
                }
            } else {
                *active_axis = None;
            }
        });
}

fn gizmo_interaction_rect(origin: Pos2, ends: &[Pos2; 3], rotation_rings: &[Vec<Pos2>; 3]) -> Rect {
    let points = std::iter::once(origin)
        .chain(ends.iter().copied())
        .chain(rotation_rings.iter().flat_map(|ring| ring.iter().copied()));
    let mut bounds = Rect::from_min_max(origin, origin);
    for point in points {
        bounds.extend_with(point);
    }
    bounds.expand(18.0)
}

pub(crate) fn rotate_euler(value: [f32; 3], rotation: [f32; 3]) -> [f32; 3] {
    let (sin_x, cos_x) = rotation[0].sin_cos();
    let (sin_y, cos_y) = rotation[1].sin_cos();
    let (sin_z, cos_z) = rotation[2].sin_cos();
    let rotated_y = [
        value[0] * cos_y + value[2] * sin_y,
        value[1],
        -value[0] * sin_y + value[2] * cos_y,
    ];
    let rotated_x = [
        rotated_y[0],
        rotated_y[1] * cos_x - rotated_y[2] * sin_x,
        rotated_y[1] * sin_x + rotated_y[2] * cos_x,
    ];
    [
        rotated_x[0] * cos_z - rotated_x[1] * sin_z,
        rotated_x[0] * sin_z + rotated_x[1] * cos_z,
        rotated_x[2],
    ]
}

fn pick_gizmo_axis(
    pointer: Pos2,
    center: Pos2,
    ends: &[Pos2; 3],
    rotation_rings: &[Vec<Pos2>; 3],
    mode: GizmoMode,
    tolerance: f32,
) -> Option<usize> {
    if mode != GizmoMode::Rotate && pointer.distance(center) < tolerance * 0.75 {
        return None;
    }
    let distance = |points: &[Pos2]| {
        points
            .windows(2)
            .map(|segment| distance_to_segment(pointer, segment[0], segment[1]))
            .fold(f32::INFINITY, f32::min)
    };
    (0..3)
        .map(|axis| {
            let distance = match mode {
                GizmoMode::Move | GizmoMode::Scale => {
                    distance_to_segment(pointer, center, ends[axis])
                }
                GizmoMode::Rotate => distance(&rotation_rings[axis]),
            };
            (axis, distance)
        })
        .filter(|(_, distance)| *distance <= tolerance)
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(axis, _)| axis)
}

fn distance_to_segment(point: Pos2, start: Pos2, end: Pos2) -> f32 {
    let segment = end - start;
    let length_squared = segment.length_sq();
    if length_squared <= f32::EPSILON {
        return point.distance(start);
    }
    let projection = ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0);
    point.distance(start + segment * projection)
}

#[cfg(test)]
fn projected_rotation_rings(
    position: [f32; 3],
    camera: EngineCamera,
    viewport: Rect,
    radius: f32,
) -> [Vec<Pos2>; 3] {
    projected_rings([0.; 3], position, camera, viewport, radius)
}
fn projected_rings(
    rotation: [f32; 3],
    position: [f32; 3],
    camera: EngineCamera,
    viewport: Rect,
    radius: f32,
) -> [Vec<Pos2>; 3] {
    std::array::from_fn(|axis| {
        (0..=48)
            .filter_map(|step| {
                let angle = std::f32::consts::TAU * step as f32 / 48.0;
                let (sin, cos) = angle.sin_cos();
                let mut point = [0.; 3];
                match axis {
                    0 => {
                        point[1] += cos * radius;
                        point[2] += sin * radius;
                    }
                    1 => {
                        point[0] += cos * radius;
                        point[2] -= sin * radius;
                    }
                    _ => {
                        point[0] += cos * radius;
                        point[1] += sin * radius;
                    }
                }
                let offset = rotate_euler(point, rotation);
                project_to_viewport(
                    std::array::from_fn(|i| position[i] + offset[i]),
                    camera,
                    viewport,
                )
                .map(|(screen, _)| screen)
            })
            .collect()
    })
}

fn ring_delta(ring: &[Pos2], pointer: Pos2, delta: Vec2) -> f32 {
    let distance = |s: &[Pos2]| distance_to_segment(pointer, s[0], s[1]);
    let Some(segment) = ring
        .windows(2)
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    else {
        return 0.;
    };
    let tangent = segment[1] - segment[0];
    delta.dot(tangent) / tangent.length_sq().max(1.) * std::f32::consts::TAU / 48.
}

// Compose a world-space drag with the renderer's Z * X * Y Euler convention.
fn rotate_world(rotation: [f32; 3], axis: usize, angle: f32) -> [f32; 3] {
    let mut turn = [0.; 3];
    turn[axis] = angle;
    compose(AXES.map(|v| rotate_euler(rotate_euler(v, rotation), turn)))
}
const AXES: [[f32; 3]; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
pub(crate) fn compose([x, y, z]: [[f32; 3]; 3]) -> [f32; 3] {
    let pitch = y[2].clamp(-1., 1.).asin();
    if pitch.cos().abs() < 1e-5 {
        return [pitch, 0., x[1].atan2(x[0])];
    }
    [pitch, (-x[2]).atan2(z[2]), (-y[0]).atan2(y[1])]
}

const GIZMO_AXIS_PIXELS: f32 = 108.0;

fn gizmo_axis_world_length(camera: EngineCamera, viewport: Rect, view_depth: f32) -> f32 {
    2.0 * view_depth * (camera.vertical_fov_radians * 0.5).tan() / viewport.height().max(1.0)
        * GIZMO_AXIS_PIXELS
}

#[cfg(test)]
fn projected_gizmo_axes(
    position: [f32; 3],
    camera: EngineCamera,
    viewport: Rect,
    origin: Pos2,
    len: f32,
) -> [Pos2; 3] {
    projected_axes(AXES, position, camera, viewport, origin, len)
}
fn projected_axes(
    world_axes: [[f32; 3]; 3],
    position: [f32; 3],
    camera: EngineCamera,
    viewport: Rect,
    origin: Pos2,
    world_axis_length: f32,
) -> [Pos2; 3] {
    world_axes.map(|axis| {
        let endpoint = std::array::from_fn(|component| {
            position[component] + axis[component] * world_axis_length
        });
        project_to_viewport(endpoint, camera, viewport).map_or(origin, |(position, _)| position)
    })
}

pub(crate) fn viewport_ray(pointer: Pos2, viewport: Rect, camera: EngineCamera) -> [f32; 3] {
    let focal = 1.0 / (camera.vertical_fov_radians * 0.5).tan();
    let right = [camera.yaw.cos(), 0.0, -camera.yaw.sin()];
    let up = [
        -camera.yaw.sin() * camera.pitch.sin(),
        camera.pitch.cos(),
        -camera.yaw.cos() * camera.pitch.sin(),
    ];
    let forward = camera_forward(camera);
    let screen = [
        (pointer.x - viewport.center().x) / (viewport.height() * 0.5).max(1.0),
        (viewport.center().y - pointer.y) / (viewport.height() * 0.5).max(1.0),
    ];
    normalize([
        forward[0] + right[0] * screen[0] / focal + up[0] * screen[1] / focal,
        forward[1] + right[1] * screen[0] / focal + up[1] * screen[1] / focal,
        forward[2] + right[2] * screen[0] / focal + up[2] * screen[1] / focal,
    ])
}

pub fn pick_scene_entity(
    pointer: Pos2,
    viewport: Rect,
    entities: &[SceneEntity],
    camera: EngineCamera,
    library: &HashMap<String, MeshData>,
) -> Option<u32> {
    let ray_direction = viewport_ray(pointer, viewport, camera);
    entities
        .iter()
        .filter(|entity| crate::project::visible(entities, entity))
        .filter_map(|entity| {
            if let Some(t) = &entity.components.terrain {
                t.hit(camera.position, ray_direction, entity.transform)
                    .map(|p| (entity.id, p.0))
            } else if let Some(key) = &entity.mesh_kind {
                let mesh = entity.mesh_data.as_deref().or_else(|| library.get(key))?;
                let distance =
                    ray_mesh_distance(camera.position, ray_direction, entity.transform, mesh)?;
                Some((entity.id, distance))
            } else {
                let (screen_position, depth) =
                    project_to_viewport(entity.transform.position, camera, viewport)?;
                (screen_position.distance(pointer) <= 12.0).then_some((entity.id, depth))
            }
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(id, _)| id)
}

fn ray_mesh_distance(
    ray_origin: [f32; 3],
    ray_direction: [f32; 3],
    transform: EngineTransform,
    mesh: &MeshData,
) -> Option<f32> {
    ray_mesh_hit(ray_origin, ray_direction, transform, mesh).map(|h| h.0)
}
fn ray_mesh_hit(
    ray_origin: [f32; 3],
    ray_direction: [f32; 3],
    transform: EngineTransform,
    mesh: &MeshData,
) -> Option<(f32, [f32; 3])> {
    let (local_origin, local_direction) = local_ray(ray_origin, ray_direction, transform)?;
    let sub = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] - b[i]);
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|face| {
            let [a, b, c] = face.map(|i| mesh.vertices[i as usize].position);
            let e = sub(b, a);
            let f = sub(c, a);
            let p = cross(local_direction, f);
            let det = dot(e, p);
            if det.abs() < 1e-10 {
                return None;
            }
            let origin = sub(local_origin, a);
            let u = dot(origin, p) / det;
            let q = cross(origin, e);
            let v = dot(local_direction, q) / det;
            let t = dot(f, q) / det;
            (u >= 0. && v >= 0. && u + v <= 1. && t >= 0.1).then(|| (t, cross(e, f)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

pub(crate) fn local_ray(
    eye: [f32; 3],
    ray: [f32; 3],
    t: EngineTransform,
) -> Option<([f32; 3], [f32; 3])> {
    if t.scale.iter().any(|s| s.abs() < 1e-6) {
        return None;
    }
    let local = |v| {
        let v = inverse_rotate_euler(v, t.rotation);
        std::array::from_fn(|i| v[i] / t.scale[i])
    };
    Some((
        local(std::array::from_fn(|i| eye[i] - t.position[i])),
        local(ray),
    ))
}
pub(crate) fn inverse_rotate_euler(value: [f32; 3], rotation: [f32; 3]) -> [f32; 3] {
    let (sin_z, cos_z) = rotation[2].sin_cos();
    let rotated_z = [
        value[0] * cos_z + value[1] * sin_z,
        -value[0] * sin_z + value[1] * cos_z,
        value[2],
    ];
    let (sin_x, cos_x) = rotation[0].sin_cos();
    let rotated_x = [
        rotated_z[0],
        rotated_z[1] * cos_x + rotated_z[2] * sin_x,
        -rotated_z[1] * sin_x + rotated_z[2] * cos_x,
    ];
    let (sin_y, cos_y) = rotation[1].sin_cos();
    [
        rotated_x[0] * cos_y - rotated_x[2] * sin_y,
        rotated_x[1],
        rotated_x[0] * sin_y + rotated_x[2] * cos_y,
    ]
}

fn normalize(vector: [f32; 3]) -> [f32; 3] {
    let length = dot(vector, vector).sqrt().max(f32::EPSILON);
    vector.map(|component| component / length)
}

pub(crate) fn project_to_viewport(
    position: [f32; 3],
    camera: EngineCamera,
    viewport: Rect,
) -> Option<(Pos2, f32)> {
    let relative = [
        position[0] - camera.position[0],
        position[1] - camera.position[1],
        position[2] - camera.position[2],
    ];
    let forward = camera_forward(camera);
    let right = [camera.yaw.cos(), 0.0, -camera.yaw.sin()];
    let up = [
        -camera.yaw.sin() * camera.pitch.sin(),
        camera.pitch.cos(),
        -camera.yaw.cos() * camera.pitch.sin(),
    ];
    let view_depth = dot(relative, forward);
    if !(camera.near..=camera.far).contains(&view_depth) {
        return None;
    }

    let focal_length = 1.0 / (camera.vertical_fov_radians * 0.5).tan();
    let focal_pixels = focal_length * viewport.height() * 0.5
        / if camera.ortho {
            camera.ortho_factor()
        } else {
            view_depth
        };
    let (sin, cos) = camera.roll.sin_cos();
    let (right, up): ([f32; 3], [f32; 3]) = (
        std::array::from_fn(|i| right[i] * cos + up[i] * sin),
        std::array::from_fn(|i| up[i] * cos - right[i] * sin),
    );
    Some((
        Pos2::new(
            viewport.center().x + dot(relative, right) * focal_pixels,
            viewport.center().y - dot(relative, up) * focal_pixels,
        ),
        view_depth,
    ))
}

const MIN_CAMERA_DISTANCE: f32 = 2.;
const MAX_CAMERA_DISTANCE: f32 = 850.0;
const CAMERA_SMOOTHING: f32 = 18.0;

fn focus_bounds(
    entity: &SceneEntity,
    library: &HashMap<String, MeshData>,
    camera: EngineCamera,
    aspect: f32,
) -> ([f32; 3], f32) {
    let transform = entity.transform;
    let Some(mesh) = entity
        .mesh_data
        .as_deref()
        .or_else(|| entity.mesh_kind.as_ref().and_then(|k| library.get(k)))
    else {
        return (
            transform.position,
            minimum_camera_distance(entity).max(framing_distance(entity, camera)),
        );
    };
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for v in &mesh.vertices {
        for axis in 0..3 {
            let value = v.position[axis] * transform.scale[axis];
            lo[axis] = lo[axis].min(value);
            hi[axis] = hi[axis].max(value);
        }
    }
    let center = rotate_euler(
        std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5),
        transform.rotation,
    );
    let pivot = std::array::from_fn(|i| center[i] + transform.position[i]);
    let radius = 0.5
        * lo.iter()
            .zip(hi)
            .map(|(a, b)| (b - a).powi(2))
            .sum::<f32>()
            .sqrt();
    let angle = ((camera.vertical_fov_radians * 0.5).tan() * aspect.clamp(0.1, 1.)).atan();
    (pivot, (radius * 1.1 / angle.sin()).max(MIN_CAMERA_DISTANCE))
}
fn minimum_camera_distance(entity: &SceneEntity) -> f32 {
    let radius = mesh_bounding_radius(entity);
    MIN_CAMERA_DISTANCE.max(radius + 2.0)
}

fn framing_distance(entity: &SceneEntity, camera: EngineCamera) -> f32 {
    let radius = mesh_bounding_radius(entity);
    if radius == 0.0 {
        return 4.;
    }

    radius / (camera.vertical_fov_radians * 0.5).sin() * 1.1
}

fn mesh_bounding_radius(entity: &SceneEntity) -> f32 {
    if entity.mesh_kind.is_none() {
        return 0.0;
    }
    let scale = entity.transform.scale;
    2.0 * (scale[0].powi(2) + scale[1].powi(2) + scale[2].powi(2)).sqrt()
}

fn camera_distance(camera: EngineCamera, target: [f32; 3]) -> f32 {
    let offset = [
        target[0] - camera.position[0],
        target[1] - camera.position[1],
        target[2] - camera.position[2],
    ];
    dot(offset, offset).sqrt()
}

fn set_camera_orbit(camera: &mut EngineCamera, target: [f32; 3], distance: f32) {
    let forward = camera_forward(*camera);
    for axis in 0..3 {
        camera.position[axis] = target[axis] - forward[axis] * distance;
    }
}

fn dolly_distance(distance: f32, wheel_delta: f32, min_distance: f32) -> f32 {
    (distance * (-wheel_delta * 0.12).exp())
        .clamp(min_distance, MAX_CAMERA_DISTANCE.max(min_distance))
}

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn show_viewport_hint(context: &EguiContext, viewport: Rect, empty: bool) {
    if empty {
        egui::Area::new(Id::unique("empty-scene-hint"))
            .fixed_pos(viewport.center() - Vec2::new(205.0, 40.0))
            .interactable(false)
            .order(Order::Background)
            .show(context, |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(23, 28, 35, 232))
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(66, 75, 88)))
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_min_width(258.0);
                        ui.heading("Your scene starts here");
                        ui.label("Right-click Explorer to add a construct or drag a mesh here.");
                    });
            });
    }
}

fn show_resize_handles(
    context: &EguiContext,
    panels: PanelRects,
    logical_size: [u32; 2],
    layout: &mut DockLayout,
) {
    let slots = [
        layout.explorer,
        layout.inspector,
        layout.console,
        layout.assets,
    ];
    let has_left = slots.contains(&DockSlot::Left);
    let has_right = slots.contains(&DockSlot::Right);
    let has_top = slots.contains(&DockSlot::Top);
    let has_bottom = slots.contains(&DockSlot::Bottom);

    if has_left {
        let x = panels.viewport.min.x;
        let rect = Rect::from_min_max(
            Pos2::new(x - 4.0, panels.viewport.min.y),
            Pos2::new(x + 4.0, panels.viewport.max.y),
        );
        show_resize_handle(context, "left-dock-resize", rect, true, |delta| {
            layout.left_width = (layout.left_width + delta).max(120.0);
        });
    }
    if has_right {
        let x = panels.viewport.max.x;
        let rect = Rect::from_min_max(
            Pos2::new(x - 4.0, panels.viewport.min.y),
            Pos2::new(x + 4.0, panels.viewport.max.y),
        );
        show_resize_handle(context, "right-dock-resize", rect, true, |delta| {
            layout.right_width = (layout.right_width - delta).max(120.0);
        });
    }
    if has_top {
        let y = panels.viewport.min.y;
        let rect = Rect::from_min_max(
            Pos2::new(0.0, y - 4.0),
            Pos2::new(logical_size[0] as f32, y + 4.0),
        );
        show_resize_handle(context, "top-dock-resize", rect, false, |delta| {
            layout.top_height = (layout.top_height + delta).max(80.0);
        });
    }
    if has_bottom {
        let y = panels.viewport.max.y;
        let rect = Rect::from_min_max(
            Pos2::new(0.0, y - 4.0),
            Pos2::new(logical_size[0] as f32, y + 4.0),
        );
        show_resize_handle(context, "bottom-dock-resize", rect, false, |delta| {
            layout.bottom_height = (layout.bottom_height - delta).max(100.0);
        });
    }
}

fn show_resize_handle(
    context: &EguiContext,
    id: &'static str,
    rect: Rect,
    horizontal: bool,
    on_drag: impl FnOnce(f32),
) {
    egui::Area::new(Id::unique(id))
        .fixed_pos(rect.min)
        .order(Order::Foreground)
        .show(context, |ui| {
            let response = ui
                .allocate_response(rect.size(), egui::Sense::drag())
                .on_hover_cursor(if horizontal {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                });
            let color = if response.dragged() {
                TEAL
            } else if response.hovered() {
                theme::LINE
            } else {
                theme::INK
            };
            ui.painter().rect_filled(response.rect, 0.0, color);
            ui.painter().rect_filled(
                Rect::from_center_size(
                    response.rect.center(),
                    if horizontal {
                        egui::vec2(2., 40.)
                    } else {
                        egui::vec2(40., 2.)
                    },
                ),
                2.,
                Color32::from_rgb(74, 114, 118),
            );
            if response.dragged() {
                let delta = ui.input(|input| {
                    if horizontal {
                        input.pointer.delta().x
                    } else {
                        input.pointer.delta().y
                    }
                });
                on_drag(delta);
            }
        });
}

fn edit_script_property(
    ui: &mut egui::Ui,
    property: &mut SceneProperty,
    entities: &[SceneEntity],
    catalog: &crate::material::Catalog,
) -> bool {
    let mut changed = false;
    let opts = &property.options;
    match property.property_type.as_str() {
        "entity" => {
            let mut selected = property.value.as_u64().map(|n| n as u32);
            egui::ComboBox::from_label(&property.name)
                .selected_text(
                    entities
                        .iter()
                        .find(|e| Some(e.id) == selected)
                        .map_or("None", |e| &e.name),
                )
                .show_ui(ui, |ui| {
                    changed |= ui.selectable_value(&mut selected, None, "None").changed();
                    for e in entities {
                        changed |= ui
                            .selectable_value(
                                &mut selected,
                                Some(e.id),
                                format!("{}  #{}", e.name, e.id),
                            )
                            .changed();
                    }
                });
            if changed {
                property.value = serde_json::json!(selected);
            }
        }
        "enum" | "asset" => {
            ui.label(&property.name);
            crate::palette::menu(
                ui,
                property
                    .value
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .unwrap_or("Select…")
                    .to_owned(),
                |ui| {
                    let choices: Vec<_> = if property.property_type == "enum" {
                        opts["choices"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| v.as_str())
                            .collect()
                    } else {
                        catalog
                            .meshes
                            .iter()
                            .chain(&catalog.audio)
                            .chain(&catalog.images)
                            .chain(&catalog.fonts)
                            .chain(&catalog.prefabs)
                            .chain(&catalog.shaders)
                            .chain(catalog.materials.keys())
                            .map(|s| s.as_str())
                            .collect()
                    };
                    if let Some(value) = crate::palette::show(ui, &property.name, choices) {
                        property.value = serde_json::json!(value);
                        changed = true;
                    }
                },
            );
        }
        "Color" => {
            if let Ok(mut rgba) = serde_json::from_value::<[f32; 4]>(property.value.clone()) {
                ui.horizontal(|ui| {
                    ui.label(&property.name);
                    changed = ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed();
                });
                if changed {
                    property.value = serde_json::json!(rgba);
                }
            }
        }
        "array" => {
            ui.label(&property.name);
            let key = ui.scope_id().with("array-edit");
            let mut text = ui
                .data(|d| d.get_temp::<String>(key))
                .unwrap_or_else(|| property.value.to_string());
            if ui.text_edit_singleline(&mut text).changed() {
                ui.data_mut(|d| d.insert_temp(key, text.clone()));
                if let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(&text)
                    && values
                        .iter()
                        .all(|v| v.is_number() || v.is_boolean() || v.is_string())
                {
                    property.value = serde_json::Value::Array(values);
                    changed = true;
                }
            }
            if serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .as_ref()
                != Some(&property.value)
            {
                ui.colored_label(RED, "Enter a JSON array of strings, booleans or numbers");
            }
        }
        "number" => {
            if let Some(mut value) = property.value.as_f64() {
                ui.horizontal(|ui| {
                    ui.label(&property.name);
                    if ui
                        .add(
                            egui::DragValue::new(&mut value)
                                .speed(opts["step"].as_f64().unwrap_or(0.05))
                                .range(
                                    opts["min"].as_f64().unwrap_or(f64::MIN)
                                        ..=opts["max"].as_f64().unwrap_or(f64::MAX),
                                ),
                        )
                        .changed()
                    {
                        property.value = serde_json::json!(value);
                        changed = true;
                    }
                });
            } else {
                ui.small(format!("{}: invalid number value", property.name));
            }
        }
        "string" => {
            if let Some(value) = property.value.as_str() {
                let mut value = value.to_owned();
                ui.horizontal(|ui| {
                    ui.label(&property.name);
                    if ui.text_edit_singleline(&mut value).changed() {
                        property.value = serde_json::json!(value);
                        changed = true;
                    }
                });
            } else {
                ui.small(format!("{}: invalid string value", property.name));
            }
        }
        "boolean" => {
            if let Some(mut value) = property.value.as_bool() {
                changed |= ui.checkbox(&mut value, &property.name).changed();
                if changed {
                    property.value = serde_json::json!(value);
                }
            } else {
                ui.small(format!("{}: invalid boolean value", property.name));
            }
        }
        "Vector3" => {
            let values = property
                .value
                .as_array()
                .filter(|values| values.len() == 3)
                .and_then(|values| {
                    values
                        .iter()
                        .map(serde_json::Value::as_f64)
                        .collect::<Option<Vec<_>>>()
                });
            if let Some(values) = values.filter(|values| {
                values
                    .iter()
                    .all(|value| value.is_finite() && (*value as f32).is_finite())
            }) {
                let mut vector = [values[0] as f32, values[1] as f32, values[2] as f32];
                changed = edit_vector3(ui, property.name.as_str(), &mut vector);
                if changed {
                    property.value = serde_json::json!(vector);
                }
            } else {
                ui.small(format!("{}: invalid Vector3 value", property.name));
            }
        }
        _ => {
            ui.small(format!("{}: unsupported property type", property.name));
        }
    }
    changed
}

fn edit_vector3(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    values: &mut [f32; 3],
) -> bool {
    let mut changed = false;
    ui.push_id(id, |ui| {
        ui.horizontal_wrapped(|ui| {
            for ((axis, value), tint) in ["X", "Y", "Z"]
                .into_iter()
                .zip(values.iter_mut())
                .zip([RED, TEAL, BLUE])
            {
                ui.colored_label(tint, axis);
                changed |= ui.add(egui::DragValue::new(value).speed(0.05)).changed();
            }
        });
    });
    changed
}

fn camera_forward(camera: EngineCamera) -> [f32; 3] {
    [
        camera.yaw.sin() * camera.pitch.cos(),
        camera.pitch.sin(),
        camera.yaw.cos() * camera.pitch.cos(),
    ]
}

fn angle_delta(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn panel_area(
    context: &EguiContext,
    id: &'static str,
    rect: Rect,
    fill: Color32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Area::new(Id::unique(id))
        .fixed_pos(rect.min)
        .constrain(false)
        .movable(false)
        .order(Order::Middle)
        .show(context, |ui| {
            ui.set_clip_rect(rect);
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, theme::LINE))
                .corner_radius(10.)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    let content_size = Vec2::new(
                        (rect.width() - 18.0).max(0.0),
                        (rect.height() - 18.0).max(0.0),
                    );
                    ui.set_min_size(content_size);
                    ui.set_max_size(content_size);
                    if id == "engine-toolbar" {
                        theme::gradient(ui, rect, Color32::from_rgb(14, 48, 53), theme::INK);
                    } else if !ui.visuals().window_fill.eq(&Color32::BLACK) {
                        let header = Rect::from_min_size(
                            rect.min + Vec2::splat(1.),
                            egui::vec2(rect.width() - 2., 36.),
                        );
                        theme::gradient(ui, header, Color32::from_rgb(22, 48, 56), fill);
                    }
                    add_contents(ui);
                });
        });
}

fn modifiers_from_sdl(modifiers: Mod) -> Modifiers {
    let shift = modifiers.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
    let ctrl = modifiers.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
    let alt = modifiers.intersects(Mod::LALTMOD | Mod::RALTMOD);
    Modifiers {
        alt,
        ctrl,
        shift,
        mac_cmd: false,
        command: ctrl,
    }
}

fn egui_key(key: Keycode) -> Option<Key> {
    Some(match key {
        Keycode::Escape => Key::Escape,
        Keycode::Tab => Key::Tab,
        Keycode::Backspace => Key::Backspace,
        Keycode::Return | Keycode::KpEnter => Key::Enter,
        Keycode::Space => Key::Space,
        Keycode::Insert => Key::Insert,
        Keycode::Delete => Key::Delete,
        Keycode::Home => Key::Home,
        Keycode::End => Key::End,
        Keycode::PageUp => Key::PageUp,
        Keycode::PageDown => Key::PageDown,
        Keycode::Left => Key::ArrowLeft,
        Keycode::Right => Key::ArrowRight,
        Keycode::Up => Key::ArrowUp,
        Keycode::Down => Key::ArrowDown,
        Keycode::A => Key::A,
        Keycode::E => Key::E,
        Keycode::M => Key::M,
        Keycode::N => Key::N,
        Keycode::O => Key::O,
        Keycode::Q => Key::Q,
        Keycode::W => Key::W,
        Keycode::F4 => Key::F4,
        Keycode::F6 => Key::F6,
        Keycode::F7 => Key::F7,
        Keycode::F8 => Key::F8,
        Keycode::F9 => Key::F9,
        Keycode::F10 => Key::F10,
        Keycode::F11 => Key::F11,
        Keycode::F12 => Key::F12,
        Keycode::C => Key::C,
        Keycode::V => Key::V,
        Keycode::X => Key::X,
        Keycode::Y => Key::Y,
        Keycode::Z => Key::Z,
        Keycode::D => Key::D,
        Keycode::J => Key::J,
        Keycode::K => Key::K,
        Keycode::G => Key::G,
        Keycode::P => Key::P,
        Keycode::U => Key::U,
        Keycode::B => Key::B,
        Keycode::F => Key::F,
        Keycode::H => Key::H,
        Keycode::I => Key::I,
        Keycode::L => Key::L,
        Keycode::R => Key::R,
        Keycode::T => Key::T,
        Keycode::S => Key::S,
        Keycode::F5 => Key::F5,
        Keycode::F1 => Key::F1,
        Keycode::F2 => Key::F2,
        Keycode::F3 => Key::F3,
        Keycode::_0 => Key::Num0,
        Keycode::_1 => Key::Num1,
        Keycode::_2 => Key::Num2,
        Keycode::_3 => Key::Num3,
        Keycode::_4 => Key::Num4,
        Keycode::_5 => Key::Num5,
        Keycode::_6 => Key::Num6,
        Keycode::_7 => Key::Num7,
        Keycode::_8 => Key::Num8,
        Keycode::_9 => Key::Num9,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hierarchy_propagates_and_duplicates_without_cycles() {
        let parent = new_entity(4, "root", None, false);
        let mut child = new_entity(8, "child", Some("cube"), false);
        child.components.parent = Some(4);
        child.transform.position = [1., 0., 0.];
        let mut scene = vec![child, parent.clone()];
        let mut moved = parent.clone();
        moved.transform.rotation[1] = std::f32::consts::FRAC_PI_2;
        moved.transform.scale = [3.; 3];
        moved.transform.position = [1., 2., 3.];
        apply_update(&mut scene, moved);
        let p = scene[0].transform.position;
        assert!((p[0] - 1.).abs() < 1e-5 && p[2].abs() < 1e-5);
        let copy = duplicate(&scene, &scene[1], 9);
        assert_eq!(copy[1].components.parent, Some(9));
        assert_eq!(copy[0].name, "root");
        scene[1].components.parent = Some(8);
        assert!(crate::project::validate(&scene).is_err());
    }
    #[test]
    fn bone_studio_keeps_its_mesh_visible() {
        let mut editor = EngineUi::new();
        let base = new_entity(0, "Mesh", Some("cube"), false);
        let mut animator = new_entity(1, "Animator", None, false);
        animator.components.parent = Some(0);
        animator.components.group = true;
        animator.components.animation = Some(Default::default());
        let mut bone = new_entity(2, "Bone", None, false);
        bone.components.parent = Some(1);
        bone.components.bone = true;
        let outside = new_entity(3, "Unrelated", Some("cube"), false);
        editor.select(Some(2));
        editor.timeline.open = true;
        let scene = editor
            .animation_scene(&[base, animator, bone, outside], EngineMode::Editor)
            .unwrap();
        assert_eq!(scene.iter().map(|e| e.id).collect::<Vec<_>>(), [0, 1, 2]);
    }
    #[test]
    fn timeline_shortcuts_never_delete_subject() -> Result<()> {
        let mut editor = EngineUi::new();
        let mut path = new_entity(0, "Path", None, false);
        path.components.animation = Some(serde_json::from_str(
            r#"{"keys":[{"time":0,"value":1,"channel":"PositionX"}]}"#,
        )?);
        editor.timeline.open = true;
        editor.select(Some(0));
        let frame = |ui: &mut EngineUi| {
            ui.run(UiRunInput {
                manager: None,
                entities: std::slice::from_ref(&path),
                mode: EngineMode::Editor,
                script_catalog: &[],
                asset_catalog: &Catalog::default(),
                mesh_library: &HashMap::new(),
                asset_status: "",
                runtime_debug: &RuntimeDebugState::default(),
                profiler: Default::default(),
                logical_size: [1440, 910],
                pixels_per_point: 1.,
            })
        };
        frame(&mut editor)?;
        frame(&mut editor)?;
        for (key, ctrl) in [
            (Key::Delete, false),
            (Key::A, true),
            (Key::Tab, false),
            (Key::ArrowRight, false),
            (Key::Delete, false),
        ] {
            editor.key_stroke(key, ctrl, false, false);
            let out = frame(&mut editor)?;
            assert!(
                !out.commands
                    .iter()
                    .any(|cmd| matches!(cmd, UiCommand::DeleteEntity(_)))
            );
            if key == Key::Delete && editor.timeline.time > 0. {
                assert!(out.commands.iter().any(|cmd|matches!(cmd,UiCommand::UpdateEntity(e) if e.components.animation.as_ref().unwrap().keys.is_empty())));
            }
            frame(&mut editor)?;
        }
        assert!(editor.timeline.time > 0.);
        assert!(editor.timeline.graph);
        for animating in [true, false] {
            editor.timeline.open = animating;
            editor.key_stroke(Key::Escape, false, false, false);
            frame(&mut editor)?;
        }
        assert!(editor.selected_entity_id.is_none());
        Ok(())
    }

    #[test]
    fn drag_curve_handle_in_viewport() -> Result<()> {
        let mut editor = EngineUi::new();
        let mut path = new_entity(0, "Path", None, false);
        path.components.curve = Some(Default::default());
        editor.select(Some(0));
        let frame = |ui: &mut EngineUi| {
            ui.run(UiRunInput {
                manager: None,
                entities: std::slice::from_ref(&path),
                mode: EngineMode::Editor,
                script_catalog: &[],
                asset_catalog: &Catalog::default(),
                mesh_library: &HashMap::new(),
                asset_status: "",
                runtime_debug: &RuntimeDebugState::default(),
                profiler: Default::default(),
                logical_size: [1440, 910],
                pixels_per_point: 1.,
            })
        };
        frame(&mut editor)?;
        let viewport = frame(&mut editor)?.viewport_rect;
        let (p, _) = project_to_viewport([-1., 2., 0.], editor.camera(), viewport).unwrap();
        editor.pending_events.push(EguiEvent::PointerMoved(p));
        frame(&mut editor)?;
        editor.push_pointer_button(MouseButton::Left, p.x, p.y, true);
        frame(&mut editor)?;
        editor
            .pending_events
            .push(EguiEvent::PointerMoved(p + egui::vec2(25., -20.)));
        assert!(frame(&mut editor)?.commands.iter().any(|cmd|matches!(cmd,UiCommand::UpdateEntity(e) if e.components.curve.as_ref().unwrap().points[1][0]>-1.)));
        Ok(())
    }

    #[test]
    fn canvas_marquee_combines_and_flattens() -> Result<()> {
        let mut editor = EngineUi::new();
        let manager = crate::assets::AssetManager::project("")?;
        let mut canvas = new_entity(0, "HUD", None, false);
        canvas.components.canvas = Some(serde_json::from_str(
            r#"{"children":[{"kind":"BoxShape","x":170,"y":100,"width":290,"height":245},{"kind":"Ellipse","x":580,"y":110,"width":240,"height":240}]}"#,
        )?);
        let frame = |ui: &mut EngineUi| {
            ui.run(UiRunInput {
                manager: Some(&manager),
                entities: std::slice::from_ref(&canvas),
                mode: EngineMode::Editor,
                script_catalog: &[],
                asset_catalog: &Catalog::default(),
                mesh_library: &HashMap::new(),
                asset_status: "",
                runtime_debug: &RuntimeDebugState::default(),
                profiler: Default::default(),
                logical_size: [1440, 910],
                pixels_per_point: 1.,
            })
        };
        editor.studio.edit_canvas(0);
        frame(&mut editor)?;
        frame(&mut editor)?;
        for (x, y, down) in [
            (310., 287., None),
            (310., 287., Some(true)),
            (490., 400., None),
            (1020., 610., None),
            (1020., 610., Some(false)),
        ] {
            editor.pointer(Pos2::new(x, y), down);
            frame(&mut editor)?;
        }
        editor.key_stroke(Key::U, true, false, true);
        let batch = frame(&mut editor)?;
        let result = batch
            .commands
            .iter()
            .find_map(|cmd| match cmd {
                UiCommand::UpdateEntity(e) => e.components.canvas.as_ref(),
                _ => None,
            })
            .expect("marquee selected both operands on release");
        assert_eq!(result.children.len(), 1);
        let mut group = result.children[0].clone();
        assert_eq!(group.kind, "BooleanGroup");
        assert!(crate::canvas::vector::flatten(&mut group));
        assert_eq!(group.contours.len(), 1);
        Ok(())
    }
    #[test]
    fn studio_pointer_edits() -> Result<()> {
        let mut editor = EngineUi::new();
        let manager = crate::assets::AssetManager::project("")?;
        let mut canvas = new_entity(0, "HUD", None, false);
        canvas.components.canvas = Some(Default::default());
        let frame = |ui: &mut EngineUi| {
            ui.run(UiRunInput {
                manager: Some(&manager),
                entities: std::slice::from_ref(&canvas),
                mode: EngineMode::Editor,
                script_catalog: &[],
                asset_catalog: &Catalog::default(),
                mesh_library: &HashMap::new(),
                asset_status: "",
                runtime_debug: &RuntimeDebugState::default(),
                profiler: Default::default(),
                logical_size: [1440, 910],
                pixels_per_point: 1.,
            })
        };
        editor.studio.edit_canvas(0);
        frame(&mut editor)?;
        frame(&mut editor)?;
        editor.click(Pos2::new(54., 68.), false);
        frame(&mut editor)?;
        frame(&mut editor)?;
        editor.push_pointer_button(MouseButton::Left, 51., 138., true);
        frame(&mut editor)?;
        editor
            .pending_events
            .push(EguiEvent::PointerMoved(Pos2::new(72., 141.)));
        frame(&mut editor)?;
        editor
            .pending_events
            .push(EguiEvent::PointerMoved(Pos2::new(430., 355.)));
        frame(&mut editor)?;
        editor.push_pointer_button(MouseButton::Left, 430., 355., false);
        assert!(frame(&mut editor)?.commands.iter().any(|c|matches!(c,UiCommand::UpdateEntity(e) if e.components.canvas.as_ref().unwrap().children[0].kind=="VectorShape")));
        editor.studio.edit_image("", &manager, "")?;
        let initial = editor.studio.image.as_ref().unwrap().graph.clone();
        frame(&mut editor)?;
        frame(&mut editor)?;
        assert_eq!(editor.studio.image.as_ref().unwrap().graph, initial);
        editor.click(Pos2::new(506., 207.), true);
        frame(&mut editor)?;
        assert_eq!(
            editor.studio.image.as_ref().unwrap().graph.nodes[1].inputs[0],
            None
        );
        editor.click(Pos2::new(443., 134.), false);
        frame(&mut editor)?;
        editor.click(Pos2::new(506., 207.), false);
        frame(&mut editor)?;
        assert_eq!(
            editor.studio.image.as_ref().unwrap().graph.nodes[1].inputs[0],
            Some(0)
        );
        for (x, y, pressed) in [
            (506., 207., Some(true)),
            (484., 212., None),
            (455., 385., None),
            (455., 385., Some(false)),
        ] {
            editor.pointer(Pos2::new(x, y), pressed);
            frame(&mut editor)?;
        }
        assert_eq!(
            editor.studio.image.as_ref().unwrap().graph.nodes[1].inputs[0],
            None
        );
        Ok(())
    }
    #[test]
    fn perspective_gizmo_projection_tracks_depth() {
        let camera = EngineCamera::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));

        let center = project_to_viewport([0.0, 0.0, 0.0], camera, viewport).unwrap();
        let near = project_to_viewport([1.0, 1.0, 0.0], camera, viewport)
            .unwrap()
            .0;
        let far = project_to_viewport([1.0, 1.0, 8.0], camera, viewport)
            .unwrap()
            .0;

        assert_eq!(center.0, viewport.center());
        assert!((near.x - viewport.center().x - 90.53).abs() < 0.02);
        assert!((near.y - viewport.center().y + 90.53).abs() < 0.02);
        assert!((far.x - viewport.center().x - 45.26).abs() < 0.02);
        assert!((far.y - viewport.center().y + 45.26).abs() < 0.02);
    }

    #[test]
    fn camera_dolly_stays_outside_the_near_plane() {
        let target = [0.0, 0.0, 0.0];
        let mut camera = EngineCamera::default();

        let distance = dolly_distance(8.0, 100.0, MIN_CAMERA_DISTANCE);
        set_camera_orbit(&mut camera, target, distance);

        assert!((camera_distance(camera, target) - MIN_CAMERA_DISTANCE).abs() < 0.0001);
        assert!(
            project_to_viewport(
                target,
                camera,
                Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0),)
            )
            .is_some()
        );
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    assert!(project_to_viewport([x, y, z], camera, viewport).is_some());
                }
            }
        }
    }

    #[test]
    fn gizmo_axes_follow_the_camera_perspective() {
        let target = [0.0, 0.0, 0.0];
        let mut camera = EngineCamera {
            yaw: std::f32::consts::FRAC_PI_2,
            ..EngineCamera::default()
        };
        set_camera_orbit(&mut camera, target, 8.0);
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let (origin, depth) = project_to_viewport(target, camera, viewport).unwrap();
        let axes = projected_gizmo_axes(
            target,
            camera,
            viewport,
            origin,
            gizmo_axis_world_length(camera, viewport, depth),
        );

        assert!((axes[0].x - origin.x).abs() < 1.0);
        assert!(axes[1].y < origin.y - 30.0);
        assert!(axes[2].x < origin.x - 30.0);
    }

    #[test]
    fn gizmo_axis_hit_testing_accepts_the_handle_line_and_preserves_center_drag() {
        let center = Pos2::ZERO;
        let ends = [
            Pos2::new(110.0, 0.0),
            Pos2::new(0.0, -50.0),
            Pos2::new(-35.0, 35.0),
        ];
        let rings = std::array::from_fn(|_| Vec::new());
        let hit_area = gizmo_interaction_rect(center, &ends, &rings);

        assert!(hit_area.contains(ends[0]));
        assert!(hit_area.width() > 120.0);
        assert_eq!(
            pick_gizmo_axis(
                Pos2::new(25.0, 3.0),
                center,
                &ends,
                &rings,
                GizmoMode::Move,
                11.0,
            ),
            Some(0)
        );
        assert_eq!(
            pick_gizmo_axis(center, center, &ends, &rings, GizmoMode::Scale, 11.0,),
            None
        );
    }

    #[test]
    fn viewport_picking_hits_cube_off_center_and_returns_none_on_empty_space() {
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let entity = new_entity(4, "Cube", Some("cube"), false);
        let pointer = viewport.center() + Vec2::new(30.0, 0.0);
        let entities = [entity];
        let library = HashMap::from([(
            "cube".into(),
            crate::geometry::primitive_geometry("cube").unwrap(),
        )]);

        assert_eq!(
            pick_scene_entity(
                pointer,
                viewport,
                &entities,
                EngineCamera::default(),
                &library
            ),
            Some(4)
        );
        assert_eq!(
            pick_scene_entity(
                Pos2::new(10.0, 10.0),
                viewport,
                &entities,
                EngineCamera::default(),
                &library,
            ),
            None
        );
    }

    #[test]
    fn looking_and_panning_preserve_eye_and_orbit_radius() {
        let mut editor = EngineUi::new();
        let initial = editor.camera.position;
        editor.camera_yaw_goal = 1.2;
        editor.camera_pitch_goal = -0.3;
        editor.look_from_eye();
        editor.update_camera(0.016, EngineMode::Editor);
        for (now, start) in editor.camera.position.iter().zip(initial) {
            assert!((now - start).abs() < 0.0001);
        }
        editor.camera_target_goal = [21., 13., -18.];
        for _ in 0..35 {
            editor.update_camera(0.016, EngineMode::Editor);
            assert!((camera_distance(editor.camera, editor.camera_target) - 8.).abs() < 0.001);
        }
    }

    #[test]
    fn looking_during_flight_preserves_keyboard_velocity() {
        let mut editor = EngineUi::new();
        editor.pressed_keys.insert(Keycode::W);
        for _ in 0..120 {
            editor.camera_yaw_goal += 0.0001;
            editor.look_from_eye();
            editor.update_camera(1. / 120., EngineMode::Editor);
        }
        let moved = editor.camera.position[2] + 8.;
        assert!((4.6..5.).contains(&moved));
    }

    #[test]
    fn focus_uses_the_transformed_center_of_an_off_origin_mesh() -> Result<()> {
        let mut mesh = crate::geometry::primitive_geometry("cube")?;
        for vertex in &mut mesh.vertices {
            vertex.position[0] += 4.;
        }
        let mut entity = new_entity(1, "object", Some("asset:box.obj"), false);
        entity.transform.scale = [-2., 1., 1.];
        entity.transform.rotation[1] = std::f32::consts::FRAC_PI_2;
        let library = HashMap::from([("asset:box.obj".into(), mesh)]);
        let (pivot, distance) = focus_bounds(&entity, &library, EngineCamera::default(), 1.5);
        assert!((pivot[2] - 8.).abs() < 0.001 && distance > 6.);
        Ok(())
    }

    #[test]
    fn camera_focus_smoothly_moves_toward_its_target() {
        let mut editor = EngineUi::new();
        editor.camera_target_goal = [10.0, 0.0, 0.0];
        editor.camera_distance_goal = 20.0;
        editor.camera_yaw_goal = 1.0;

        editor.update_camera(0.1, EngineMode::Editor);

        assert!(editor.camera_target[0] > 0.0);
        assert!(editor.camera_target[0] < editor.camera_target_goal[0]);
        assert!(editor.camera.yaw > 0.0);
        assert!(editor.camera.yaw < editor.camera_yaw_goal);
        let distance = camera_distance(editor.camera, editor.camera_target);
        assert!(distance > 8.0);
        assert!(distance < editor.camera_distance_goal);
    }

    #[test]
    fn camera_orbit_keeps_its_focus_at_viewport_center() {
        let target = [2.0, -1.0, 5.0];
        let mut camera = EngineCamera {
            yaw: 0.7,
            pitch: 0.3,
            ..EngineCamera::default()
        };
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));

        set_camera_orbit(&mut camera, target, 10.0);
        let projected = project_to_viewport(target, camera, viewport).unwrap().0;

        assert!((projected.x - viewport.center().x).abs() < 0.0001);
        assert!((projected.y - viewport.center().y).abs() < 0.0001);
        assert!((camera_distance(camera, target) - 10.0).abs() < 0.0001);
    }

    #[test]
    fn focus_frames_large_meshes_without_crossing_the_near_plane() {
        let mut entity = new_entity(1, "Scaled cube", Some("cube"), false);
        entity.transform.scale = [10.7249, 0.155, 6.93];

        let distance = framing_distance(&entity, EngineCamera::default());
        let min_distance = minimum_camera_distance(&entity);

        assert!(distance > min_distance);
        assert!(distance > 60.0);
    }

    #[test]
    fn docked_editor_regions_fit_the_window_and_preserve_viewport_space() {
        let wide = panel_layout([960, 640], DockLayout::default());

        assert_eq!(wide.toolbar.min, Pos2::ZERO);
        assert_eq!(wide.toolbar.max.x, 960.0);
        assert_eq!(wide.explorer.min.x, 0.0);
        assert_eq!(wide.explorer.min.y, wide.toolbar.max.y);
        assert_eq!(wide.inspector.min.y, wide.toolbar.max.y);
        assert!(wide.explorer.max.x < wide.inspector.min.x);
        assert_eq!(wide.viewport.min.x, wide.explorer.max.x);
        assert_eq!(wide.viewport.max.x, wide.inspector.min.x);
        assert_eq!(wide.inspector.max.x, 960.0);
        assert_eq!(wide.viewport.max.y, wide.console.min.y);
        assert_eq!(wide.console.max.y, 640.0);
        assert_eq!(wide.inspector.max.y, wide.viewport.max.y);
        assert_eq!(wide.debug_panel.max.y, wide.viewport.max.y);
        assert_eq!(wide.debug_panel.min.x, wide.viewport.min.x);
        assert!(wide.debug_panel.height() >= 220.0);

        let narrow = panel_layout([360, 640], DockLayout::default());
        assert!(narrow.explorer.max.x <= narrow.inspector.min.x);
        assert!(narrow.viewport.width() >= 150.0);
        assert!(narrow.inspector.max.x <= 360.0);
    }

    #[test]
    fn dock_slots_rearrange_panels_and_split_sizes_are_respected() {
        let layout = DockLayout {
            explorer: DockSlot::Right,
            inspector: DockSlot::Left,
            console: DockSlot::Left,
            assets: DockSlot::Top,
            left_width: 320.0,
            right_width: 300.0,
            ..DockLayout::default()
        };

        let panels = panel_layout([1200, 800], layout);

        assert_eq!(panels.inspector.min.x, 0.0);
        assert_eq!(panels.console.min.x, 0.0);
        assert_eq!(panels.explorer.min.x, panels.viewport.max.x);
        assert_eq!(panels.viewport.min.x, 320.0);
        assert_eq!(panels.viewport.max.x, 900.0);
        assert_eq!(panels.console.max.y, panels.viewport.max.y);
        assert_eq!(panels.assets.min.y, panels.toolbar.max.y);
        assert_eq!(panels.assets.max.y, panels.viewport.min.y);
    }

    #[test]
    fn editor_context_menu_scene_switch_and_selection_preserve_camera() -> Result<()> {
        let mut ui = EngineUi::new();
        let mut entity = new_entity(7, "test", Some("cube"), false);
        entity.transform.position = [54., 8., 12.];
        let entities = [entity];
        let frame = |ui: &mut EngineUi| {
            ui.run(UiRunInput {
                manager: None,
                entities: &entities,
                mode: EngineMode::Editor,
                script_catalog: &[],
                asset_catalog: &Catalog::default(),
                mesh_library: &HashMap::new(),
                asset_status: "",
                runtime_debug: &RuntimeDebugState::default(),
                profiler: ProfilerSnapshot::default(),
                logical_size: [1440, 910],
                pixels_per_point: 1.,
            })
        };
        frame(&mut ui)?;
        ui.select(Some(7));
        frame(&mut ui)?;
        ui.update_camera(0.5, EngineMode::Editor);
        assert_eq!(ui.camera, EngineCamera::default());
        frame(&mut ui)?;
        ui.click(Pos2::new(1140., 102.), false);
        frame(&mut ui)?;
        assert!(ui.assets.terrain_open);
        ui.click(Pos2::new(1140., 134.), false);
        frame(&mut ui)?;
        assert!(ui.assets.lighting_open);
        frame(&mut ui)?;
        ui.click(Pos2::new(1140., 70.), false);
        frame(&mut ui)?;
        assert!(!ui.assets.lighting_open);
        for point in [
            Pos2::new(42., 360.),
            Pos2::new(423., 133.),
            Pos2::new(800., 834.),
        ] {
            ui.click(point, true);
            frame(&mut ui)?;
            assert_eq!(ui.menu_anchor, point);
            frame(&mut ui)?;
            assert!(egui::Popup::is_id_open(
                &ui.context,
                Id::unique("editor menu")
            ));
            egui::Popup::close_id(&ui.context, Id::unique("editor menu"));
            frame(&mut ui)?;
        }
        Ok(())
    }

    #[test]
    fn editor_handles_pointer_selection_and_both_mesh_drop_targets() -> Result<()> {
        let mut editor = EngineUi::new();
        let library = HashMap::from([(
            "asset:Other.obj".into(),
            crate::geometry::primitive_geometry("sphere")?,
        )]);
        let catalog = Catalog {
            meshes: vec!["Test.obj".into(), "Other.obj".into()],
            materials: [("Test.mat".to_owned(), Material::default())].into(),
            ..Default::default()
        };
        let entities = [new_entity(7, "Test", Some("asset:Other.obj"), false)];
        let frame = |ui: &mut EngineUi| {
            ui.run(UiRunInput {
                manager: None,
                entities: &entities,
                mode: EngineMode::Editor,
                script_catalog: &[],
                asset_catalog: &catalog,
                mesh_library: &library,
                asset_status: "",
                runtime_debug: &RuntimeDebugState::default(),
                profiler: ProfilerSnapshot::default(),
                logical_size: [1920, 1080],
                pixels_per_point: 1.,
            })
        };
        let center = frame(&mut editor)?.viewport_rect.center();
        frame(&mut editor)?;
        editor.push_pointer_button(MouseButton::Left, center.x + 40., center.y, true);
        frame(&mut editor)?;
        editor.push_pointer_button(MouseButton::Left, center.x + 40., center.y, false);
        assert_eq!(frame(&mut editor)?.selected_entity_id, Some(7));
        frame(&mut editor)?;
        let drag = |ui: &mut EngineUi, path: &str, point: Pos2| -> Result<UiFrame> {
            let from = ui
                .context
                .data(|d| d.get_temp::<Pos2>(Id::unique(("asset-tile-center", path))))
                .expect("asset tile");
            ui.push_pointer_button(MouseButton::Left, from.x, from.y, true);
            frame(ui)?;
            ui.pending_events
                .push(EguiEvent::PointerMoved(from - Vec2::new(0., 37.)));
            frame(ui)?;
            ui.pending_events.push(EguiEvent::PointerMoved(point));
            frame(ui)?;
            ui.push_pointer_button(MouseButton::Left, point.x, point.y, false);
            frame(ui)
        };
        let dropped = drag(&mut editor, "Test.obj", center + Vec2::new(170., 0.))?;
        assert!(dropped.commands.iter().any(|c| {
            matches!(c, UiCommand::AddEntity(e)
                if e.mesh_kind.as_deref()==Some("asset:Test.obj") && e.transform.position[0]>0.)
        }));
        editor.select(Some(7));
        frame(&mut editor)?;
        let assigned = drag(&mut editor, "Test.obj", Pos2::new(1710., 222.))?;
        assert!(assigned.commands.iter().any(|c| {
            matches!(c,UiCommand::UpdateEntity(e) if e.mesh_kind.as_deref()==Some("asset:Test.obj"))
        }));
        for point in [
            center + Vec2::new(40., 0.),
            Pos2::new(1720., 274.),
            Pos2::new(80., 138.),
        ] {
            let frame = drag(&mut editor, "Test.mat", point)?;
            assert!(frame.commands.iter().any(|c|matches!(c,UiCommand::UpdateEntity(e) if e.appearance.material.as_deref()==Some("Test.mat"))),"material drop at {point:?}");
        }
        Ok(())
    }

    #[test]
    fn imported_mesh_hit_uses_triangles_and_depth() {
        let mut mesh = crate::geometry::primitive_geometry("cube").unwrap();
        for v in &mut mesh.vertices {
            v.position[0] += 2.;
        }
        let library = HashMap::from([("asset:offset.obj".into(), mesh)]);
        let mut a = new_entity(4, "A", Some("asset:offset.obj"), false);
        let mut b = a.clone();
        b.id = 5;
        b.transform.position[2] = 3.;
        a.transform.scale[1] = 0.5;
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 600.));
        let camera = EngineCamera::default();
        let pointer = project_to_viewport([2., 0., 0.], camera, viewport)
            .unwrap()
            .0;
        assert_eq!(
            pick_scene_entity(pointer, viewport, &[b, a.clone()], camera, &library),
            Some(4)
        );
        assert_eq!(
            pick_scene_entity(viewport.center(), viewport, &[a], camera, &library),
            None
        );
    }

    #[test]
    fn ring_motion_follows_projected_positive_rotation() {
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 600.));
        let rings = projected_rotation_rings([0.; 3], EngineCamera::default(), viewport, 1.);
        assert!(ring_delta(&rings[2], rings[2][0], Vec2::new(0., -5.)) > 0.);
        for axis in 0..3 {
            let r = [0.6, 0.2, -0.4];
            let v = [1., 2., 3.];
            let mut delta = [0.; 3];
            delta[axis] = 0.2;
            let expected = rotate_euler(rotate_euler(v, r), delta);
            let result = rotate_euler(v, rotate_world(r, axis, 0.2));
            for i in 0..3 {
                assert!((expected[i] - result[i]).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn source_links_escape_path_characters_and_include_exact_position() {
        assert_eq!(
            vscode_file_url("D:\\Projects\\Aghari Engine\\game.ts", 17, 4),
            "vscode://file/D:/Projects/Aghari%20Engine/game.ts:17:4"
        );
    }

    #[test]
    fn debug_panel_shortcuts_toggle_a_single_panel() {
        let profiler = toggle_debug_panel(None, DebugPanel::Profiler);
        assert_eq!(profiler, Some(DebugPanel::Profiler));
        let viewport = toggle_debug_panel(profiler, DebugPanel::Viewport);
        assert_eq!(viewport, Some(DebugPanel::Viewport));
        assert_eq!(toggle_debug_panel(viewport, DebugPanel::Viewport), None);
    }
}
