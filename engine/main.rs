mod agent;
mod assets;
mod audio;
mod blender;
mod canvas;
mod csg;
mod geometry;
mod icons;
mod input;
mod material;
mod motion;
mod node_image;
mod palette;
mod particles;
mod preferences;
mod project;
mod renderer;
mod rig;
mod script;
mod studio;
mod terrain;
mod terrain_noise;
mod terrain_weights;
mod thumbnails;
mod ui;
mod ui_assets;

use anyhow::{Context, Result};
use assets::AssetManager;
use geometry::{MeshData, primitive_geometry};
use renderer::EngineRenderItem;
use script::{GameRuntime, RuntimeDebugState, SceneEntity, SceneScript};
use sdl3::dialog::{DialogError, DialogFileFilter, show_open_file_dialog};
use sdl3::event::{Event, WindowEvent};
use std::{
    path::Path,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use ui::{EngineMode, EngineUi, ProfilerSnapshot, UiCommand, UiRunInput};

const MAX_FRAME_DELTA_SECONDS: f64 = 0.1;

fn script_versions(
    entry: &Path,
) -> Result<std::collections::BTreeMap<PathBuf, std::time::SystemTime>> {
    let mut dirs = vec![entry.parent().context("Missing source folder")?.to_owned()];
    let mut files = std::collections::BTreeMap::new();
    while let Some(dir) = dirs.pop() {
        for file in std::fs::read_dir(dir)? {
            let file = file?;
            let ty = file.file_type()?;
            if ty.is_dir() {
                dirs.push(file.path());
            }
            if ty.is_file()
                && matches!(
                    file.path().extension().and_then(|s| s.to_str()),
                    Some("ts" | "tsx")
                )
            {
                files.insert(file.path(), file.metadata()?.modified()?);
            }
        }
    }
    Ok(files)
}
fn main() -> Result<()> {
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let mut window = video
        .window("Aghari Engine", 1360, 850)
        .position_centered()
        .resizable()
        .vulkan()
        .build()?;
    window.set_minimum_size(720, 480)?;
    video.text_input().start(&window);
    let clipboard = video.clipboard();
    let pads = sdl.gamepad()?;
    let mut mouse_state = (false, true);
    let mut controllers = std::collections::HashMap::new();
    let mut events = sdl.event_pump()?;

    let mut asset_manager = AssetManager::project("")?;
    let mut mesh_library = ["cube", "torus", "cylinder", "sphere", "plane"]
        .into_iter()
        .map(|primitive| Ok((primitive.to_owned(), primitive_geometry(primitive)?)))
        .collect::<Result<std::collections::HashMap<String, MeshData>>>()?;
    let mut asset_catalog = asset_manager.catalog()?;
    mesh_library.extend(asset_manager.load_catalog_meshes(&asset_catalog)?);
    let mut asset_status = String::new();

    let script_path = project::root().join("src/game.tsx");
    let script_path = if script_path.exists() {
        script_path
    } else {
        script_path.with_extension("ts")
    };
    // Inspect scripts in an isolated V8 scope while Vulkan creates its pipelines.
    let (mut renderer, catalog) = std::thread::scope(|scope| -> Result<_> {
        let worker = std::thread::Builder::new()
            .name("script catalog".into())
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, || GameRuntime::inspect_scripts(&script_path))?;
        let renderer = pollster::block_on(renderer::Renderer::new(&window, &mesh_library))?;
        let catalog = worker
            .join()
            .map_err(|_| anyhow::anyhow!("Script inspection panicked"))?;
        Ok((renderer, catalog))
    })?;
    let mut script_catalog = match catalog {
        Ok(catalog) => catalog,
        Err(error) => {
            asset_status = format!("Script error: {error:#}");
            eprintln!("{asset_status}");
            Vec::new()
        }
    };
    let mut script_modified = script_versions(&script_path)?;
    let mut next_script_scan = Instant::now();
    let mut editor_materials = std::collections::HashMap::new();
    let mut mixer = audio::Mixer::default();
    let mut terrain_cache = terrain::Cache::default();
    let mut skins = blender::Cache::default();
    let mut last_console = Vec::new();
    let mut game: Option<GameRuntime> = None;
    let mut entities: Vec<SceneEntity> = Vec::new();
    let mut undo_history = Vec::new();
    let mut redo_history = Vec::new();
    let mut last_history_edit = None;
    let mut editor_ui = EngineUi::new();
    let mut autosave_at = Instant::now();
    let mut mode = EngineMode::Editor;
    let mut editor_snapshot = None;
    let mut return_scene = None;
    let mut switched = false;
    let mut stop_after_error = false;
    let mut next_animation = Instant::now();
    let timer = Instant::now();
    let mut saved_window = None;
    let mut last_input = Instant::now();
    let mut previous_frame = Instant::now();
    let mut profiler = ProfilerSnapshot::default();
    let mut running = true;
    let mut session = std::env::args()
        .any(|a| a == "--agent")
        .then(agent::Session::start);
    let (asset_dialog_tx, asset_dialog_rx) =
        mpsc::channel::<std::result::Result<(Vec<PathBuf>, String), String>>();

    let mut dropped_files = Vec::new();
    while running {
        let frame_started = Instant::now();
        let mut inputs = Vec::new();
        for event in events.poll_iter() {
            last_input = Instant::now();
            match &event {
                Event::GamepadAdded { which, .. } => match pads.open(*which) {
                    Ok(pad) => {
                        controllers.insert(*which, pad);
                    }
                    Err(error) => {
                        eprintln!("Cannot open gamepad {which}: {error}");
                        continue;
                    }
                },
                Event::GamepadRemoved { which, .. } => {
                    controllers.remove(which);
                }
                _ => {}
            }
            if game.is_some()
                && let Some(data) = input::translate(&event)
            {
                inputs.push(data);
            }
            editor_ui.handle_event(&event, &clipboard)?;
            match event {
                Event::Quit { .. } => running = false,
                Event::DropFile { filename, .. } if mode == EngineMode::Editor => {
                    dropped_files.push(PathBuf::from(filename));
                }
                Event::DropComplete { .. } if !dropped_files.is_empty() => {
                    asset_dialog_tx.send(Ok((
                        std::mem::take(&mut dropped_files),
                        editor_ui.asset_folder.clone(),
                    )))?;
                }
                Event::Window {
                    win_event: WindowEvent::PixelSizeChanged(width, height),
                    ..
                } if width > 0 && height > 0 => renderer.resize(width as u32, height as u32),
                Event::Window {
                    win_event: WindowEvent::Resized(width, height),
                    ..
                } if width > 0 && height > 0 => {
                    let (pixel_width, pixel_height) = window.size_in_pixels();
                    renderer.resize(pixel_width.max(1), pixel_height.max(1));
                }
                _ => {}
            }
        }

        if !running {
            break;
        }

        for result in asset_dialog_rx.try_iter() {
            match result {
                Ok((mut sources, folder)) => {
                    if sources.is_empty() {
                        asset_status = "No files selected.".to_owned();
                        continue;
                    }
                    let mut imported = Vec::new();
                    let mut failures = Vec::new();
                    // Dependencies must be visible to material validation in the same drop.
                    sources.sort_by_key(|path| match assets::extension(path).as_str() {
                        "mat" => 2,
                        "ahimage" => 1,
                        _ => 0,
                    });
                    for source in sources {
                        match asset_manager.import_asset(&source, &folder) {
                            Ok(path) => imported.push(path),
                            Err(error) => failures.push(format!("{}: {error:#}", source.display())),
                        }
                    }
                    if !imported.is_empty() {
                        if imported.iter().any(|name| {
                            matches!(
                                assets::extension(Path::new(name)).as_str(),
                                "obj" | "gltf" | "glb"
                            )
                        }) {
                            mesh_library.extend(asset_manager.load_meshes()?);
                            renderer.invalidate_imports();
                            skins = Default::default();
                        }
                        asset_catalog = asset_manager.catalog()?;
                        for name in &imported {
                            if let Some(mat) = asset_catalog.materials.get(name) {
                                match renderer.prepare_material(&asset_manager, name, mat) {
                                    Ok(prepared) => renderer.install_material(name, prepared),
                                    Err(error) => failures.push(format!("{name}: {error:#}")),
                                }
                            }
                        }
                    }
                    asset_status = match (imported.is_empty(), failures.is_empty()) {
                        (false, true) => format!("Imported assets/{}", imported.join(", assets/")),
                        (false, false) => format!(
                            "Imported assets/{}. Import errors: {}",
                            imported.join(", assets/"),
                            failures.join("; ")
                        ),
                        (true, false) => format!("Import failed: {}", failures.join("; ")),
                        (true, true) => "No files were imported.".to_owned(),
                    };
                }
                Err(error) => asset_status = format!("File dialog failed: {error}"),
            }
        }

        let now = Instant::now();
        let delta_seconds = (now - previous_frame)
            .as_secs_f64()
            .min(MAX_FRAME_DELTA_SECONDS);
        previous_frame = now;
        if now >= next_script_scan {
            next_script_scan = now + Duration::from_millis(500);
            let modified = script_versions(&script_path)?;
            if modified != script_modified {
                script_modified = modified;
                match GameRuntime::inspect_scripts(&script_path) {
                    Ok(catalog) => {
                        script_catalog = catalog;
                        if mode == EngineMode::Editor {
                            refresh_script_properties(&mut entities, &script_catalog);
                        } else if let Some(g) = game.as_mut()
                            && let Err(e) = g.reload()
                        {
                            g.failure(&format!("Reload failed: {e:#}"))?;
                        }
                    }
                    Err(error) => {
                        eprintln!(
                            "Failed to reload game script {}: {error:#}",
                            script_path.display()
                        );
                        if let Some(g) = game.as_mut() {
                            g.failure(&format!("Reload failed: {error:#}"))?;
                        }
                    }
                }
            }
        }
        let excess = undo_history
            .len()
            .saturating_sub(editor_ui.preferences.undo.clamp(1, 500));
        undo_history.drain(..excess);
        if game.is_none()
            && !editor_ui.scene.is_empty()
            && editor_ui.preferences.autosave > 0
            && autosave_at.elapsed().as_secs() >= editor_ui.preferences.autosave
        {
            if let Err(e) =
                project::autosave(&editor_ui.scene, &entities, editor_ui.assets.lighting)
            {
                asset_status = format!("Autosave error: {e:#}");
            }
            autosave_at = Instant::now();
        }
        editor_ui.update_camera(delta_seconds as f32, mode);
        let (logical_width, logical_height) = window.size();
        let pixels_per_point = window.pixel_density();
        let runtime_debug = if mode == EngineMode::Playing {
            game.as_mut()
                .map(GameRuntime::debug_state)
                .transpose()?
                .unwrap_or_default()
        } else {
            RuntimeDebugState {
                console_lines: last_console.clone(),
                ..Default::default()
            }
        };
        let ui_start = Instant::now();
        let mut ui_frame = editor_ui.run(UiRunInput {
            manager: Some(&asset_manager),
            entities: &entities,
            mode,
            script_catalog: &script_catalog,
            asset_catalog: &asset_catalog,
            mesh_library: &mesh_library,
            asset_status: &asset_status,
            runtime_debug: &runtime_debug,
            profiler,
            logical_size: [logical_width, logical_height],
            pixels_per_point,
        })?;
        profiler.ui_ms = ui_start.elapsed().as_secs_f64() * 1000.;
        if let Some(text) = ui_frame.clipboard_text.take() {
            clipboard
                .set_clipboard_text(&text)
                .context("failed to copy selected text to the system clipboard")?;
        }
        if let Some(url) = ui_frame.open_url.take() {
            sdl3::url::open_url(&url).with_context(|| format!("failed to open hyperlink {url}"))?;
        }
        if let Some(agent) = &mut session {
            agent.poll(agent::State {
                inputs: &mut inputs,
                window: &mut window,
                ui: &mut editor_ui,
                frame: &mut ui_frame,
                mode,
                entities: &entities,
                scripts: &script_catalog,
                manager: &asset_manager,
                status: &asset_status,
                catalog: &asset_catalog,
                debug: &runtime_debug,
                mesh_library: &mesh_library,
            });
        }
        renderer.set_camera(editor_ui.camera());
        let [view_width, view_height] = renderer.viewport(&ui_frame).size();
        let mut operation = None;
        if std::mem::take(&mut stop_after_error) {
            ui_frame.commands.insert(0, UiCommand::StopPlay);
        }
        for command in ui_frame.commands.drain(..) {
            match command {
                UiCommand::ImportRig(key) if mode == EngineMode::Editor => {
                    let next = entities.iter().map(|e| e.id + 1).max().unwrap_or_default();
                    match blender::instantiate(&asset_manager, &key, next) {
                        Ok(rig) => {
                            record_undo_snapshot(
                                &entities,
                                &mut undo_history,
                                &mut redo_history,
                                &mut last_history_edit,
                                None,
                            );
                            entities.extend(rig);
                            editor_ui.select(Some(next + 2));
                            editor_ui.timeline.open = true;
                            asset_status = format!("Inserted {key}");
                        }
                        Err(e) => {
                            asset_status = format!("Rig import: {e:#}");
                            if let Some(a) = &mut session {
                                a.failed(&asset_status);
                            }
                        }
                    }
                }
                UiCommand::OpenRig => editor_ui.timeline.open = true,
                UiCommand::SelectTerrain(id) => editor_ui.select(Some(id)),
                UiCommand::Status(text) => asset_status = text,
                UiCommand::Scene(op) if mode == EngineMode::Editor => operation = Some(op),
                UiCommand::Widget(id, key, value) => {
                    if let Some(runtime) = game.as_mut() {
                        runtime.widget(id, &key, &value)?;
                    }
                }
                UiCommand::Click(id, key) => {
                    if let Some(runtime) = game.as_mut() {
                        runtime.click(id, &key)?;
                    }
                }
                UiCommand::SaveAnimation(name, clip) if mode == EngineMode::Editor => {
                    asset_status = match asset_manager
                        .save_animation(&name, &clip)
                        .and_then(|_| asset_manager.catalog())
                    {
                        Ok(catalog) => {
                            asset_catalog = catalog;
                            format!("Saved {name}")
                        }
                        Err(err) => {
                            if let Some(agent) = &mut session {
                                agent.failed(&err.to_string());
                            }
                            format!("Cannot save {name} · {err:#}")
                        }
                    };
                }
                UiCommand::SaveGraph(name, g, create) if mode == EngineMode::Editor => {
                    let saved = (|| -> Result<()> {
                        asset_manager.save_graph(&name, &g, create)?;
                        asset_catalog = asset_manager.catalog()?;
                        for (path, m) in &asset_catalog.materials {
                            if m.maps.values().any(|v| v == &name) {
                                renderer.install_material(
                                    path,
                                    renderer.prepare_material(&asset_manager, path, m)?,
                                );
                            }
                        }
                        editor_ui.studio.saved(&name);
                        Ok(())
                    })();
                    asset_status = match saved {
                        Ok(()) => format!("Saved {name}"),
                        Err(e) => {
                            if let Some(agent) = &mut session {
                                agent.failed(&e.to_string());
                            }
                            format!("Image error: {e:#}")
                        }
                    };
                }
                UiCommand::TransformSelection(id, batch) if mode == EngineMode::Editor => {
                    record_undo_snapshot(
                        &entities,
                        &mut undo_history,
                        &mut redo_history,
                        &mut last_history_edit,
                        Some(id),
                    );
                    entities = batch;
                }
                UiCommand::ExportBoolean(id) if mode == EngineMode::Editor => {
                    if let Some(e) = entities.iter().find(|e| e.id == id) {
                        asset_status =
                            match csg::export(&asset_manager, e, !editor_ui.scene.is_empty()) {
                                Ok(key) => {
                                    mesh_library.insert(
                                        format!("asset:{key}"),
                                        geometry::load_mesh(&asset_manager.resolve(&key)?)?,
                                    );
                                    asset_catalog = asset_manager.catalog()?;
                                    format!("Saved {key}")
                                }
                                Err(err) => format!("Export failed: {err:#}"),
                            };
                    }
                }
                UiCommand::DeleteAsset(path) if mode == EngineMode::Editor => {
                    asset_status =
                        match asset_manager.delete_asset(&path, &entities, &asset_catalog) {
                            Ok(()) => {
                                mesh_library.remove(&format!("asset:{path}"));
                                asset_catalog = asset_manager.catalog()?;
                                renderer.invalidate_imports();
                                skins = Default::default();
                                renderer.clear_materials();
                                let lighting = editor_ui.assets.lighting;
                                editor_ui.assets = Default::default();
                                editor_ui.assets.lighting = lighting;
                                format!("Deleted {path}")
                            }
                            Err(err) => format!("Delete failed: {err:#}"),
                        }
                }
                UiCommand::Boolean(op, ids) if mode == EngineMode::Editor => {
                    match csg::apply(&entities, &ids, op, &mesh_library) {
                        Ok(edit) => {
                            record_undo_snapshot(
                                &entities,
                                &mut undo_history,
                                &mut redo_history,
                                &mut last_history_edit,
                                None,
                            );
                            asset_status = if let Some((key, mesh)) = edit.asset {
                                let count = mesh.indices.len() / 3;
                                mesh_library.insert(key, mesh);
                                format!("Boolean · {count} triangles")
                            } else {
                                "Separated source meshes".into()
                            };
                            entities = edit.scene;
                            editor_ui.select_many(edit.selected);
                        }
                        Err(err) => {
                            asset_status = format!("Boolean failed: {err:#}");
                            if let Some(a) = &mut session {
                                a.failed(&asset_status);
                            }
                        }
                    }
                }
                UiCommand::ReplaceScene(batch) if mode == EngineMode::Editor => {
                    if let Err(e) = project::validate(&batch) {
                        asset_status = format!("Edit failed: {e:#}");
                        continue;
                    }
                    record_undo_snapshot(
                        &entities,
                        &mut undo_history,
                        &mut redo_history,
                        &mut last_history_edit,
                        None,
                    );
                    entities = batch;
                }
                UiCommand::SavePrefab(id, path) if mode == EngineMode::Editor => {
                    asset_status = match project::save_prefab(&asset_manager, &path, &entities, id)
                        .and_then(|_| asset_manager.catalog())
                    {
                        Ok(c) => {
                            asset_catalog = c;
                            format!("Saved {path}")
                        }
                        Err(e) => format!("Prefab error: {e:#}"),
                    }
                }
                UiCommand::Instantiate(path) if mode == EngineMode::Editor => {
                    match project::prefab(&asset_manager, &path) {
                        Ok(file) => {
                            let root = file
                                .iter()
                                .find(|e| e.components.parent.is_none())
                                .expect("validated prefab root");
                            let next = entities.iter().map(|e| e.id + 1).max().unwrap_or_default();
                            let batch = ui::duplicate(&file, root, next);
                            if let Err(err) = csg::register(&batch, &mut mesh_library) {
                                asset_status = format!("Prefab error: {err:#}");
                                continue;
                            }
                            if batch.iter().any(|e| {
                                e.mesh_kind
                                    .as_ref()
                                    .is_some_and(|k| !mesh_library.contains_key(k))
                            }) {
                                asset_status = "Prefab has missing meshes".into();
                                continue;
                            }
                            record_undo_snapshot(
                                &entities,
                                &mut undo_history,
                                &mut redo_history,
                                &mut last_history_edit,
                                None,
                            );
                            entities.extend(batch);
                            editor_ui.select(Some(next));
                        }
                        Err(e) => asset_status = format!("Prefab error: {e:#}"),
                    }
                }
                UiCommand::Insert(batch) if mode == EngineMode::Editor => {
                    record_undo_snapshot(
                        &entities,
                        &mut undo_history,
                        &mut redo_history,
                        &mut last_history_edit,
                        None,
                    );
                    entities.extend(batch);
                }
                UiCommand::StartPlay if mode == EngineMode::Editor => {
                    let (runtime, runtime_entities) = match GameRuntime::start(
                        &script_path,
                        &entities,
                        &mesh_library,
                        [view_width, view_height],
                        &editor_ui.scene,
                        &editor_ui.preferences.current(),
                        window_info(&window),
                    ) {
                        Ok(state) => state,
                        Err(error) => {
                            asset_status = format!("Play error: {error:#}");
                            eprintln!("{asset_status}");
                            if let Some(agent) = &mut session {
                                agent.failed(&asset_status);
                            }
                            continue;
                        }
                    };
                    if let Err(err) = renderer.prewarm(&asset_manager, &asset_catalog.shaders) {
                        asset_status = format!("Shader warm-up failed: {err:#}");
                        eprintln!("{asset_status}");
                    }
                    switched = false;
                    return_scene = Some((editor_ui.scene.clone(), editor_ui.assets.lighting));
                    editor_ui.studio = Default::default();
                    editor_snapshot = Some(entities.clone());
                    last_console.clear();
                    game = Some(runtime);
                    inputs.extend(controllers.keys().map(
                        |id| serde_json::json!({"kind":"Connected","code":format!("Pad.{id}")}),
                    ));
                    entities = runtime_entities;
                    mode = EngineMode::Playing;
                }
                UiCommand::StopPlay if mode == EngineMode::Playing => {
                    if let Some(mut runtime) = game.take() {
                        window.set_title("Aghari Engine")?;
                        if let Some(((w, h), full, maximized)) = saved_window.take() {
                            window.set_fullscreen(full)?;
                            window.set_size(w, h)?;
                            if maximized {
                                window.maximize();
                            }
                        }
                        let runtime_scene = runtime.shutdown().and_then(|()| runtime.snapshot());
                        last_console = runtime.debug_state()?.console_lines;
                        let mut saved_editor_scene = editor_snapshot
                            .take()
                            .context("play mode has no saved editor scene")?;
                        match runtime_scene {
                            Ok(scene) if !switched => {
                                preserve_script_properties(&mut saved_editor_scene, &scene)
                            }
                            Ok(_) => {}
                            Err(error) => {
                                asset_status =
                                    format!("Restored editor after script error: {error:#}");
                                eprintln!("{asset_status}");
                                if let Some(agent) = &mut session {
                                    agent.failed(&asset_status);
                                }
                            }
                        }
                        if let Some((name, lighting)) = return_scene.take() {
                            editor_ui.assets.lighting = lighting;
                            if switched {
                                let scope = project::Scope::prepare(&name, &saved_editor_scene)?;
                                scope.install(&mut renderer)?;
                                mixer = audio::Mixer::default();
                                asset_manager = scope.assets;
                                asset_catalog = scope.catalog;
                                mesh_library = scope.meshes;
                                editor_ui.scene_input = name.clone();
                                editor_ui.scene = name;
                                editor_ui.select(None);
                            }
                            editor_ui.studio = Default::default();
                            asset_manager.graphs.clear();
                            renderer.remove_runtime_images();
                        }
                        refresh_script_properties(&mut saved_editor_scene, &script_catalog);
                        entities = saved_editor_scene;
                    }
                    mode = EngineMode::Editor;
                }
                UiCommand::AddEntity(entity) if mode == EngineMode::Editor => {
                    record_undo_snapshot(
                        &entities,
                        &mut undo_history,
                        &mut redo_history,
                        &mut last_history_edit,
                        None,
                    );
                    if entity.is_camera && entity.camera.active {
                        for existing in &mut entities {
                            existing.camera.active = false;
                        }
                    }
                    entities.push(entity);
                }
                UiCommand::SaveMaterial(name, mat, create) if mode == EngineMode::Editor => {
                    asset_status = match mat
                        .validate(&asset_catalog)
                        .and_then(|()| renderer.prepare_material(&asset_manager, &name, &mat))
                        .and_then(|prepared| {
                            asset_manager.save_material(&name, &mat, create)?;
                            Ok(prepared)
                        }) {
                        Ok(prepared) => {
                            if let Some(id) = editor_ui.assets.saved(&name)
                                && let Some(index) = entities
                                    .iter()
                                    .position(|e| e.id == id && e.mesh_kind.is_some())
                            {
                                record_undo_snapshot(
                                    &entities,
                                    &mut undo_history,
                                    &mut redo_history,
                                    &mut last_history_edit,
                                    None,
                                );
                                entities[index].appearance.material = Some(name.clone());
                            }
                            renderer.install_material(&name, prepared);
                            asset_catalog.folders = asset_manager.folders()?;
                            asset_catalog.materials.insert(name.clone(), mat);
                            format!("Saved {name}")
                        }
                        Err(e) => {
                            if let Some(agent) = &mut session {
                                agent.failed(&e.to_string());
                            }
                            format!("Material error: {e:#}")
                        }
                    };
                }
                UiCommand::ExportCore(key) if mode == EngineMode::Editor => {
                    asset_status = match renderer::core::export(&asset_manager, &key) {
                        Ok(path) => {
                            asset_catalog = asset_manager.catalog()?;
                            format!("Edit {path} and restart to apply")
                        }
                        Err(e) => format!("Override not created: {e}"),
                    };
                }
                UiCommand::StaticSky(value) if mode == EngineMode::Editor => {
                    let result = (|| -> Result<()> {
                        let path = asset_manager.resolve("Core/static-sky.flag")?;
                        if value {
                            asset_manager.create_folder("Core")?;
                            std::fs::write(path, "static")?;
                        } else if path.try_exists()? {
                            std::fs::remove_file(path)?;
                        }
                        renderer.static_sky = value;
                        asset_catalog.folders = asset_manager.folders()?;
                        Ok(())
                    })();
                    asset_status = match result {
                        Ok(()) => if value { "Static sky" } else { "Scene clouds" }.into(),
                        Err(e) => format!("Sky settings: {e}"),
                    };
                }
                UiCommand::RemoveEmptyFolder(path) if mode == EngineMode::Editor => {
                    if asset_catalog.folders.contains(&path) {
                        asset_status = match std::fs::remove_dir(asset_manager.resolve(&path)?) {
                            Ok(()) => {
                                asset_catalog.folders.retain(|p| p != &path);
                                editor_ui.asset_folder.clear();
                                format!("Removed {path}")
                            }
                            Err(err) => format!("Cannot remove {path}: {err}"),
                        };
                    }
                }
                UiCommand::CreateAssetFolder(folder) if mode == EngineMode::Editor => {
                    asset_status = match asset_manager.create_folder(&folder) {
                        Ok(()) => {
                            asset_catalog.folders = asset_manager.folders()?;
                            format!("Created assets/{folder}")
                        }
                        Err(error) => format!("Folder creation failed: {error:#}"),
                    };
                }
                UiCommand::PickImportAsset(folder) if mode == EngineMode::Editor => {
                    let sender = asset_dialog_tx.clone();
                    let filters = [DialogFileFilter {
                        name: "Models, images, shaders, audio and materials",
                        pattern: "obj;gltf;glb;blend;png;jpg;jpeg;wgsl;mat;ahimage;ahmotion;ahprefab;mp3;ogg;wav;flac;ttf;otf;woff2",
                    }];
                    show_open_file_dialog(
                        &filters,
                        Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("out/assets")),
                        true,
                        &window,
                        Box::new(move |result, _| {
                            let result = match result {
                                Ok(paths) => Ok((paths, folder)),
                                Err(DialogError::Canceled) => return,
                                Err(error) => Err(error.to_string()),
                            };
                            if let Err(error) = sender.send(result) {
                                eprintln!("Failed to deliver asset dialog result: {error}");
                            }
                        }),
                    )
                    .map_err(|error| {
                        anyhow::anyhow!("failed to open asset file dialog: {error}")
                    })?;
                }
                UiCommand::DeleteEntity(id) if mode == EngineMode::Editor => {
                    if entities.iter().any(|entity| entity.id == id) {
                        record_undo_snapshot(
                            &entities,
                            &mut undo_history,
                            &mut redo_history,
                            &mut last_history_edit,
                            None,
                        );
                    }
                    let removed = project::descendants(&entities, id);
                    entities.retain(|e| !removed.contains(&e.id));
                }
                UiCommand::UpdateEntity(updated) if mode == EngineMode::Editor => {
                    if entities.iter().any(|entity| entity.id == updated.id) {
                        record_undo_snapshot(
                            &entities,
                            &mut undo_history,
                            &mut redo_history,
                            &mut last_history_edit,
                            Some(updated.id),
                        );
                    }
                    if updated.is_camera && updated.camera.active {
                        for e in &mut entities {
                            e.camera.active = false;
                        }
                    }
                    ui::apply_update(&mut entities, updated);
                }
                UiCommand::Undo if mode == EngineMode::Editor => {
                    undo_scene(&mut entities, &mut undo_history, &mut redo_history);
                    last_history_edit = None;
                }
                UiCommand::Redo if mode == EngineMode::Editor => {
                    redo_scene(&mut entities, &mut undo_history, &mut redo_history);
                    last_history_edit = None;
                }
                UiCommand::UpdateEntity(updated) if mode == EngineMode::Playing => {
                    if let Some(runtime) = game.as_mut() {
                        runtime.set_entity_state(&updated)?;
                        if let Some(entity) =
                            entities.iter_mut().find(|entity| entity.id == updated.id)
                        {
                            *entity = updated;
                        }
                    }
                }
                UiCommand::SetViewportDebug {
                    show_wireframe,
                    show_normals,
                    show_colliders,
                } if mode == EngineMode::Playing => {
                    if let Some(runtime) = game.as_mut() {
                        runtime.set_viewport_debug(show_wireframe, show_normals, show_colliders)?;
                    }
                }
                UiCommand::ExecuteConsole(line) if mode == EngineMode::Playing => {
                    if let Some(runtime) = game.as_mut() {
                        runtime.execute_console(&line)?;
                    }
                }
                _ => {}
            }
        }

        let transition = game.as_mut().and_then(|g| g.request.take());
        if let Some(op) = operation.or_else(|| {
            transition
                .as_ref()
                .map(|t| project::Operation::Open(t.name.clone()))
        }) {
            use project::Operation::*;
            let result = (|| -> Result<()> {
                let (name, mut file) = match op {
                    Save(name) => {
                        if editor_ui.scene == name {
                            return project::save(
                                &name,
                                &entities,
                                editor_ui.assets.lighting,
                                false,
                            );
                        }
                        asset_manager.copy_local_to(&name)?;
                        let scope = project::Scope::prepare(&name, &entities)?;
                        project::save(&name, &entities, editor_ui.assets.lighting, true)?;
                        scope.install(&mut renderer)?;
                        asset_manager = scope.assets;
                        asset_catalog = scope.catalog;
                        mesh_library = scope.meshes;
                        editor_ui.scene_input = name.clone();
                        editor_ui.scene = name;
                        return Ok(());
                    }
                    New(name) => {
                        let lighting = material::Lighting {
                            aa: editor_ui.preferences.aa,
                            ..Default::default()
                        };
                        project::save(&name, &[], lighting, true)?;
                        (
                            name,
                            project::SceneFile {
                                lighting,
                                ..Default::default()
                            },
                        )
                    }
                    Recover(name) => {
                        let file = project::recover(&name)?;
                        (name, file)
                    }
                    Open(name) => {
                        let file = project::load(&name)?;
                        (name, file)
                    }
                };
                refresh_script_properties(&mut file.entities, &script_catalog);
                let scope = project::Scope::prepare(&name, &file.entities)?;
                scope.install(&mut renderer)?;
                mixer = audio::Mixer::default();
                if let (Some(t), Some(runtime)) = (&transition, game.as_mut()) {
                    runtime.switch(t, &file.entities, &scope.meshes)?;
                    switched = true;
                } else {
                    undo_history.clear();
                    redo_history.clear();
                    last_history_edit = None;
                }
                asset_manager = scope.assets;
                asset_catalog = scope.catalog;
                mesh_library = scope.meshes;
                entities = file.entities;
                editor_ui.reset_scene(name, file.lighting);
                Ok(())
            })();
            asset_status = match result {
                Ok(()) => {
                    if game.is_none() {
                        editor_ui.preferences.remember(&editor_ui.scene);
                        autosave_at = Instant::now();
                    }
                    format!("Scene · {}", editor_ui.scene)
                }
                Err(error) => {
                    let msg = format!("Scene error: {error:#}");
                    eprintln!("{msg}");
                    if transition.is_none()
                        && let Some(agent) = &mut session
                    {
                        agent.failed(&msg);
                    }
                    if let Some(g) = game.as_mut() {
                        g.failure(&msg)?;
                    }
                    msg
                }
            };
        }
        let script_update_started = Instant::now();
        if mode == EngineMode::Playing
            && let Some(runtime) = game.as_mut()
        {
            runtime.set_resolution(view_width, view_height)?;
            runtime.window_info(window_info(&window));
            runtime.input(&inputs)?;
            runtime.update_scripts(delta_seconds)?;
        }
        profiler.script_update_ms = script_update_started.elapsed().as_secs_f64() * 1000.0;

        let scene_snapshot_started = Instant::now();
        if mode == EngineMode::Playing
            && let Some(runtime) = game.as_mut()
        {
            match runtime.snapshot_scene() {
                Ok(snapshot) => entities = snapshot,
                Err(error) => {
                    // Render the last valid frame and use the normal Stop path to
                    // restore the pre-Play scene, asset scope and lighting.
                    asset_status = format!("Invalid Play state: {error:#}");
                    eprintln!("{asset_status}");
                    stop_after_error = true;
                    if let Some(agent) = &mut session {
                        agent.failed(&asset_status);
                    }
                }
            }
        }
        let requested = game
            .as_ref()
            .map_or((false, true), |g| (g.controls.locked, g.controls.visible));
        if requested != mouse_state {
            sdl.mouse().set_relative_mouse_mode(&window, requested.0);
            sdl.mouse().show_cursor(requested.1);
            mouse_state = requested;
        }
        if let Some(g) = game.as_mut() {
            if g.controls.fullscreen.is_some() || g.controls.size.is_some() {
                saved_window.get_or_insert_with(|| {
                    (
                        window.size(),
                        !matches!(window.fullscreen_state(), sdl3::video::FullscreenType::Off),
                        window.is_maximized(),
                    )
                });
            }
            if let Some(value) = g.controls.fullscreen.take()
                && let Err(e) = window.set_fullscreen(value)
            {
                g.failure(&format!("Fullscreen: {e}"))?;
            }
            if let Some([w, h]) = g.controls.size.take()
                && let Err(e) = window.set_size(w, h)
            {
                g.failure(&format!("Window size: {e}"))?;
            }
            if let Some(title) = g.controls.title.take()
                && let Err(e) = window.set_title(&title)
            {
                g.failure(&format!("Window title: {e}"))?;
            }
            if let Some(text) = g.controls.clipboard.take()
                && let Err(e) = clipboard.set_clipboard_text(&text)
            {
                g.failure(&format!("Clipboard: {e}"))?;
            }
            for (id, low, high, ms) in std::mem::take(&mut g.controls.rumble) {
                if let Some(pad) = controllers.get_mut(&id.into()) {
                    if let Err(e) = pad.set_rumble(low, high, ms) {
                        g.failure(&format!("Rumble failed: {e}"))?;
                    }
                } else {
                    g.failure(&format!("Pad.{id} is disconnected"))?;
                }
            }
        }
        if let Some(g) = game.as_mut()
            && g.graphs != asset_manager.graphs
        {
            asset_manager.graphs = g.graphs.clone();
            editor_ui.studio.clear_images();
            editor_ui.assets.thumbnails = Default::default();
            renderer.remove_runtime_images();
        }
        profiler.scene_snapshot_ms = scene_snapshot_started.elapsed().as_secs_f64() * 1000.0;

        if mode == EngineMode::Playing
            && let Some(camera) = scene_camera(&entities)
        {
            renderer.set_camera(camera);
        }
        if let Some(runtime) = game.as_mut() {
            match mixer.sync(&asset_manager, &entities) {
                Ok(ids) if !ids.is_empty() => runtime.audio_ended(&ids)?,
                Err(e) => {
                    asset_status = format!("Audio error {e:#}");
                }
                _ => {}
            }
        } else {
            mixer = audio::Mixer::default();
        }
        let mut lighting = editor_ui.assets.lighting;
        renderer.render_size = game
            .as_ref()
            .and_then(|runtime| runtime.controls.render_size);
        if let Some(runtime) = game.as_mut() {
            if let Some(change) = runtime.controls.post.take()
                && let Err(error) = renderer.set_post_process(change.source, change.params)
            {
                runtime.failure(&format!("Post-process error {error:#}"))?;
            }
        } else {
            renderer.clear_post_process();
        }
        editor_materials.clear();
        let mut render_items;
        let staged = editor_ui.animation_scene(&entities, mode);
        let draw_entities = staged.as_deref().unwrap_or(&entities);
        if mode == EngineMode::Editor
            && !editor_ui.studio.active()
            && let Some((item, preset, material)) = editor_ui.assets.preview()
        {
            renderer.set_camera(renderer::EngineCamera {
                position: [0., 0., -5.],
                ..Default::default()
            });
            lighting = preset;
            editor_materials.insert("runtime:preview.mat".to_owned(), material);
            render_items = vec![item];
            ui_frame.selected_entity_id = None;
        } else {
            render_items = render_items_for_scene(draw_entities);
            if let Err(e) = skins.apply(
                &asset_manager,
                draw_entities,
                &mesh_library,
                &mut render_items,
            ) {
                asset_status = format!("Skin error: {e:#}");
            }
            terrain_cache.append(
                draw_entities,
                &mut render_items,
                &mut renderer,
                &asset_manager,
                &asset_catalog,
                &mut editor_materials,
            )?;
            renderer::overlay::project(draw_entities, &mut render_items);
        }
        let streaming =
            editor_ui.assets.lighting.streaming && game.as_ref().is_none_or(|g| g.streaming);
        renderer.sync_feeds(draw_entities);
        let particle_scene = if editor_ui.assets.editing_material() && mode == EngineMode::Editor {
            &[][..]
        } else {
            draw_entities
        };
        renderer.sync_particles(
            particle_scene,
            &mesh_library,
            game.is_none().then_some(delta_seconds as f32),
            lighting.aa == material::AntiAliasing::Msaa,
        );
        let shaders = game.as_ref().map_or(&editor_materials, |g| &g.shaders);
        let mut combined = std::borrow::Cow::Borrowed(shaders);
        if game.is_some() && !editor_materials.is_empty() {
            combined.to_mut().extend(editor_materials.clone());
        }
        for e in particle_scene {
            if let Some(s) = &e.components.particles
                && !s.cleared
                && project::visible(particle_scene, e)
            {
                combined
                    .to_mut()
                    .insert(format!("runtime:particles:{}.mat", e.id), s.material());
                if let Some(time) = renderer.particle_time(e.id) {
                    editor_ui.particle_time(e.id, time);
                }
                if s.emission_shape == "Mesh"
                    && !mesh_library.contains_key(&s.emission_mesh)
                    && !mesh_library.contains_key(&format!("asset:{}", s.emission_mesh))
                {
                    let message =
                        format!("Missing emission mesh {} for {}", s.emission_mesh, e.name);
                    if asset_status != message {
                        eprintln!("{message}");
                    }
                    asset_status = message;
                }
            }
        }
        let materials_start = Instant::now();
        if let Err(e) = renderer.stream_materials(
            &asset_manager,
            &asset_catalog,
            &render_items,
            streaming,
            &combined,
        ) {
            let message = format!("Material error {e:#}");
            if message != asset_status
                && let Some(g) = game.as_mut()
            {
                g.failure(&message)?;
            }
            asset_status = message;
        } else if asset_status.starts_with("Material error ") {
            asset_status.clear();
        }
        profiler.material_ms = materials_start.elapsed().as_secs_f64() * 1000.;
        if Instant::now() >= next_animation {
            renderer.animate(timer.elapsed().as_secs_f32(), &render_items);
            next_animation = Instant::now() + Duration::from_millis(33);
        }
        profiler.renderable_entities = render_items.len();
        renderer.stream_assets(&mesh_library, &mut render_items, streaming)?;
        let bodies = entities
            .iter()
            .filter(|e| project::visible(&entities, e))
            .filter_map(|e| {
                let b = e.components.body.as_ref()?;
                if b.sensor || b.mode == "Static" {
                    return None;
                }
                let [x, y, z] = e.transform.position;
                let r = b
                    .size
                    .iter()
                    .zip(e.transform.scale)
                    .map(|(a, s)| a * s.abs() * 0.5)
                    .fold(0., f32::max);
                Some([x, y, z, r])
            })
            .take(16)
            .collect::<Vec<_>>();
        let render_start = Instant::now();
        let presented = renderer.render(
            &render_items,
            ui_frame,
            &bodies,
            draw_entities,
            lighting,
            session.as_ref().and_then(|a| a.capture.as_ref()),
        )?;
        profiler.render_ms = render_start.elapsed().as_secs_f64() * 1000.;
        profiler.entities = entities.len();
        profiler.mesh_draws = renderer.mesh_draws;
        profiler.particle_slots = renderer.particle_slots();
        profiler.frame_ms = frame_started.elapsed().as_secs_f64() * 1000.0;
        if let Some(agent) = &mut session {
            agent.finish(profiler, presented);
            if agent.quit {
                running = false;
            }
        } else if game.is_none() {
            let hz = if !window.has_input_focus() {
                12.
            } else if last_input.elapsed() > Duration::from_secs(2) && !editor_ui.timeline.playing {
                30.
            } else {
                60.
            };
            std::thread::sleep(
                Duration::from_secs_f64(1. / hz).saturating_sub(frame_started.elapsed()),
            );
        }
    }

    if let Some(mut runtime) = game {
        runtime.shutdown()?;
    }
    editor_ui.save_layout()?;
    Ok(())
}

fn window_info(window: &sdl3::video::Window) -> script::WindowInfo {
    let (width, height) = window.size();
    script::WindowInfo {
        width,
        height,
        pixel_density: window.pixel_density(),
        focused: window.has_input_focus(),
        minimized: window.is_minimized(),
        maximized: window.is_maximized(),
        fullscreen: !matches!(window.fullscreen_state(), sdl3::video::FullscreenType::Off),
    }
}

fn preserve_script_properties(editor_scene: &mut [SceneEntity], runtime_scene: &[SceneEntity]) {
    for editor_entity in editor_scene {
        let Some(runtime_entity) = runtime_scene
            .iter()
            .find(|candidate| candidate.id == editor_entity.id)
        else {
            continue;
        };
        for editor_script in &mut editor_entity.scripts {
            if let Some(runtime_script) = runtime_entity
                .scripts
                .iter()
                .find(|candidate| candidate.name == editor_script.name)
            {
                editor_script.properties = runtime_script.properties.clone();
            }
        }
    }
}

fn refresh_script_properties(entities: &mut [SceneEntity], catalog: &[SceneScript]) {
    for entity in entities {
        for attached in &mut entity.scripts {
            let Some(definition) = catalog
                .iter()
                .find(|candidate| candidate.name == attached.name)
            else {
                continue;
            };
            attached.properties = definition
                .properties
                .iter()
                .map(|default| {
                    attached
                        .properties
                        .iter()
                        .find(|existing| {
                            existing.name == default.name
                                && existing.property_type == default.property_type
                        })
                        .map(|p| crate::script::SceneProperty {
                            value: p.value.clone(),
                            ..default.clone()
                        })
                        .unwrap_or_else(|| default.clone())
                })
                .collect();
        }
    }
}

fn scene_camera(entities: &[SceneEntity]) -> Option<renderer::EngineCamera> {
    let camera = entities
        .iter()
        .find(|e| e.is_camera && e.camera.active && project::visible(entities, e))?
        .camera;
    Some(camera_view(camera))
}
fn camera_view(camera: script::CameraSettings) -> renderer::EngineCamera {
    renderer::EngineCamera {
        position: camera.position,
        near: camera.near,
        far: camera.far,
        orthographic_size: camera.orthographic_size,
        yaw: camera.rotation[1],
        pitch: -camera.rotation[0],
        roll: camera.rotation[2],
        vertical_fov_radians: camera.fov.to_radians(),
        ortho: camera.mode == script::Projection::Orthographic,
    }
}

fn render_items_for_scene(entities: &[SceneEntity]) -> Vec<EngineRenderItem> {
    let mut items = Vec::new();
    for entity in entities.iter().filter(|entity| {
        !entity.components.decal
            && entity.appearance.visible
            && entity.appearance.opacity > 0.
            && project::visible(entities, entity)
    }) {
        let Some(mesh_kind) = &entity.mesh_kind else {
            continue;
        };
        let instances = entity
            .components
            .instances
            .as_deref()
            .unwrap_or(std::slice::from_ref(&entity.transform));
        let mut push = |appearance: script::Appearance| {
            for &transform in instances {
                items.push(EngineRenderItem {
                    layer: None,
                    decal: false,
                    id: entity.id,
                    mesh_kind: if entity.mesh_data.is_some() {
                        format!("runtime:{}", entity.id)
                    } else {
                        mesh_kind.clone()
                    },
                    mesh_data: entity.mesh_data.clone(),
                    appearance: appearance.clone(),
                    transform,
                });
            }
        };
        let mut base = entity.appearance.clone();
        let sections = std::mem::take(&mut base.submeshes);
        if sections.is_empty() {
            push(base);
        }
        for part in sections {
            push(script::Appearance {
                material: part.material.or_else(|| entity.appearance.material.clone()),
                section: Some([part.start, part.count]),
                submeshes: vec![],
                ..entity.appearance.clone()
            });
        }
    }
    items
}

fn record_undo_snapshot(
    entities: &[SceneEntity],
    undo_history: &mut Vec<Vec<SceneEntity>>,
    redo_history: &mut Vec<Vec<SceneEntity>>,
    last_history_edit: &mut Option<(u32, Instant)>,
    edited_entity: Option<u32>,
) {
    let now = Instant::now();
    let coalesce = edited_entity.is_some_and(|id| {
        last_history_edit.is_some_and(|(previous_id, previous_time)| {
            previous_id == id && now.duration_since(previous_time) < Duration::from_millis(500)
        })
    });
    if !coalesce {
        undo_history.push(entities.to_vec());
        if undo_history.len() > 500 {
            undo_history.remove(0);
        }
    }
    redo_history.clear();
    *last_history_edit = edited_entity.map(|id| (id, now));
}

fn undo_scene(
    entities: &mut Vec<SceneEntity>,
    undo_history: &mut Vec<Vec<SceneEntity>>,
    redo_history: &mut Vec<Vec<SceneEntity>>,
) -> bool {
    let Some(previous) = undo_history.pop() else {
        return false;
    };
    redo_history.push(std::mem::replace(entities, previous));
    true
}

fn redo_scene(
    entities: &mut Vec<SceneEntity>,
    undo_history: &mut Vec<Vec<SceneEntity>>,
    redo_history: &mut Vec<Vec<SceneEntity>>,
) -> bool {
    let Some(next) = redo_history.pop() else {
        return false;
    };
    undo_history.push(std::mem::replace(entities, next));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use script::{SceneProperty, SceneScript};

    #[test]
    fn stopping_play_preserves_attached_properties_but_not_runtime_entities() {
        let mut editor_scene = vec![SceneEntity {
            components: Default::default(),
            id: 7,
            name: "Editor Cube".to_owned(),
            enabled: true,
            mesh_kind: Some("cube".to_owned()),
            mesh_primitive: Some("cube".to_owned()),
            mesh_data: None,
            appearance: Default::default(),
            camera: Default::default(),
            is_camera: false,
            scripts: vec![SceneScript {
                name: "MeshRipple".to_owned(),
                properties: vec![SceneProperty {
                    options: Default::default(),
                    name: "amplitude".to_owned(),
                    property_type: "number".to_owned(),
                    value: serde_json::json!(0.18),
                }],
            }],
            transform: Default::default(),
        }];
        let runtime_scene = vec![
            SceneEntity {
                components: Default::default(),
                id: 7,
                name: "Editor Cube".to_owned(),
                enabled: true,
                mesh_kind: Some("cube".to_owned()),
                mesh_primitive: Some("cube".to_owned()),
                mesh_data: None,
                appearance: Default::default(),
                camera: Default::default(),
                is_camera: false,
                scripts: vec![SceneScript {
                    name: "MeshRipple".to_owned(),
                    properties: vec![SceneProperty {
                        options: Default::default(),
                        name: "amplitude".to_owned(),
                        property_type: "number".to_owned(),
                        value: serde_json::json!(0.25),
                    }],
                }],
                transform: Default::default(),
            },
            SceneEntity {
                components: Default::default(),
                id: 8,
                name: "Runtime Cube".to_owned(),
                enabled: true,
                mesh_kind: Some("cube".to_owned()),
                mesh_primitive: Some("cube".to_owned()),
                mesh_data: None,
                appearance: Default::default(),
                camera: Default::default(),
                is_camera: false,
                scripts: Vec::new(),
                transform: Default::default(),
            },
        ];

        preserve_script_properties(&mut editor_scene, &runtime_scene);

        assert_eq!(editor_scene.len(), 1);
        assert_eq!(
            editor_scene[0].scripts[0].properties[0].value,
            serde_json::json!(0.25)
        );
    }

    #[test]
    fn refreshing_script_defaults_preserves_matching_values_and_reconciles_properties() {
        let mut entities = vec![SceneEntity {
            components: Default::default(),
            id: 1,
            name: "Cube".to_owned(),
            enabled: true,
            mesh_kind: Some("cube".to_owned()),
            mesh_primitive: Some("cube".to_owned()),
            mesh_data: None,
            appearance: Default::default(),
            camera: Default::default(),
            is_camera: false,
            scripts: vec![SceneScript {
                name: "Spinner".to_owned(),
                properties: vec![
                    SceneProperty {
                        options: Default::default(),
                        name: "speed".to_owned(),
                        property_type: "number".to_owned(),
                        value: serde_json::json!(4.0),
                    },
                    SceneProperty {
                        options: Default::default(),
                        name: "removed".to_owned(),
                        property_type: "boolean".to_owned(),
                        value: serde_json::json!(true),
                    },
                ],
            }],
            transform: Default::default(),
        }];
        let catalog = vec![SceneScript {
            name: "Spinner".to_owned(),
            properties: vec![
                SceneProperty {
                    options: Default::default(),
                    name: "speed".to_owned(),
                    property_type: "number".to_owned(),
                    value: serde_json::json!(1.0),
                },
                SceneProperty {
                    options: Default::default(),
                    name: "enabled".to_owned(),
                    property_type: "boolean".to_owned(),
                    value: serde_json::json!(false),
                },
            ],
        }];

        refresh_script_properties(&mut entities, &catalog);

        let properties = &entities[0].scripts[0].properties;
        assert_eq!(properties.len(), 2);
        assert_eq!(properties[0].value, serde_json::json!(4.0));
        assert_eq!(properties[1].name, "enabled");
        assert_eq!(properties[1].value, serde_json::json!(false));
    }

    #[test]
    fn scene_history_undoes_and_redoes_edits() {
        let mut scene = Vec::new();
        let mut undo_history = Vec::new();
        let mut redo_history = Vec::new();
        let mut last_history_edit = None;
        record_undo_snapshot(
            &scene,
            &mut undo_history,
            &mut redo_history,
            &mut last_history_edit,
            None,
        );
        scene.push(SceneEntity {
            components: Default::default(),
            id: 1,
            name: "Cube".to_owned(),
            enabled: true,
            mesh_kind: Some("cube".to_owned()),
            mesh_primitive: Some("cube".to_owned()),
            mesh_data: None,
            appearance: Default::default(),
            camera: Default::default(),
            is_camera: false,
            scripts: Vec::new(),
            transform: Default::default(),
        });

        assert!(undo_scene(&mut scene, &mut undo_history, &mut redo_history));
        assert!(scene.is_empty());
        assert!(redo_scene(&mut scene, &mut undo_history, &mut redo_history));
        assert_eq!(scene[0].name, "Cube");
    }
}
