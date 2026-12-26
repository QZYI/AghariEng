use crate::icons::{self, BLUE, GOLD, Icon, TEAL, VIOLET};
use crate::{
    material::{Catalog, Lighting, MAPS, Material},
    script::{Projection, SceneEntity},
    ui::UiCommand,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Mesh,
    Prefab,
    Material,
    Image,
    Shader,
    Audio,
    Font,
}

pub struct AssetDrop(pub Kind, pub String);

fn dropped(response: &egui::Response, kind: Kind) -> Option<String> {
    if response
        .dnd_hover_payload::<AssetDrop>()
        .is_some_and(|p| p.0 == kind)
    {
        response.ctx.layer_painter(response.layer_id).rect_stroke(
            response.rect,
            3.,
            egui::Stroke::new(2., egui::Color32::LIGHT_BLUE),
            egui::StrokeKind::Inside,
        );
        return response
            .dnd_release_payload::<AssetDrop>()
            .map(|p| p.1.clone());
    }
    None
}

pub fn properties(ui: &mut egui::Ui, entity: &mut SceneEntity, catalog: &Catalog) -> bool {
    let mut changed = false;
    if let Some(s) = &mut entity.components.particles {
        changed |= s.editor(ui, entity.id, catalog);
    }
    if let Some(b) = &mut entity.components.input_binding {
        ui.label("Action");
        changed |= ui.text_edit_singleline(&mut b.action).changed();
        ui.label("Controls, comma separated");
        let mut s = b.controls.join(",");
        if ui.text_edit_singleline(&mut s).changed() {
            b.controls = s.split(',').map(|x| x.trim().to_owned()).collect();
            changed = true;
        }
    }
    if let Some(a) = &mut entity.components.audio {
        ui.horizontal(|ui| {
            ui.label("Bus");
            changed |= ui
                .text_edit_singleline(&mut a.bus)
                .on_hover_text("Mixer bus name")
                .changed();
        });
        ui.label("Audio clip");
        changed |= asset_choice(ui, "Clip", &mut a.clip, catalog.audio.iter());
        changed |= ui.checkbox(&mut a.playing, "Play on start").changed();
        changed |= ui.checkbox(&mut a.looping, "Loop").changed();
        changed |= ui
            .add(egui::Slider::new(&mut a.volume, 0.0..=4.).text("Gain"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut a.pitch, 0.05..=4.).text("Pitch"))
            .changed();
        changed |= ui
            .checkbox(&mut a.spatial, "Distance attenuation")
            .changed();
        if a.spatial {
            changed |= ui
                .add(egui::Slider::new(&mut a.range, 0.1..=500.).text("Range"))
                .changed();
        }
    }
    if let Some(l) = &mut entity.components.light {
        egui::ComboBox::from_label("Light")
            .selected_text(&l.kind)
            .show_ui(ui, |ui| {
                for k in ["Point", "Spot", "Directional"] {
                    changed |= ui.selectable_value(&mut l.kind, k.into(), k).changed();
                }
            });
        ui.horizontal(|ui| {
            ui.label("Color");
            changed |= ui.color_edit_button_rgb(&mut l.color).changed();
        });
        changed |= ui
            .add(
                egui::DragValue::new(&mut l.intensity)
                    .speed(0.05)
                    .range(0.0..=10000.)
                    .prefix("Intensity  "),
            )
            .on_hover_text("Linear radiance multiplier")
            .changed();
        if l.kind != "Directional" {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut l.range)
                        .speed(0.1)
                        .range(0.01..=10000.)
                        .prefix("Range  "),
                )
                .on_hover_text("Falloff distance in world units")
                .changed();
        }
        if l.kind == "Spot" {
            changed |= ui
                .add(egui::Slider::new(&mut l.angle, 1.0..=179.).text("Cone"))
                .on_hover_text("Full cone in degrees")
                .changed();
        }
        changed |= ui
            .checkbox(&mut l.shadows, "Shadows")
            .on_hover_text("Trace approximate shadows against nearby mesh bounds")
            .changed();
    }
    if entity.is_camera {
        let cam = &mut entity.camera;
        changed |= ui.checkbox(&mut cam.active, "Use in Play").changed();
        changed |= ui.checkbox(&mut cam.frozen, "Frozen").changed();
        changed |= ui
            .add(
                egui::DragValue::new(&mut cam.near)
                    .speed(0.01)
                    .range(0.0001..=cam.far * 0.99)
                    .prefix("Near  "),
            )
            .on_hover_text("Near clipping plane")
            .changed();
        changed |= ui
            .add(
                egui::DragValue::new(&mut cam.far)
                    .speed(1.)
                    .range(cam.near * 1.01..=1e7)
                    .prefix("Far  "),
            )
            .on_hover_text("Far clipping plane")
            .changed();
        if cam.mode == Projection::Orthographic {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut cam.orthographic_size)
                        .speed(0.1)
                        .range(0.0..=1e6)
                        .prefix("Half height  "),
                )
                .on_hover_text("Zero follows the legacy field of view")
                .changed();
        }
        changed |= ui
            .add(egui::Slider::new(&mut cam.fov, 1.0..=179.).text("FOV"))
            .changed();
        egui::ComboBox::from_id_salt("projection")
            .selected_text(format!("{:?}", cam.mode))
            .show_ui(ui, |ui| {
                for mode in [Projection::Perspective, Projection::Orthographic] {
                    changed |= ui
                        .selectable_value(&mut cam.mode, mode, format!("{mode:?}"))
                        .changed();
                }
            });
    } else if let Some(key) = &entity.mesh_kind {
        if entity.components.decal {
            let p = &mut entity.components.projection;
            changed |= ui
                .add(
                    egui::DragValue::new(&mut p.depth)
                        .range(0.001..=4096.)
                        .speed(0.01)
                        .prefix("Depth  "),
                )
                .on_hover_text("Thickness around the projector origin")
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut p.distance)
                        .range(0.0..=4096.)
                        .speed(0.01)
                        .prefix("Distance  "),
                )
                .on_hover_text("Reach along local negative Y")
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut p.opacity, 0.0..=1.).text("Opacity"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut p.angle_fade, 0.0..=1.).text("Angle fade"))
                .changed();
            changed |= ui
                .add(egui::DragValue::new(&mut p.mask).prefix("Mask  "))
                .on_hover_text("One bit per receiver layer")
                .changed();
        } else {
            let mut next = key.clone();
            let label = ui.label("Mesh");
            let response = egui::ComboBox::from_id_salt(("mesh", entity.id))
                .width(ui.available_width())
                .height(500.)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .selected_text(key.trim_start_matches("asset:"))
                .show_ui(ui, |ui| {
                    if let Some(name) = crate::palette::show(
                        ui,
                        "Mesh",
                        ["Cube", "Torus", "Cylinder", "Sphere", "Plane"]
                            .into_iter()
                            .chain(catalog.meshes.iter().map(String::as_str)),
                    ) {
                        next = if catalog.meshes.iter().any(|key| key == name) {
                            format!("asset:{name}")
                        } else {
                            name.to_lowercase()
                        };
                    }
                })
                .response
                .on_hover_text("Select a primitive or imported mesh, or drop a model here");
            if let Some(path) = dropped(&response.union(label), Kind::Mesh) {
                next = format!("asset:{path}");
            }
            if &next != key {
                entity.mesh_primitive = (!next.starts_with("asset:")).then(|| next.clone());
                entity.mesh_kind = Some(next);
                entity.components.embedded_obj = None;
                entity.components.operands.clear();
                entity.mesh_data = None;
                changed = true;
            }
        }
        changed |= asset_choice(
            ui,
            "Material",
            &mut entity.appearance.material,
            catalog.materials.keys().chain(
                catalog
                    .images
                    .iter()
                    .filter(|s| entity.components.decal && s.ends_with(".ahimage")),
            ),
        );
        ui.horizontal(|ui| {
            ui.label("Color tint");
            changed |= ui
                .color_edit_button_rgb(&mut entity.appearance.tint)
                .changed();
        });
    }
    if entity.mesh_kind.is_some() {
        let a = &mut entity.appearance;
        ui.collapsing("Rendering", |ui| {
            changed |= ui
                .checkbox(&mut a.visible, "Visible")
                .on_hover_text("Hide geometry while keeping scripts active")
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut a.opacity, 0.0..=1.).text("Opacity"))
                .on_hover_text("Screen-door transparency")
                .changed();
            changed |= ui
                .checkbox(&mut a.cast_shadow, "Cast shadows")
                .on_hover_text("Include in shadow passes")
                .changed();
            changed |= ui
                .checkbox(&mut a.receive_shadow, "Receive shadows")
                .on_hover_text("Show shadows on this surface")
                .changed();
            for (n, v) in [
                ("Render layer  ", &mut a.render_layer),
                ("Order  ", &mut a.render_order),
            ] {
                changed |= ui
                    .add(egui::DragValue::new(v).prefix(n))
                    .on_hover_text("Smaller values draw first within each pass")
                    .changed();
            }
        });
    }
    {
        changed |= ui
            .add(
                egui::DragValue::new(&mut entity.components.layer)
                    .range(0..=31)
                    .prefix("Layer  "),
            )
            .on_hover_text("Search and decal receiver layer")
            .changed();
    }
    use crate::project::ConstructProperty as Value;
    let values = &mut entity.components.properties;
    ui.collapsing("Annotations", |ui| {
        values.retain(|name, value| {
            let mut keep = true;
            ui.push_id(name, |ui| {
                ui.horizontal(|ui| {
                    let label = ui
                        .label(name.as_str())
                        .on_hover_text("Search with FindByAnnotation");
                    label.context_menu(|ui| {
                        if ui.button("Delete annotation").clicked() {
                            keep = false;
                            ui.close();
                        }
                    });
                    if icons::button(ui, Icon::Trash, "Delete annotation", false, GOLD) {
                        keep = false;
                    }
                });
                changed |= match value {
                    Value::Boolean(v) => ui.checkbox(v, "True").changed(),
                    Value::Text(v) => ui.text_edit_singleline(v).changed(),
                    Value::Number(v) => ui.add(egui::DragValue::new(v).speed(0.1)).changed(),
                };
            });
            changed |= !keep;
            keep
        });
        let id = ui.scope_id().with(entity.id);
        let mut key = ui
            .data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut key).hint_text("New annotation name"));
        ui.add_enabled_ui(
            !key.trim().is_empty() && !values.contains_key(key.trim()),
            |ui| {
                ui.horizontal(|ui| {
                    icons::mark(ui, Icon::Plus, TEAL);
                    for (name, value) in [
                        ("Bool", Value::Boolean(true)),
                        ("Text", Value::Text(String::new())),
                        ("Number", Value::Number(0.)),
                    ] {
                        if ui
                            .button(name)
                            .on_hover_text("Add a typed annotation")
                            .clicked()
                        {
                            values.insert(key.trim().to_owned(), value);
                            key.clear();
                            changed = true;
                        }
                    }
                });
            },
        );
        ui.data_mut(|d| d.insert_temp(id, key));
    });
    changed
}

pub(crate) fn asset_choice<'a>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut Option<String>,
    options: impl Iterator<Item = &'a String>,
) -> bool {
    let before = value.clone();
    let caption = ui.label(label);
    let response = ui
        .push_id(label, |ui| {
            egui::ComboBox::from_id_salt(label)
                .width(ui.available_width())
                .height(500.)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .selected_text(value.as_deref().unwrap_or("None"))
                .show_ui(ui, |ui| {
                    if let Some(name) = crate::palette::show(
                        ui,
                        label,
                        std::iter::once("None").chain(options.map(String::as_str)),
                    ) {
                        *value = (name != "None").then(|| name.to_owned());
                    }
                })
                .response
        })
        .inner;
    let kind = match label {
        "Clip" => Kind::Audio,
        "Material" => Kind::Material,
        "WGSL shader" => Kind::Shader,
        _ => Kind::Image,
    };
    if let Some(path) = dropped(&response.union(caption), kind) {
        *value = Some(path);
    }
    before != *value
}

#[derive(Default)]
struct ShaderEditor {
    draft: String,
    diagnostic: String,
    open: bool,
}
impl ShaderEditor {
    fn show(&mut self, ctx: &egui::Context, mat: &mut Material) {
        if !self.open {
            return;
        }
        let mut open = true;
        let mut done = false;
        egui::Window::new("Material shader · WGSL")
            .id(egui::Id::unique("wgsl-workbench"))
            .default_pos(ctx.content_rect().center() - egui::vec2(370., 235.))
            .default_size(egui::vec2(740., 470.))
            .order(egui::Order::Foreground)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Check").clicked() {
                        self.diagnostic = match crate::renderer::check_material_source(&self.draft)
                        {
                            Ok(()) => "WGSL is valid".into(),
                            Err(e) => format!("{e:#}"),
                        };
                    }
                    if ui.button("Apply to preview").clicked() {
                        match crate::renderer::check_material_source(&self.draft) {
                            Ok(()) => {
                                mat.source = Some(self.draft.clone());
                                mat.shader = None;
                                done = true;
                            }
                            Err(e) => self.diagnostic = format!("{e:#}"),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        done = true;
                    }
                    ui.weak("Apply, then save the material to keep changes.");
                });
                ui.separator();
                ui.small(
                    "shade returns linear RGB. Use world, normal, uv, time or mat.uniforms[0..15].",
                );
                if !self.diagnostic.is_empty() {
                    egui::ScrollArea::both()
                        .id_salt("diagnostics")
                        .max_height(105.)
                        .show(ui, |ui| {
                            ui.monospace(&self.diagnostic);
                        });
                }
                egui::ScrollArea::both()
                    .id_salt("wgsl-source")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            let lines = (1..=self.draft.split('\n').count())
                                .map(|i| format!("{i:>3}"))
                                .collect::<Vec<_>>()
                                .join("\n");
                            ui.add(
                                egui::Label::new(egui::RichText::new(lines).monospace().weak())
                                    .selectable(false),
                            );
                            if ui
                                .add(
                                    egui::TextEdit::multiline(&mut self.draft)
                                        .code_editor()
                                        .layouter(&mut |ui, text, _| {
                                            ui.painter().layout_no_wrap(
                                                text.as_str().to_owned(),
                                                egui::TextStyle::Monospace.resolve(ui.style()),
                                                ui.visuals().text_color(),
                                            )
                                        })
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(20),
                                )
                                .changed()
                            {
                                self.diagnostic.clear();
                            }
                        });
                    });
            });
        self.open = open && !done;
    }
}
#[derive(Default)]
pub struct AssetEditor {
    pub images_only: bool,
    field_name: String,
    pub folder_menu: Option<String>,
    browse: [String; 2],
    models: std::collections::HashMap<String, egui::TextureHandle>,
    pub thumbnails: crate::canvas::Images,
    pub image_menu: Option<String>,
    pub context_asset: Option<String>,
    pub open_image: Option<String>,
    pub open_canvas: Option<u32>,
    draft: Option<(String, Material, bool)>,
    shape: usize,
    light: usize,
    rotation: [f32; 2],
    apply_to: Option<u32>,
    pub lighting_open: bool,
    pub material_open: bool,
    pub terrain_open: bool,
    editor: ShaderEditor,
    pub lighting: Lighting,
}

impl AssetEditor {
    pub fn open_folder(&mut self, path: &str) {
        self.browse[usize::from(path.starts_with("scene/"))] = path.to_owned();
    }
    pub fn new_material(&mut self, folder: &str) {
        let prefix = folder.trim().trim_end_matches('/');
        let name = if prefix.is_empty() {
            "Material.mat".into()
        } else {
            format!("{prefix}/Material.mat")
        };
        self.apply_to = None;
        self.lighting_open = false;
        self.terrain_open = false;
        self.material_open = true;
        self.editor = Default::default();
        self.draft = Some((name, Material::default(), true));
    }
    pub fn apply_drop(
        &mut self,
        drop: &AssetDrop,
        entity: Option<&SceneEntity>,
        catalog: &Catalog,
        commands: &mut Vec<UiCommand>,
    ) {
        if drop.0 == Kind::Prefab {
            commands.push(UiCommand::Instantiate(drop.1.clone()));
            return;
        }
        if drop.0 == Kind::Font {
            return;
        }
        if matches!(drop.0, Kind::Image | Kind::Shader) {
            self.draft_from(drop, entity, catalog);
        } else if let Some(mut updated) = entity.cloned() {
            if drop.0 == Kind::Audio {
                updated.components.audio.get_or_insert_default().clip = Some(drop.1.clone());
            } else if drop.0 == Kind::Material {
                if let Some(t) = &mut updated.components.terrain {
                    if !t.drop_center(&drop.1) {
                        commands.push(UiCommand::Status("Terrain has 32 layers".into()));
                        return;
                    }
                } else {
                    updated.appearance.material = Some(drop.1.clone());
                }
            } else {
                updated.mesh_kind = Some(format!("asset:{}", drop.1));
                updated.components.embedded_obj = None;
                updated.components.operands.clear();
                updated.mesh_data = None;
                updated.mesh_primitive = None;
            }
            commands.push(UiCommand::UpdateEntity(updated));
        }
    }

    fn draft_from(&mut self, asset: &AssetDrop, entity: Option<&SceneEntity>, catalog: &Catalog) {
        let mut mat = entity
            .and_then(|e| e.appearance.material.as_ref())
            .and_then(|path| catalog.materials.get(path))
            .cloned()
            .unwrap_or_default();
        match asset.0 {
            Kind::Image => {
                mat.maps.insert("ColorMap".into(), asset.1.clone());
            }
            Kind::Shader => {
                if mat.shader.as_ref() != Some(&asset.1) {
                    mat.names.clear();
                    mat.uniforms.clear();
                }
                mat.shader = Some(asset.1.clone());
                mat.source = None;
                if let Some(fields) = catalog.declarations.get(&asset.1) {
                    mat.bind_fields(fields);
                }
            }
            _ => return,
        }
        let base = asset.1.rsplit_once('.').map_or(asset.1.as_str(), |v| v.0);
        let mut name = format!("{base}.mat");
        let mut suffix = 2;
        while catalog.materials.contains_key(&name) {
            name = format!("{base} {suffix}.mat");
            suffix += 1;
        }
        self.apply_to = entity.map(|e| e.id);
        self.lighting_open = false;
        self.terrain_open = false;
        self.material_open = true;
        self.editor = Default::default();
        self.draft = Some((name, mat, true));
    }

    pub fn saved(&mut self, path: &str) -> Option<u32> {
        if let Some((name, _, create)) = &mut self.draft
            && name == path
        {
            *create = false;
            return self.apply_to.take();
        }
        None
    }

    pub fn panel(
        &mut self,
        ui: &mut egui::Ui,
        folder: &mut String,
        catalog: &Catalog,
        sources: (
            Option<&crate::assets::AssetManager>,
            &std::collections::HashMap<String, crate::geometry::MeshData>,
        ),
        status: &str,
        commands: &mut Vec<UiCommand>,
    ) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(folder)
                        .desired_width(120.)
                        .hint_text("Folder path"),
                );
                if icons::button(ui, Icon::Folder, "Create folder", false, GOLD) {
                    commands.push(UiCommand::CreateAssetFolder(folder.clone()));
                }
                if icons::button(ui, Icon::Import, "Import   Ctrl+I", false, BLUE) {
                    commands.push(UiCommand::PickImportAsset(folder.clone()));
                }
                if !self.images_only
                    && icons::button(ui, Icon::Image, "New node image", false, TEAL)
                {
                    self.open_image = Some(String::new());
                }
                if !self.images_only && icons::button(ui, Icon::Plus, "New material", false, VIOLET)
                {
                    self.new_material(folder);
                }
            });
            if !status.is_empty() {
                ui.small(status);
            }
            ui.separator();
            let columns = if ui.available_width() >= 410. { 2 } else { 1 };
            ui.columns(columns, |columns| {
                if let [left, right] = columns {
                    let x = (left.max_rect().right() + right.max_rect().left()) * 0.5;
                    left.painter().vline(
                        x,
                        left.clip_rect().y_range(),
                        (1., egui::Color32::from_rgb(41, 67, 75)),
                    );
                }
                for (scope, title) in ["Global", "Scene"].into_iter().enumerate() {
                    let column = scope.min(columns.len() - 1);
                    let ui = &mut columns[column];
                    let root = if scope == 0 { "" } else { "scene" };
                    let view = &mut self.browse[scope];
                    if view.is_empty() || (view != root && !catalog.folders.contains(view)) {
                        *view = root.into();
                    }
                    let current = view.clone();
                    let parent = |p: &str| p.rsplit_once('/').map_or("", |x| x.0).to_owned();
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(
                                folder.trim_end_matches('/') == current,
                                egui::RichText::new(title).strong().color(if scope == 0 {
                                    TEAL
                                } else {
                                    BLUE
                                }),
                            )
                            .on_hover_text("Use this folder for new assets")
                            .clicked()
                        {
                            *folder = current.clone();
                        }
                        if current != root {
                            if ui.small_button("Up").clicked() {
                                *view = parent(&current);
                                *folder = view.clone();
                            }
                            ui.small(current.strip_prefix("scene/").unwrap_or(&current));
                        }
                        ui.painter().hline(
                            ui.available_rect_before_wrap().x_range(),
                            ui.available_rect_before_wrap().top() + 12.,
                            (1., egui::Color32::from_rgb(41, 67, 75)),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        for path in catalog.folders.iter().filter(|p| parent(p) == current) {
                            let (r, response) = ui
                                .allocate_exact_size(egui::Vec2::splat(76.), egui::Sense::click());
                            ui.painter_at(r).rect_filled(
                                r,
                                6.,
                                if response.hovered() {
                                    egui::Color32::from_rgb(63, 72, 65)
                                } else {
                                    egui::Color32::from_rgb(32, 49, 53)
                                },
                            );
                            icons::paint(
                                ui,
                                egui::Rect::from_center_size(
                                    r.center() - egui::vec2(0., 10.),
                                    egui::Vec2::splat(36.),
                                ),
                                Icon::Folder,
                                GOLD,
                            );
                            ui.painter_at(r).text(
                                r.center() + egui::vec2(0., 25.),
                                egui::Align2::CENTER_CENTER,
                                path.rsplit('/').next().unwrap_or(path),
                                egui::FontId::proportional(12.),
                                GOLD,
                            );
                            let response = response.on_hover_text(path);
                            if response.clicked() {
                                self.browse[scope] = path.clone();
                                *folder = path.clone();
                            }
                            if response.secondary_clicked() {
                                self.folder_menu = Some(path.clone());
                                *folder = path.clone();
                            }
                        }
                        for (kind, paths, hint) in [
                            (
                                Kind::Prefab,
                                catalog.prefabs.iter().collect::<Vec<_>>(),
                                "Click or drag into the viewport to instantiate",
                            ),
                            (
                                Kind::Mesh,
                                catalog.meshes.iter().collect::<Vec<_>>(),
                                "Drag to viewport or mesh field",
                            ),
                            (
                                Kind::Font,
                                catalog.fonts.iter().collect(),
                                "Use this family in the canvas text inspector",
                            ),
                            (
                                Kind::Audio,
                                catalog.audio.iter().collect(),
                                "Drag onto an audio source",
                            ),
                            (
                                Kind::Material,
                                catalog.materials.keys().collect::<Vec<_>>(),
                                "Click to edit or drag to a mesh or Material field",
                            ),
                            (
                                Kind::Image,
                                catalog.images.iter().collect(),
                                "Drop on a map field or a mesh to create a material",
                            ),
                            (
                                Kind::Shader,
                                catalog.shaders.iter().collect(),
                                "Click to open in VS Code or drag onto a material",
                            ),
                        ] {
                            if self.images_only && kind != Kind::Image {
                                continue;
                            }
                            for path in paths.into_iter().filter(|p| parent(p) == current) {
                                let (label, color) = match kind {
                                    Kind::Image => ("IMAGE", TEAL),
                                    Kind::Material => ("MAT", VIOLET),
                                    Kind::Mesh => ("3D", BLUE),
                                    Kind::Audio => ("AUDIO", TEAL),
                                    Kind::Font => ("FONT", GOLD),
                                    Kind::Prefab => ("PREFAB", TEAL),
                                    Kind::Shader => ("WGSL", GOLD),
                                };
                                let (r, response) = ui.allocate_exact_size(
                                    egui::Vec2::splat(76.),
                                    egui::Sense::click_and_drag(),
                                );
                                let paint = ui.painter_at(r);
                                paint.rect_filled(
                                    r,
                                    6.,
                                    if response.hovered() {
                                        egui::Color32::from_rgb(39, 81, 86)
                                    } else {
                                        egui::Color32::from_rgb(23, 51, 58)
                                    },
                                );
                                paint.rect_filled(
                                    r.shrink(5.).with_max_y(r.max.y - 27.),
                                    4.,
                                    color.gamma_multiply(0.18),
                                );
                                {
                                    icons::paint(
                                        ui,
                                        egui::Rect::from_center_size(
                                            r.center() - egui::vec2(0., 20.),
                                            egui::Vec2::splat(28.),
                                        ),
                                        match kind {
                                            Kind::Prefab => Icon::Group,
                                            Kind::Image => Icon::Image,
                                            Kind::Material => Icon::Material,
                                            Kind::Shader => Icon::Shader,
                                            Kind::Font => Icon::Font,
                                            Kind::Audio => Icon::Audio,
                                            _ => Icon::Cube,
                                        },
                                        color,
                                    );
                                }
                                paint.text(
                                    r.center() - egui::vec2(0., 0.),
                                    egui::Align2::CENTER_CENTER,
                                    label,
                                    egui::FontId::monospace(10.),
                                    color,
                                );
                                let (manager, models) = sources;
                                let preview = r.shrink(5.).with_max_y(r.max.y - 27.);
                                if kind == Kind::Mesh
                                    && ui.is_rect_visible(r)
                                    && let Some(mesh) = models.get(&format!("asset:{path}"))
                                {
                                    let tex =
                                        self.models.entry(path.clone()).or_insert_with(|| {
                                            ui.ctx().load_texture(
                                                path,
                                                crate::thumbnails::model(mesh),
                                                Default::default(),
                                            )
                                        });
                                    ui.data_mut(|d| {
                                        d.insert_temp(
                                            egui::Id::unique(("asset-tile", path)),
                                            tex.clone(),
                                        )
                                    });
                                    paint.image(
                                        tex.id(),
                                        preview,
                                        egui::Rect::from_min_max(
                                            egui::Pos2::ZERO,
                                            egui::pos2(1., 1.),
                                        ),
                                        egui::Color32::WHITE,
                                    );
                                }
                                let image = match kind {
                                    Kind::Image => Some(path),
                                    Kind::Material => catalog.materials.get(path).and_then(|m| {
                                        m.maps.get("ColorMap").or_else(|| m.maps.get("AlbedoMap"))
                                    }),
                                    _ => None,
                                };
                                if let Some(image) = image
                                    && ui.is_rect_visible(r)
                                    && let Some(assets) = manager
                                {
                                    match self.thumbnails.thumbnail(ui, assets, image) {
                                        Ok(tex) => {
                                            if let Some(handle) = self.thumbnails.cached(image) {
                                                ui.data_mut(|d| {
                                                    d.insert_temp(
                                                        egui::Id::unique(("asset-tile", path)),
                                                        handle,
                                                    )
                                                });
                                            }
                                            paint.image(
                                                tex,
                                                r.shrink(5.).with_max_y(r.max.y - 27.),
                                                egui::Rect::from_min_max(
                                                    egui::Pos2::ZERO,
                                                    egui::pos2(1., 1.),
                                                ),
                                                egui::Color32::WHITE,
                                            );
                                        }
                                        Err(err) => {
                                            response.clone().on_hover_text(err.to_string());
                                        }
                                    }
                                }
                                let base = path.rsplit('/').next().unwrap_or(path);
                                let mut text = base.chars().take(12).collect::<String>();
                                if text != base {
                                    text.truncate(
                                        text.char_indices().nth(10).map_or(text.len(), |x| x.0),
                                    );
                                    text.push('…')
                                }
                                paint.text(
                                    r.center() + egui::vec2(0., 29.),
                                    egui::Align2::CENTER_CENTER,
                                    text,
                                    egui::FontId::proportional(11.),
                                    egui::Color32::WHITE,
                                );
                                #[cfg(test)]
                                ui.data_mut(|d| {
                                    d.insert_temp(
                                        egui::Id::unique(("asset-tile-center", path)),
                                        r.center(),
                                    )
                                });
                                let response = response.on_hover_text(format!("{path}\n{hint}"));
                                response.dnd_set_drag_payload(AssetDrop(kind, path.clone()));
                                if response.dragged() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                    if let Some(cursor) = ui.ctx().pointer_interact_pos() {
                                        let speed = if ui.style().animation_time > 0. {
                                            ui.input(|i| i.pointer.velocity())
                                        } else {
                                            egui::Vec2::ZERO
                                        };
                                        let warp = (speed.x.abs() - speed.y.abs())
                                            .clamp(-1600., 1600.)
                                            * 0.008;
                                        let center = cursor + egui::vec2(23., 17.)
                                            - speed.normalized()
                                                * speed.length().min(1800.)
                                                * 0.009;
                                        let ghost = egui::Rect::from_center_size(
                                            center,
                                            egui::vec2(86. + warp, 68. - warp),
                                        );
                                        let p = ui.ctx().layer_painter(egui::LayerId::new(
                                            egui::Order::Tooltip,
                                            egui::Id::unique("asset-drag"),
                                        ));
                                        p.rect_filled(
                                            ghost.translate(egui::vec2(2., 6.)),
                                            12.,
                                            egui::Color32::from_black_alpha(74),
                                        );
                                        p.rect_filled(
                                            ghost,
                                            12.,
                                            egui::Color32::from_rgb(18, 42, 49),
                                        );
                                        p.rect_stroke(
                                            ghost,
                                            12.,
                                            (1.5, color),
                                            egui::StrokeKind::Inside,
                                        );
                                        if let Some(tile) = ui.data(|d| {
                                            d.get_temp::<egui::TextureHandle>(egui::Id::unique((
                                                "asset-tile",
                                                path,
                                            )))
                                        }) {
                                            p.image(
                                                tile.id(),
                                                ghost.shrink(6.).with_max_y(ghost.bottom() - 20.),
                                                egui::Rect::from_min_max(
                                                    egui::Pos2::ZERO,
                                                    egui::pos2(1., 1.),
                                                ),
                                                egui::Color32::WHITE,
                                            );
                                        } else {
                                            p.text(
                                                center,
                                                egui::Align2::CENTER_CENTER,
                                                label,
                                                egui::FontId::monospace(13.),
                                                color,
                                            );
                                        }
                                        p.text(
                                            ghost.center_bottom() - egui::vec2(0., 4.),
                                            egui::Align2::CENTER_BOTTOM,
                                            base.chars().take(11).collect::<String>(),
                                            egui::FontId::proportional(11.),
                                            color,
                                        );
                                    }
                                }
                                if self.images_only {
                                    continue;
                                }
                                if response.secondary_clicked() {
                                    self.context_asset = Some(path.clone());
                                }
                                if response.secondary_clicked() && kind == Kind::Image {
                                    self.image_menu = Some(path.clone());
                                }
                                if kind == Kind::Prefab {
                                    if response.clicked() {
                                        commands.push(UiCommand::Instantiate(path.clone()));
                                    }
                                } else if response.clicked() {
                                    if kind == Kind::Shader
                                        && let Some(manager) = manager
                                    {
                                        match manager
                                            .resolve(path)
                                            .and_then(|p| Ok(std::path::absolute(p)?))
                                        {
                                            Ok(file) => ui.ctx().open_url(egui::OpenUrl::new_tab(
                                                crate::ui::vscode_file_url(
                                                    &file.to_string_lossy(),
                                                    1,
                                                    1,
                                                ),
                                            )),
                                            Err(e) => commands.push(UiCommand::Status(format!(
                                                "Cannot open shader: {e}"
                                            ))),
                                        }
                                    } else if kind == Kind::Image && path.ends_with(".ahimage") {
                                        self.open_image = Some(path.clone());
                                    } else if let Some(mat) = catalog.materials.get(path) {
                                        self.apply_to = None;
                                        self.lighting_open = false;
                                        self.terrain_open = false;
                                        self.material_open = true;
                                        self.editor = Default::default();
                                        self.draft = Some((path.clone(), mat.clone(), false));
                                    } else {
                                        self.draft_from(
                                            &AssetDrop(kind, path.clone()),
                                            None,
                                            catalog,
                                        );
                                    }
                                }
                            }
                        }
                    });
                    if scope == 1
                        && catalog.folders.iter().all(|p| !p.starts_with("scene/"))
                        && !catalog
                            .images
                            .iter()
                            .chain(&catalog.audio)
                            .chain(&catalog.fonts)
                            .chain(&catalog.prefabs)
                            .chain(&catalog.shaders)
                            .chain(&catalog.meshes)
                            .chain(catalog.materials.keys())
                            .any(|p| p.starts_with("scene/"))
                    {
                        ui.weak("No scene assets");
                    }
                }
            });
        });
    }

    pub fn editing_material(&self) -> bool {
        self.material_open && self.draft.is_some()
    }
    pub fn edit_material(&mut self, path: &str, mat: &Material) {
        self.apply_to = None;
        self.lighting_open = false;
        self.terrain_open = false;
        self.material_open = true;
        self.editor = Default::default();
        self.draft = Some((path.into(), mat.clone(), false));
    }
    pub fn preview(&self) -> Option<(crate::EngineRenderItem, Lighting, Material)> {
        if !self.material_open {
            return None;
        }
        let (_, mat, _) = self.draft.as_ref()?;
        let lighting = match self.light {
            0 => Lighting {
                clouds: 0.,
                stylize: 0.,
                haze: [0.24, 0.28, 0.36],
                sky: [0.05, 0.06, 0.09],
                sunlight: [1.; 3],
                ..Default::default()
            },
            1 => self.lighting,
            _ => Lighting {
                sun: [0.5, 0.16, 0.62],
                intensity: 6.,
                sunlight: [1., 0.46, 0.18],
                sky: [0.05, 0.02, 0.14],
                haze: [0.49, 0.18, 0.14],
                ..Default::default()
            },
        };
        let item = crate::EngineRenderItem {
            layer: None,
            decal: false,
            id: u32::MAX,
            mesh_kind: ["sphere", "cube", "torus", "cylinder"][self.shape].into(),
            mesh_data: None,
            transform: crate::renderer::EngineTransform {
                position: [0.; 3],
                scale: [1.5; 3],
                rotation: [self.rotation[0] + 0.24, self.rotation[1] + 0.4, 0.],
            },
            appearance: crate::script::Appearance {
                material: Some("runtime:preview.mat".into()),
                ..Default::default()
            },
        };
        Some((item, lighting, mat.clone()))
    }
    fn material_section(
        &mut self,
        ui: &mut egui::Ui,
        catalog: &Catalog,
        status: &str,
        commands: &mut Vec<UiCommand>,
    ) {
        if let Some((name, mat, create)) = &mut self.draft {
            let mut open = true;
            ui.horizontal(|ui| {
                icons::mark(ui, Icon::Material, VIOLET);
                ui.strong("Material");
                if ui
                    .button("Return to scene")
                    .on_hover_text("Close the preview and discard unsaved changes")
                    .clicked()
                {
                    open = false;
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Sphere", "Cube", "Torus", "Cylinder"].iter().enumerate() {
                    ui.selectable_value(&mut self.shape, i, *label)
                        .on_hover_text("Change preview mesh");
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Studio", "Scene", "Sunset"].iter().enumerate() {
                    ui.selectable_value(&mut self.light, i, *label)
                        .on_hover_text("Preview lighting only");
                }
            });
            ui.small("Drag in the viewport to rotate");
            ui.spacing_mut().slider_width = (ui.available_width() - 156.).clamp(50., 150.);
            ui.separator();
            ui.add_enabled(*create, egui::TextEdit::singleline(name));
            if let Some(id) = self.apply_to {
                ui.small(format!("Creating will assign to mesh #{id}"));
            }
            ui.separator();
            ui.strong("Shader");
            if mat.source.is_none() {
                let previous = mat.shader.clone();
                asset_choice(ui, "WGSL file", &mut mat.shader, catalog.shaders.iter());
                if previous != mat.shader {
                    mat.names.clear();
                    mat.uniforms.clear();
                }
            }
            if ui
                .button(if mat.source.is_some() {
                    "Edit inline WGSL…"
                } else {
                    "Write inline WGSL…"
                })
                .clicked()
            {
                self.editor=ShaderEditor{
                    draft:mat.source.clone().unwrap_or_else(||"fn shade(color: vec3f, world: vec3f, normal: vec3f, uv: vec2f, time: f32) -> vec3f {\n    return color;\n}".into()),
                    open:true,..Default::default()
                };
            }
            if mat.source.is_some() && ui.button("Detach inline shader").clicked() {
                self.editor = Default::default();
                mat.source = None;
            }
            self.editor.show(ui.ctx(), mat);
            if let Some(shader) = &mat.shader
                && let Some(fields) = catalog.declarations.get(shader)
                && !fields.is_empty()
                && !mat.names.iter().eq(fields.iter().map(|f| &f.0))
            {
                mat.bind_fields(fields);
            }
            if mat.shader.is_some() || mat.source.is_some() {
                ui.separator();
                ui.strong("Shader properties");
                ui.weak("Named vec4 slots · use X for scalars");
                if mat.uniforms.len() < mat.names.len() {
                    mat.uniforms.resize(mat.names.len(), [0.; 4]);
                }
                for (index, (key, value)) in mat.names.iter().zip(&mut mat.uniforms).enumerate() {
                    ui.label(format!("{key}   [{index}]"));
                    ui.horizontal_wrapped(|ui| {
                        for (v, axis) in value.iter_mut().zip(["X", "Y", "Z", "W"]) {
                            ui.add(egui::DragValue::new(v).speed(0.01).prefix(axis));
                        }
                    });
                }
                if mat
                    .shader
                    .as_ref()
                    .and_then(|s| catalog.declarations.get(s))
                    .is_none_or(Vec::is_empty)
                {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.field_name)
                                .desired_width(100.)
                                .hint_text("Slot name"),
                        );
                        let key = self.field_name.trim();
                        if ui
                            .add_enabled(
                                !key.is_empty()
                                    && mat.names.len() < 16
                                    && !mat.names.iter().any(|s| s == key),
                                egui::Button::new("Add"),
                            )
                            .clicked()
                        {
                            mat.names.push(key.into());
                            self.field_name.clear();
                        }
                        if ui.button("Remove last").clicked() {
                            mat.names.pop();
                        }
                    });
                }
            }
            if ui
                .button(if *create {
                    "Create material"
                } else {
                    "Save material"
                })
                .clicked()
            {
                if !name.ends_with(".mat") {
                    name.push_str(".mat");
                }
                commands.push(UiCommand::SaveMaterial(name.clone(), mat.clone(), *create));
            }
            ui.small(status);
            ui.separator();
            ui.horizontal(|ui| {
                use crate::material::Filtering::*;
                for f in [Nearest, Bilinear, Trilinear] {
                    ui.selectable_value(&mut mat.filter, f, format!("{f:?}"));
                }
            });
            ui.add(egui::Slider::new(&mut mat.roughness, 0.0..=1.).text("Roughness"));
            ui.add(egui::Slider::new(&mut mat.metalness, 0.0..=1.).text("Metalness"));
            ui.add(egui::Slider::new(&mut mat.displacement, -2.0..=2.).text("Displacement"));
            ui.add(
                egui::Slider::new(&mut mat.tiling, 0.01..=50.)
                    .logarithmic(true)
                    .text("Tiling"),
            );
            ui.add(egui::Slider::new(&mut mat.motion, 0.0..=3.).text("Motion"));
            ui.add(egui::Slider::new(&mut mat.opacity, 0.0..=1.).text("Opacity"))
                .on_hover_text("Multiplies the red channel of the opacity map");
            ui.horizontal(|ui| {
                ui.color_edit_button_rgb(&mut mat.emissive);
                ui.label("Emission color");
            });
            ui.add(egui::Slider::new(&mut mat.intensity, 0.0..=30.).text("Emission"))
                .on_hover_text("Linear radiance multiplier for the emissive map");
            ui.checkbox(&mut mat.physics.enabled, "Physical properties");
            if mat.physics.enabled {
                ui.add(egui::Slider::new(&mut mat.physics.friction, 0.0..=1.).text("Friction"));
                ui.add(egui::Slider::new(&mut mat.physics.bounce, 0.0..=1.).text("Bounce"));
            }
            for slot in MAPS {
                let mut image = mat.maps.get(slot).cloned();
                if asset_choice(ui, slot, &mut image, catalog.images.iter()) {
                    if let Some(path) = image {
                        mat.maps.insert(slot.into(), path);
                    } else {
                        mat.maps.remove(slot);
                    }
                }
            }
            if !open {
                self.draft = None;
                self.material_open = false;
            }
        }
    }
    pub fn rotate(&mut self, delta: egui::Vec2) {
        self.rotation[0] += delta.y * 0.01;
        self.rotation[1] += delta.x * 0.01;
    }
    pub fn terrain_general(&mut self, ui: &mut egui::Ui, expanded: bool) {
        ui.spacing_mut().slider_width = (ui.available_width() - 105.).clamp(60., 220.);
        egui::CollapsingHeader::new("General · all terrain")
            .id_salt(("terrain-general", expanded))
            .default_open(expanded)
            .show(ui, |ui| {
                let l = &mut self.lighting;
                group(
                    ui,
                    "Water",
                    &mut [
                        ("Absorption", &mut l.water_absorption, 0., 3.),
                        ("Reflections", &mut l.reflections, 0., 2.),
                        ("Wave strength", &mut l.waves, 0., 2.),
                        ("Caustics", &mut l.caustics, 0., 3.),
                        ("Foam", &mut l.foam, 0., 2.),
                    ],
                );
                group(
                    ui,
                    "Grass",
                    &mut [
                        ("Blades per square unit", &mut l.grass_density, 0., 650.),
                        ("Blade height", &mut l.grass_height, 0., 1.),
                        ("Wildflowers", &mut l.flowers, 0., 0.3),
                        ("Render distance", &mut l.grass_render_distance, 0.1, 8.),
                        ("Ground blend", &mut l.grass_blend, 0., 1.),
                        ("Blade variation", &mut l.grass_variation, 0., 1.),
                    ],
                );
            });
    }
    pub fn scene_panel(
        &mut self,
        ui: &mut egui::Ui,
        catalog: &Catalog,
        status: &str,
        commands: &mut Vec<UiCommand>,
    ) {
        egui::ScrollArea::vertical()
            .id_salt(("scene lighting", self.material_open))
            .show(ui, |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 105.).clamp(60., 220.);
                if self.material_open {
                    if self.draft.is_some() {
                        self.material_section(ui, catalog, status, commands);
                        return;
                    }
                    ui.horizontal(|ui| {
                        icons::mark(ui, Icon::Material, VIOLET);
                        ui.strong("Materials");
                        if icons::button(ui, Icon::Plus, "Create a material", false, TEAL) {
                            self.new_material("");
                        }
                    });
                    crate::palette::menu(ui, "Edit material", |ui| {
                        if let Some(key) = crate::palette::show(
                            ui,
                            "Materials",
                            catalog.materials.keys().map(String::as_str),
                        ) {
                            self.edit_material(key, &catalog.materials[key]);
                        }
                    });
                    ui.separator();
                    return;
                }
                let l = &mut self.lighting;
                ui.label("Sun direction");
                ui.horizontal(|ui| {
                    for axis in &mut l.sun {
                        ui.add(egui::DragValue::new(axis).speed(0.01).range(-1.0..=1.));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    for (name, value) in [
                        ("Sun", &mut l.sunlight),
                        ("Sky", &mut l.sky),
                        ("Haze", &mut l.haze),
                    ] {
                        ui.label(name);
                        ui.color_edit_button_rgb(value);
                    }
                });
                ui.label("Anti-aliasing");
                ui.horizontal(|ui| {
                    use crate::material::AntiAliasing::*;
                    for a in [Off, Fxaa, Smaa, Msaa] {
                        ui.selectable_value(&mut l.aa, a, format!("{a:?}").to_uppercase());
                    }
                });
                ui.checkbox(&mut l.occlusion, "Occlusion culling");
                ui.checkbox(&mut l.streaming, "Stream assets");
                group(
                    ui,
                    "Daylight",
                    &mut [
                        ("Sun intensity", &mut l.intensity, 0., 10.),
                        ("Indirect light", &mut l.indirect, 0., 3.),
                        ("Shadows", &mut l.shadow, 0., 1.),
                        ("Shadow range", &mut l.shadow_range, 3., 150.),
                        ("Occlusion", &mut l.ao, 0., 2.),
                        ("Stylization", &mut l.stylize, 0., 1.),
                    ],
                );
                group(
                    ui,
                    "Atmosphere",
                    &mut [
                        ("Haze density", &mut l.fog, 0., 0.08),
                        ("Clear distance", &mut l.haze_start, 0., 150.),
                        ("Base altitude", &mut l.haze_base, -100., 100.),
                        ("Height falloff", &mut l.haze_height, 1., 120.),
                        ("Cloud cover", &mut l.clouds, 0., 1.),
                        ("Wind", &mut l.wind, 0., 3.),
                    ],
                );
                group(
                    ui,
                    "Color grading",
                    &mut [
                        ("Bloom", &mut l.bloom, 0., 2.),
                        ("Bloom threshold", &mut l.threshold, 0., 4.),
                        ("Exposure", &mut l.exposure, 0.1, 3.),
                        ("Saturation", &mut l.saturation, 0., 2.),
                        ("Contrast", &mut l.contrast, 0., 2.),
                        ("Warmth", &mut l.warmth, -0.5, 0.5),
                    ],
                );
            });
    }
}

fn group(ui: &mut egui::Ui, title: &str, fields: &mut [(&str, &mut f32, f32, f32)]) {
    ui.separator();
    egui::CollapsingHeader::new(egui::RichText::new(title).strong())
        .default_open(true)
        .show(ui, |ui| {
            for (name, value, lo, hi) in fields {
                ui.label(*name);
                ui.add(egui::Slider::new(*value, *lo..=*hi).max_decimals(4));
            }
        });
}

#[test]
fn dropped_maps_and_shaders_make_independent_material_drafts() {
    let mut editor = AssetEditor::default();
    let mut entity = crate::ui::new_entity(9, "model", Some("sphere"), false);
    entity.appearance.material = Some("Blue.mat".into());
    let mut catalog = Catalog::default();
    catalog.materials.insert(
        "Blue.mat".into(),
        Material {
            surface: crate::material::Surface::Water,
            ..Default::default()
        },
    );
    editor.draft_from(
        &AssetDrop(Kind::Image, "Blue.jpg".into()),
        Some(&entity),
        &catalog,
    );
    let (name, mat, create) = editor.draft.as_ref().unwrap();
    assert_eq!(name, "Blue 2.mat");
    assert!(*create);
    assert_eq!(mat.maps["ColorMap"], "Blue.jpg");
    assert_eq!(mat.surface, crate::material::Surface::Water);
    assert_eq!(editor.saved("Blue 2.mat"), Some(9));
    assert_eq!(editor.saved("Blue 2.mat"), None);
    editor.draft_from(&AssetDrop(Kind::Shader, "Foam.wgsl".into()), None, &catalog);
    assert_eq!(editor.draft.unwrap().1.shader.as_deref(), Some("Foam.wgsl"));
}
