use crate::{
    assets::AssetManager,
    icons::{GOLD, TEAL},
    renderer::core,
    ui::UiCommand,
};
use anyhow::Result;
use std::fs;

#[derive(Default)]
pub struct Editor {
    selected: Option<usize>,
    draft: String,
    original: Option<String>,
    disabled: bool,
    status: String,
}
impl Editor {
    fn load(&mut self, assets: &AssetManager, i: usize) -> Result<()> {
        let (key, default) = core::PARTS[i];
        let path = assets.resolve(&format!("Core/{key}.wgsl"))?;
        let source = if path.try_exists()? {
            Some(fs::read_to_string(path)?)
        } else {
            None
        };
        self.disabled = assets
            .resolve(&format!("Core/{key}.disabled"))?
            .try_exists()?;
        self.draft = source.as_deref().unwrap_or(default).to_owned();
        self.original = source;
        self.selected = Some(i);
        self.status.clear();
        Ok(())
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        assets: &AssetManager,
        open: &mut bool,
        commands: &mut Vec<UiCommand>,
    ) {
        egui::Window::new("Project shaders")
            .open(open)
            .default_size([840., 540.])
            .min_width(550.)
            .show(ctx, |ui| {
                if self.selected.is_none()
                    && let Err(e) = self.load(assets, 0)
                {
                    ui.colored_label(GOLD, e.to_string());
                    return;
                }
                let i = self.selected.unwrap();
                let (key, default) = core::PARTS[i];
                let dirty = self.draft != self.original.as_deref().unwrap_or(default);
                ui.horizontal(|ui| {
                    ui.strong("Rendering pipelines");
                    ui.separator();
                    ui.weak("Project-wide · restart to apply shader changes");
                    ui.menu_button("Sky", |ui| {
                        for (title, value) in [("Scene clouds", false), ("Static sky", true)] {
                            if ui.button(title).clicked() {
                                commands.push(UiCommand::StaticSky(value));
                                ui.close();
                            }
                        }
                    });
                });
                ui.separator();
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(126.);
                        ui.add_enabled_ui(!dirty, |ui| {
                            for (index, (name, _)) in core::PARTS.iter().enumerate() {
                                if let Some(title) = match index {
                                    0 => Some("Surface"),
                                    6 => Some("Effects"),
                                    10 => Some("NodeImage"),
                                    _ => None,
                                } {
                                    ui.add_space(5.);
                                    ui.colored_label(TEAL, title);
                                }
                                if ui.selectable_label(index == i, *name).clicked() && index != i {
                                    if let Err(e) = self.load(assets, index) {
                                        self.status = e.to_string();
                                    }
                                    return;
                                }
                            }
                        });
                        if dirty {
                            ui.weak("Save or discard before switching.");
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        if self.selected != Some(i) {
                            return;
                        }
                        ui.horizontal(|ui| {
                            ui.monospace(format!("assets/Core/{key}.wgsl"));
                            let label = if dirty {
                                "Edited"
                            } else if self.original.is_none() {
                                "Built-in"
                            } else if self.disabled {
                                "Disabled"
                            } else {
                                "Override"
                            };
                            ui.colored_label(if dirty { GOLD } else { TEAL }, label);
                        });
                        egui::ScrollArea::both()
                            .id_salt(("wgsl", i))
                            .max_height((ui.available_height() - 104.).max(216.))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.draft)
                                        .id_salt(("source", i))
                                        .code_editor()
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(18),
                                );
                            });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Validate").clicked() {
                                self.status = match core::check(key, &self.draft) {
                                    Ok(()) => "WGSL and pipeline entry points validated".into(),
                                    Err(e) => format!("{e:#}"),
                                };
                            }
                            let save = ui
                                .button(if self.original.is_none() {
                                    "Create override"
                                } else if self.disabled {
                                    "Save and enable"
                                } else {
                                    "Save override"
                                })
                                .clicked();
                            let disable = ui
                                .add_enabled(
                                    !dirty && self.original.is_some() && !self.disabled,
                                    egui::Button::new("Disable"),
                                )
                                .on_hover_text("Use the built-in shader and keep this file")
                                .clicked();
                            if save || disable {
                                match core::save(
                                    assets,
                                    key,
                                    &self.draft,
                                    self.original.as_deref(),
                                    save,
                                ) {
                                    Ok(()) => {
                                        self.disabled = disable;
                                        self.original = Some(self.draft.clone());
                                        self.status = "Saved · restart to rebuild pipelines".into();
                                        commands.push(UiCommand::RefreshShaders);
                                    }
                                    Err(e) => self.status = format!("{e:#}"),
                                }
                            }
                            if ui
                                .button("Load built-in")
                                .on_hover_text("Copy the engine source into the draft")
                                .clicked()
                            {
                                self.draft = default.into();
                            }
                            if ui
                                .button(if dirty { "Discard" } else { "Reload" })
                                .clicked()
                                && let Err(e) = self.load(assets, i)
                            {
                                self.status = e.to_string();
                            }
                        });
                        egui::ScrollArea::vertical()
                            .id_salt("diagnostics")
                            .max_height(66.)
                            .show(ui, |ui| {
                                ui.colored_label(GOLD, &self.status);
                            });
                    });
                });
            });
    }
}
