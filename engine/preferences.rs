use crate::{
    icons::{self, BLUE, GOLD, Icon, TEAL},
    material::AntiAliasing,
    project::Operation,
    ui::UiCommand,
};
use egui::{Color32, Key, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub contexts: BTreeMap<String, Value>,
    pub active: String,
    pub recent: Vec<String>,
    pub sensitivity: f32,
    pub speed: f32,
    pub undo: usize,
    pub autosave: u64,
    pub grid: f32,
    pub snap: bool,
    pub angle_step: f32,
    pub scale_step: f32,
    pub animations: bool,
    pub aa: AntiAliasing,
    pub timestamps: bool,
    pub scale: f32,
    pub font: String,
    pub contrast: bool,
    pub duplicate: String,
    pub focus: String,
    bindings: BTreeMap<String, String>,
    #[serde(skip)]
    capture: Option<String>,
    #[serde(skip)]
    conflict: String,
    #[serde(skip)]
    pub open: bool,
    #[serde(skip)]
    contexts_open: bool,
    #[serde(skip)]
    query: String,
    #[serde(skip)]
    name: String,
    #[serde(skip)]
    settings: String,
    #[serde(skip)]
    error: String,
    #[serde(skip)]
    pub dirty_style: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            contexts: BTreeMap::from([("Default".into(), json!({}))]),
            active: "Default".into(),
            recent: vec![],
            name: String::new(),
            settings: String::new(),
            error: String::new(),
            sensitivity: 1.,
            speed: 1.,
            undo: 100,
            autosave: 120,
            grid: 0.5,
            snap: false,
            angle_step: 15.,
            scale_step: 0.1,
            animations: true,
            aa: Default::default(),
            timestamps: true,
            scale: 1.,
            font: "Default".into(),
            contrast: false,
            duplicate: "D".into(),
            focus: "F".into(),
            bindings: Default::default(),
            capture: None,
            conflict: String::new(),
            open: false,
            contexts_open: false,
            query: String::new(),
            dirty_style: true,
        }
    }
}
impl Preferences {
    pub fn remember(&mut self, scene: &str) {
        if scene.is_empty() {
            return;
        }
        self.recent.retain(|n| n != scene);
        self.recent.insert(0, scene.to_owned());
        self.recent.truncate(8);
    }
    pub fn current(&self) -> Value {
        json!({"name":self.active,"settings":self.contexts.get(&self.active).cloned().unwrap_or_else(||json!({}))})
    }
    pub fn choose(&mut self, key: &str, settings: Option<Value>) -> anyhow::Result<()> {
        anyhow::ensure!(
            !key.trim().is_empty() && key.trim() == key && key.len() <= 96,
            "Use a context name with 1 to 96 bytes"
        );
        if let Some(value) = settings {
            anyhow::ensure!(value.is_object(), "Settings must be a JSON object");
            self.contexts.insert(key.to_owned(), value);
        }
        let value = self
            .contexts
            .get(key)
            .ok_or_else(|| anyhow::anyhow!("Unknown context"))?;
        self.active = key.to_owned();
        self.settings = serde_json::to_string_pretty(value)?;
        self.name = key.to_owned();
        self.error.clear();
        Ok(())
    }
    pub fn context_menu(&mut self, ui: &mut Ui) {
        if self.settings.is_empty()
            && let Err(e) = self.choose(&self.active.clone(), None)
        {
            self.error = e.to_string();
        }
        ui.set_min_width(260.);
        ui.horizontal(|ui| {
            icons::mark(ui, Icon::Play, TEAL);
            ui.strong("Playtest contexts");
        });
        let mut next = None;
        for key in self.contexts.keys() {
            if ui
                .selectable_label(key == &self.active, key)
                .on_hover_text("Use this context for the next Play session")
                .clicked()
            {
                next = Some(key.clone());
            }
        }
        if let Some(key) = next
            && let Err(e) = self.choose(&key, None)
        {
            self.error = e.to_string();
        }
        ui.separator();
        ui.label("Name");
        ui.text_edit_singleline(&mut self.name);
        ui.label("Settings");
        ui.add(
            egui::TextEdit::multiline(&mut self.settings)
                .code_editor()
                .desired_rows(5)
                .desired_width(252.),
        )
        .on_hover_text("JSON object available as Runtime.Context.settings");
        let key = self.name.trim().to_owned();
        ui.horizontal(|ui| {
            let create = icons::button(
                ui,
                Icon::Plus,
                "Create a context using these settings",
                false,
                TEAL,
            );
            let save = icons::button(
                ui,
                Icon::Save,
                "Save changes and rename the active context",
                false,
                BLUE,
            );
            if save || create {
                if (create || key != self.active) && self.contexts.contains_key(&key) {
                    self.error = "Name already in use".into();
                } else {
                    let old = self.active.clone();
                    match serde_json::from_str::<Value>(&self.settings)
                        .map_err(anyhow::Error::from)
                        .and_then(|v| self.choose(&key, Some(v)))
                    {
                        Ok(()) if save && key != old => {
                            self.contexts.remove(&old);
                        }
                        Err(e) => self.error = e.to_string(),
                        _ => {}
                    }
                }
            }
            if self.contexts.len() > 1
                && icons::button(ui, Icon::Trash, "Delete active context", false, GOLD)
            {
                self.contexts.remove(&self.active);
                let next = self.contexts.keys().next().unwrap().clone();
                if let Err(e) = self.choose(&next, None) {
                    self.error = e.to_string();
                }
            }
        });
        if !self.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.error);
        }
    }
    pub fn file(
        &mut self,
        ui: &mut Ui,
        scene: &str,
        input: &mut String,
        pending: &mut Option<Operation>,
        commands: &mut Vec<UiCommand>,
        reset: &mut bool,
    ) {
        ui.set_min_width(220.);
        ui.horizontal(|ui| {
            icons::mark(ui, Icon::Folder, GOLD);
            ui.strong(if scene.is_empty() { "Untitled" } else { scene });
        });
        ui.menu_button("Project shaders", |ui| {
            ui.weak("Sky for every scene");
            if ui.button("Static sky · disable clouds").clicked() {
                commands.push(UiCommand::StaticSky(true));
            }
            if ui.button("Use scene clouds").clicked() {
                commands.push(UiCommand::StaticSky(false));
            }
            ui.separator();
            ui.label("Create override in assets/Core");
            ui.weak("Edit WGSL and restart to apply");
            for &(key, _) in crate::renderer::core::PARTS {
                if ui.button(key).clicked() {
                    commands.push(UiCommand::ExportCore(key.into()));
                }
            }
        });
        ui.add(egui::TextEdit::singleline(input).hint_text("Scene name"));
        ui.horizontal(|ui| {
            if ui
                .button("New")
                .on_hover_text("Create an empty scene with this name")
                .clicked()
            {
                *pending = Some(Operation::New(input.clone()));
                ui.close();
            }
            if ui
                .button("Save")
                .on_hover_text(self.hint("Save scene   Ctrl+S"))
                .clicked()
            {
                commands.push(UiCommand::Scene(Operation::Save(if scene.is_empty() {
                    input.clone()
                } else {
                    scene.into()
                })));
                ui.close();
            }
            if ui
                .button("Save as")
                .on_hover_text("Save a copy under the entered name")
                .clicked()
            {
                commands.push(UiCommand::Scene(Operation::Save(input.clone())));
                ui.close();
            }
        });
        let names = crate::project::names();
        ui.menu_button("Open scene", |ui| {
            for name in &names {
                if ui.button(name).clicked() {
                    *pending = Some(Operation::Open(name.clone()));
                    ui.close();
                }
            }
        });
        ui.menu_button("Recent", |ui| {
            for name in self.recent.iter().filter(|n| names.contains(n)) {
                if ui.button(name).clicked() {
                    *pending = Some(Operation::Open(name.clone()));
                    ui.close();
                }
            }
        });
        let recovery = names
            .iter()
            .filter(|n| crate::project::has_recovery(n))
            .collect::<Vec<_>>();
        if !recovery.is_empty() {
            ui.menu_button("Recover autosave", |ui| {
                for name in recovery {
                    if ui.button(name).clicked() {
                        *pending = Some(Operation::Recover(name.clone()));
                        ui.close();
                    }
                }
            });
        }
        ui.separator();
        if ui
            .button(format!("Playtest   ·   {}", self.active))
            .clicked()
        {
            self.contexts_open = true;
            ui.close();
        }
        if ui
            .button("Reset layout")
            .on_hover_text("Restore default docking, panel sizes and tabs")
            .clicked()
        {
            *reset = true;
            ui.close();
        }
    }
    pub fn window(&mut self, ctx: &egui::Context, reset: &mut bool) {
        let mut contexts_open = self.contexts_open;
        egui::Window::new("Playtest contexts")
            .order(egui::Order::Foreground)
            .open(&mut contexts_open)
            .vscroll(true)
            .show(ctx, |ui| self.context_menu(ui));
        self.contexts_open = contexts_open;
        let mut open = self.open;
        egui::Window::new("Preferences")
            .order(egui::Order::Foreground)
            .open(&mut open)
            .resizable(true)
            .default_pos(egui::pos2(280., 70.))
            .default_width(420.)
            .default_height((ctx.content_rect().height() - 138.).clamp(280., 730.))
            .vscroll(true)
            .show(ctx, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Search preferences and shortcuts"),
                );
                let query = self.query.to_lowercase();
                let show = |s: &str| query.is_empty() || s.contains(&query);
                if show("appearance theme contrast font scale layout motion animations") {
                    self.dirty_style |= ui
                        .checkbox(&mut self.animations, "Animate editor controls")
                        .changed();
                    section(ui, Icon::Inspector, "Appearance");
                    self.dirty_style |= ui
                        .checkbox(&mut self.contrast, "High contrast theme")
                        .changed();
                    self.dirty_style |= ui
                        .add(egui::Slider::new(&mut self.scale, 0.8..=1.5).text("UI scale"))
                        .changed();
                    egui::ComboBox::from_label("Interface font")
                        .selected_text(&self.font)
                        .show_ui(ui, |ui| {
                            for name in std::iter::once("Default").chain(crate::canvas::FONTS) {
                                self.dirty_style |= ui
                                    .selectable_value(&mut self.font, name.to_owned(), name)
                                    .changed();
                            }
                        });
                    if ui
                        .button("Reset layout")
                        .on_hover_text("Restore the default workspace")
                        .clicked()
                    {
                        *reset = true;
                    }
                }
                if show("camera navigation look sensitivity fly speed grid snap") {
                    section(ui, Icon::Camera, "Navigation");
                    ui.add(
                        egui::Slider::new(&mut self.sensitivity, 0.1..=4.).text("Look sensitivity"),
                    );
                    ui.add(egui::Slider::new(&mut self.speed, 0.1..=8.).text("Fly speed"));
                    ui.checkbox(&mut self.snap, "Snap transforms");
                    ui.add(egui::Slider::new(&mut self.angle_step, 0.1..=90.).text("Rotation °"));
                    ui.add(
                        egui::Slider::new(&mut self.scale_step, 0.001..=5.)
                            .logarithmic(true)
                            .text("Scale step"),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.grid, 0.01..=10.)
                            .logarithmic(true)
                            .text("Grid spacing"),
                    );
                }
                if show("autosave recovery console timestamps undo history quality antialiasing") {
                    section(ui, Icon::Save, "Editing");
                    ui.add(egui::Slider::new(&mut self.autosave, 0..=600).text("Autosave seconds"))
                        .on_hover_text("0 disables recovery snapshots");
                    ui.add(egui::Slider::new(&mut self.undo, 1..=500).text("Undo history"));
                    ui.checkbox(&mut self.timestamps, "Console timestamps");
                    egui::ComboBox::from_label("New scene quality")
                        .selected_text(format!("{:?}", self.aa))
                        .show_ui(ui, |ui| {
                            use AntiAliasing::*;
                            for aa in [Off, Fxaa, Smaa, Msaa] {
                                ui.selectable_value(&mut self.aa, aa, format!("{aa:?}"));
                            }
                        });
                }
                self.shortcuts(ui, &query);
            });
        self.open = open;
        if !open {
            self.capture = None;
        }
    }
}
const SHORTCUTS: &[(&str, &str)] = &[
    ("Ctrl+Space", "Command palette"),
    ("Ctrl+S", "Save"),
    ("Ctrl+I", "Import"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Y", "Redo"),
    ("Ctrl+Shift+Z", "Redo alternate"),
    ("Ctrl+C", "Copy"),
    ("Ctrl+V", "Paste"),
    ("Ctrl+D", "Duplicate"),
    ("Delete", "Delete"),
    ("Ctrl+G", "Group"),
    ("Ctrl+Alt+U", "Union"),
    ("Ctrl+Alt+S", "Subtract"),
    ("Ctrl+Alt+I", "Intersect"),
    ("Ctrl+Alt+P", "Separate"),
    ("Ctrl+Alt+F", "Flatten canvas group"),
    ("Ctrl+Shift+G", "Ungroup"),
    ("Escape", "Clear selection"),
    ("F2", "Rename"),
    ("H", "Toggle visibility"),
    ("F", "Frame selection"),
    ("Home", "Reset view"),
    ("1", "Move"),
    ("2", "Rotate"),
    ("3", "Scale"),
    ("L", "Local axes"),
    ("Ctrl+R", "Rotate X"),
    ("Ctrl+T", "Rotate Y"),
    ("B", "Surface snap"),
    ("V", "Vertex snap"),
    ("Ctrl+1", "Inspector"),
    ("Ctrl+2", "Lighting"),
    ("Ctrl+3", "Material Editor"),
    ("Ctrl+4", "Animation"),
    ("Ctrl+5", "Node Image"),
    ("Ctrl+6", "Terrain"),
    ("F5", "Play"),
    ("Shift+F5", "Stop"),
    ("Shift+F2", "Profiler"),
    ("Shift+F3", "Viewport diagnostics"),
    ("W", "Fly forward"),
    ("S", "Fly back"),
    ("A", "Fly left"),
    ("D", "Fly right"),
    ("Q", "Descend"),
    ("E", "Ascend"),
    ("Shift+A", "Node library"),
    ("O", "Set node output"),
    ("X", "Disconnect inputs"),
    ("Space", "Play animation / pause preview"),
    ("M", "Add marker"),
    ("I", "Insert key"),
    ("Tab", "Toggle curve view"),
    ("Ctrl+X", "Cut keys"),
    ("Left", "Previous frame"),
    ("Right", "Next frame"),
    ("Shift+Left", "Previous key"),
    ("Shift+Right", "Next key"),
    ("End", "Last frame"),
    ("Ctrl+0", "Fit timeline"),
    ("Ctrl+A", "Select all layers or nodes"),
    ("Ctrl+L", "Lock layer"),
    ("PageUp", "Bring to front"),
    ("PageDown", "Send to back"),
    ("Alt+X", "Align left"),
    ("Alt+Y", "Align top"),
    ("Alt+D", "Distribute horizontally"),
];
fn chord(key: Key, m: egui::Modifiers) -> String {
    format!(
        "{}{}{}{}",
        if m.command { "Ctrl+" } else { "" },
        if m.alt { "Alt+" } else { "" },
        if m.shift { "Shift+" } else { "" },
        key.name()
    )
}
impl Preferences {
    pub fn binding<'a>(&'a self, default: &'a str) -> &'a str {
        self.bindings.get(default).map_or(default, String::as_str)
    }
    pub fn hint(&self, label: &str) -> String {
        label.split_once("   ").map_or_else(
            || label.to_owned(),
            |(name, key)| format!("{name}   {}", self.binding(key)),
        )
    }
    pub fn pressed(&self, input: &egui::InputState, default: &str) -> bool {
        let binding = self.binding(default);
        input.events.iter().any(|e|matches!(e,egui::Event::Key{key,modifiers,pressed:true,repeat:false,..} if chord(*key,*modifiers)==binding))
    }
    pub fn held(&self, i: &egui::InputState, default: &str) -> bool {
        i.keys_down
            .iter()
            .any(|&key| chord(key, i.modifiers) == self.binding(default))
    }
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }
    pub fn migrate_keys(&mut self) {
        if self.focus != "F" {
            self.bindings
                .entry("F".into())
                .or_insert(std::mem::replace(&mut self.focus, "F".into()));
        }
        if self.duplicate != "D" {
            self.bindings
                .entry("Ctrl+D".into())
                .or_insert(format!("Ctrl+{}", self.duplicate));
            self.duplicate = "D".into();
        }
    }
    fn bind(&mut self, default: &str, new: &str) -> Result<(), String> {
        if matches!(default, "W" | "A" | "S" | "D" | "Q" | "E") && new.contains('+') {
            return Err("Use a single key for camera movement".into());
        }
        if let Some((_, name)) = SHORTCUTS
            .iter()
            .find(|(k, _)| *k != default && self.binding(k) == new)
        {
            return Err(format!("{new} is assigned to {name}"));
        }
        if new == default {
            self.bindings.remove(default);
        } else {
            self.bindings.insert(default.into(), new.into());
        }
        Ok(())
    }
    fn shortcuts(&mut self, ui: &mut Ui, query: &str) {
        let all = ["keymap", "keyboard", "shortcuts", "controls"]
            .iter()
            .any(|s| s.contains(query));
        let matches = |k: &str, name: &str| {
            all || name.to_lowercase().contains(query) || k.to_lowercase().contains(query)
        };
        if !SHORTCUTS.iter().any(|(k, n)| matches(self.binding(k), n)) {
            return;
        }
        section(ui, Icon::Viewport, "Shortcuts");
        ui.horizontal(|ui| {
            ui.small("Click a binding and press the new keys.");
            if ui.button("Reset all").clicked() {
                self.bindings.clear();
                self.capture = None;
                self.conflict.clear();
            }
        });
        if let Some(default) = self.capture.clone() {
            if let Some(next) = ui.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key {
                        pressed: true,
                        repeat: false,
                        key,
                        modifiers,
                        ..
                    } => Some(chord(*key, *modifiers)),
                    _ => None,
                })
            }) {
                if next == "Escape" {
                    self.capture = None;
                    self.conflict.clear();
                } else {
                    match self.bind(&default, &next) {
                        Ok(()) => {
                            self.capture = None;
                            self.conflict.clear();
                        }
                        Err(e) => self.conflict = e,
                    }
                }
            }
            ui.small("Esc cancels recording");
        }
        if !self.conflict.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.conflict);
        }
        egui::Grid::new("shortcut-list")
            .striped(true)
            .spacing([14., 4.])
            .show(ui, |ui| {
                for &(default, name) in SHORTCUTS {
                    let binding = self.binding(default).to_owned();
                    if !matches(&binding, name) {
                        continue;
                    }
                    let recording = self.capture.as_deref() == Some(default);
                    ui.label(name);
                    if ui
                        .add_sized(
                            [124., 22.],
                            egui::Button::new(if recording { "Press keys…" } else { &binding })
                                .selected(recording),
                        )
                        .clicked()
                    {
                        self.capture = (!recording).then(|| default.into());
                        self.conflict.clear();
                    }
                    if ui
                        .add_enabled(binding != default, egui::Button::new("Reset"))
                        .on_hover_text(default)
                        .clicked()
                    {
                        self.capture = None;
                        self.conflict = self.bind(default, default).err().unwrap_or_default();
                    }
                    ui.end_row();
                }
            });
    }
}
fn section(ui: &mut Ui, icon: Icon, name: &str) {
    ui.separator();
    ui.horizontal(|ui| {
        icons::mark(ui, icon, TEAL);
        ui.strong(name);
    });
}

#[test]
fn shortcuts_reject_conflicts_and_persist() {
    let mut prefs = Preferences::default();
    assert!(prefs.bind("Ctrl+D", "Ctrl+S").is_err());
    prefs.bind("Ctrl+D", "Alt+J").unwrap();
    let restored: Preferences =
        serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
    assert_eq!(restored.binding("Ctrl+D"), "Alt+J");
    for &(key, _) in SHORTCUTS {
        let name = key.rsplit('+').next().unwrap();
        assert_eq!(Key::from_name(name).unwrap().name(), name);
    }
}
