use super::*;

// Use a temporary parent at the active pivot. Every selected subtree is
// transformed once, even if its parent and child are both selected.
pub(super) fn transform_selection(
    all: &[SceneEntity],
    ids: &HashSet<u32>,
    active: &SceneEntity,
    next: &SceneEntity,
) -> Vec<SceneEntity> {
    let mut batch = all.to_vec();
    let temp = all
        .iter()
        .map(|e| e.id)
        .max()
        .unwrap_or_default()
        .saturating_add(1);
    if all.iter().any(|e| e.id == temp) {
        return batch;
    }
    let mut pivot = new_entity(temp, "Selection", None, false);
    pivot.transform = active.transform;
    for e in &mut batch {
        if !ids.contains(&e.id) {
            continue;
        }
        let mut ancestor = e.components.parent;
        while let Some(p) = ancestor {
            if ids.contains(&p) {
                break;
            }
            ancestor = all
                .iter()
                .find(|e| e.id == p)
                .and_then(|e| e.components.parent);
        }
        if ancestor.is_none() {
            e.components.parent = Some(temp);
        }
    }
    batch.push(pivot.clone());
    pivot.transform = next.transform;
    apply_update(&mut batch, pivot);
    batch.pop();
    for (e, old) in batch.iter_mut().zip(all) {
        e.components.parent = old.components.parent;
    }
    batch
}
#[test]
fn shared_pivot_avoids_double_transforms() {
    let a = new_entity(0, "parent", None, false);
    let mut b = new_entity(1, "child", None, false);
    b.components.parent = Some(0);
    b.transform.position[0] = 1.;
    let mut c = new_entity(2, "other", None, false);
    c.transform.position[0] = 2.;
    let mut next = a.clone();
    next.transform.position[0] = 3.;
    next.transform.scale = [2.; 3];
    let out = transform_selection(&[a.clone(), b, c], &HashSet::from([0, 1, 2]), &a, &next);
    assert_eq!(out[1].transform.position[0], 5.);
    assert_eq!(out[2].transform.position[0], 7.);
    assert_eq!(out[1].components.parent, Some(0));
}
pub(super) fn group(
    all: &[SceneEntity],
    ids: &HashSet<u32>,
    next: u32,
) -> Option<Vec<SceneEntity>> {
    let mut scene = all.to_vec();
    let roots = scene
        .iter()
        .filter(|e| {
            if !ids.contains(&e.id) {
                return false;
            }
            let mut p = e.components.parent;
            while let Some(id) = p {
                if ids.contains(&id) {
                    return false;
                }
                p = all
                    .iter()
                    .find(|e| e.id == id)
                    .and_then(|p| p.components.parent);
            }
            true
        })
        .map(|e| e.id)
        .collect::<HashSet<_>>();
    let mut selected = scene.iter_mut().filter(|e| roots.contains(&e.id));
    let first = selected.next()?;
    let mut g = new_entity(next, "Group", None, false);
    g.components.group = true;
    g.components.parent = first.components.parent;
    let mut sum = first.transform.position;
    first.components.parent = Some(next);
    for e in selected {
        if e.components.parent != g.components.parent {
            g.components.parent = None;
        }
        e.components.parent = Some(next);
        for (s, v) in sum.iter_mut().zip(e.transform.position) {
            *s += v;
        }
    }
    g.transform.position = sum.map(|v| v / roots.len() as f32);
    scene.push(g);
    Some(scene)
}
pub(super) fn ungroup(all: &[SceneEntity], id: u32) -> Option<Vec<SceneEntity>> {
    let group = all.iter().find(|e| e.id == id && e.components.group)?;
    let mut scene = all
        .iter()
        .filter(|e| e.id != id)
        .cloned()
        .collect::<Vec<_>>();
    for e in &mut scene {
        if e.components.parent == Some(id) {
            e.components.parent = group.components.parent;
        }
    }
    Some(scene)
}
pub(super) fn choose(
    id: Option<u32>,
    selected: &mut Option<u32>,
    set: &mut HashSet<u32>,
    extend: bool,
) {
    if !extend {
        set.clear();
    } else if let Some(old) = *selected {
        set.insert(old);
    }
    if let Some(id) = id
        && (!extend || !set.remove(&id))
    {
        set.insert(id);
        *selected = Some(id);
    } else {
        *selected = set.iter().copied().min();
    }
}

pub(super) fn marquee(
    ctx: &EguiContext,
    viewport: Rect,
    camera: EngineCamera,
    entities: &[SceneEntity],
    selected: &mut Option<u32>,
    set: &mut HashSet<u32>,
) -> bool {
    let key = Id::unique("marquee");
    let (shift, pressed, down, release, origin, p) = ctx.input(|i| {
        (
            i.modifiers.shift,
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.press_origin(),
            i.pointer.interact_pos(),
        )
    });
    let mut start = ctx.data(|d| d.get_temp::<Pos2>(key));
    if pressed
        && start.is_none()
        && shift
        && !ctx.is_pointer_over_egui()
        && let Some(a) = origin.filter(|p| viewport.contains(*p))
    {
        start = Some(a);
        ctx.data_mut(|d| d.insert_temp(key, a));
    }
    if release || !down {
        ctx.data_mut(|d| d.remove::<Pos2>(key));
    }
    if let (Some(a), Some(b)) = (start, p)
        && a.distance(b) > 5.
    {
        let r = Rect::from_two_pos(a, b).intersect(viewport);
        let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, key));
        painter.rect_filled(r, 0., Color32::from_rgba_unmultiplied(55, 150, 240, 40));
        painter.rect_stroke(r, 0., (1., BLUE), egui::StrokeKind::Inside);
        if release {
            for e in entities {
                if !e.components.folder
                    && crate::project::visible(entities, e)
                    && project_to_viewport(e.transform.position, camera, viewport)
                        .is_some_and(|(p, _)| r.contains(p))
                {
                    set.insert(e.id);
                    *selected = Some(e.id);
                }
            }
        }
        return true;
    }
    false
}
pub(super) fn snap(
    target: &mut SceneEntity,
    pointer: Pos2,
    viewport: Rect,
    camera: EngineCamera,
    all: &[SceneEntity],
    library: &HashMap<String, MeshData>,
    vertex: bool,
) {
    let dir = viewport_ray(pointer, viewport, camera);
    let exclude = crate::project::descendants(all, target.id);
    let mut best = f32::INFINITY;
    for e in all
        .iter()
        .filter(|e| !exclude.contains(&e.id) && crate::project::visible(all, e))
    {
        let mesh = e
            .mesh_data
            .as_deref()
            .or_else(|| e.mesh_kind.as_deref().and_then(|k| library.get(k)));
        if vertex {
            if let Some(m) = mesh {
                for v in &m.vertices {
                    let t = e.transform;
                    let local = std::array::from_fn(|i| v.position[i] * t.scale[i]);
                    let rotated = rotate_euler(local, t.rotation);
                    let world = std::array::from_fn(|i| rotated[i] + t.position[i]);
                    if let Some((screen, z)) = project_to_viewport(world, camera, viewport) {
                        let d = screen.distance(pointer);
                        if d < 25. && d + z * 0.0001 < best {
                            best = d + z * 0.0001;
                            target.transform.position = world;
                        }
                    }
                }
            }
        } else {
            let hit = if let Some(t) = &e.components.terrain {
                t.hit(camera.position, dir, e.transform).map(|p| p.0)
            } else {
                mesh.and_then(|m| ray_mesh_distance(camera.position, dir, e.transform, m))
            };
            if let Some(d) = hit
                && d < best
            {
                best = d;
                target.transform.position =
                    std::array::from_fn(|i| camera.position[i] + d * dir[i]);
            }
        }
    }
}
pub(super) fn palette(
    ctx: &EguiContext,
    query: &mut String,
    action: &mut Option<Action>,
    commands: &mut Vec<UiCommand>,
    prefs: &mut crate::preferences::Preferences,
) {
    let id = Id::unique("commands");
    let open = ctx.input(|i| prefs.pressed(i, "Ctrl+Space")) && !ctx.egui_wants_keyboard_input();
    if open {
        query.clear();
        egui::Popup::open_id(ctx, id);
    }
    let pos = ctx.content_rect().center_top() + Vec2::new(-192., 75.);
    egui::Popup::new(id, ctx.clone(), pos, egui::LayerId::background())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .open_memory(None)
        .width(385.)
        .show(|ui| {
            ui.strong("Commands");
            let text = ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text("Find an action")
                    .desired_width(355.),
            );
            if open {
                text.request_focus();
            }
            let mut enter = ui.input(|i| i.key_pressed(Key::Enter));
            for (label, icon, a) in [
                ("Frame selection", Icon::Camera, Some(Action::Focus)),
                ("Duplicate", Icon::Copy, Some(Action::Duplicate)),
                ("Rename", Icon::Inspector, Some(Action::Rename)),
                ("Group selection", Icon::Group, Some(Action::Group)),
                ("Ungroup", Icon::Folder, Some(Action::Ungroup)),
                (
                    "Toggle visibility",
                    Icon::Viewport,
                    Some(Action::Visibility),
                ),
                ("Import assets", Icon::Import, Some(Action::Import)),
                ("Preferences and shortcuts", Icon::Inspector, None),
                ("Undo", Icon::Rotate, None),
                ("Redo", Icon::Rotate, None),
                ("Play", Icon::Play, None),
            ] {
                if !label.to_lowercase().contains(&query.to_lowercase()) {
                    continue;
                }
                ui.horizontal(|ui| {
                    icons::mark(ui, icon, TEAL);
                    if ui.button(label).on_hover_text(label).clicked() || enter {
                        enter = false;
                        match label {
                            "Play" => commands.push(UiCommand::StartPlay),
                            "Undo" => commands.push(UiCommand::Undo),
                            "Redo" => commands.push(UiCommand::Redo),
                            "Preferences and shortcuts" => prefs.open = true,
                            _ => *action = a,
                        }
                        ui.close();
                    }
                });
            }
        });
}
#[test]
fn nested_selection_groups_once_and_preserves_world_pose() {
    let mut root = new_entity(1, "a", None, false);
    root.transform.position = [4., 0., 0.];
    let mut child = new_entity(2, "b", Some("cube"), false);
    child.components.parent = Some(1);
    let peer = new_entity(3, "c", Some("cube"), false);
    let scene = group(&[root, child, peer], &HashSet::from([1, 2, 3]), 4).unwrap();
    assert_eq!(scene[1].components.parent, Some(1));
    assert_eq!(scene[3].transform.position, [2., 0., 0.]);
    crate::project::validate(&scene).unwrap();
    let back = ungroup(&scene, 4).unwrap();
    assert_eq!(back[0].components.parent, None);
    assert_eq!(back[0].transform.position, [4., 0., 0.]);
}

#[test]
fn move_snap_targets_surface_or_projected_vertex_and_skips_self() {
    let v = Rect::from_min_size(Pos2::ZERO, Vec2::new(960., 540.));
    let camera = EngineCamera::default();
    let mut moving = new_entity(1, "cursor", Some("cube"), false);
    moving.transform.position = [0., 0., -4.];
    let other = new_entity(2, "surface", Some("cube"), false);
    let lib = HashMap::from([(
        "cube".into(),
        crate::geometry::primitive_geometry("cube").unwrap(),
    )]);
    let all = [moving.clone(), other];
    snap(&mut moving, v.center(), v, camera, &all, &lib, false);
    assert!((moving.transform.position[2] + 1.).abs() < 1e-4);
    let point = project_to_viewport([1., 1., -1.], camera, v).unwrap().0;
    snap(&mut moving, point, v, camera, &all, &lib, true);
    assert_eq!(moving.transform.position, [1., 1., -1.]);
}

pub(super) fn place(
    source: &SceneEntity,
    p: Pos2,
    view: Rect,
    camera: EngineCamera,
    all: &[SceneEntity],
    lib: &HashMap<String, MeshData>,
    selection: &HashSet<u32>,
) -> Option<SceneEntity> {
    let dir = viewport_ray(p, view, camera);
    let mut exclude = crate::project::descendants(all, source.id);
    for &id in selection {
        exclude.extend(crate::project::descendants(all, id));
    }
    let (distance, normal) = all
        .iter()
        .filter(|e| !exclude.contains(&e.id) && crate::project::visible(all, e))
        .filter_map(|e| {
            let t = e.transform;
            let (distance, n) = if let Some(terrain) = &e.components.terrain {
                let (d, _, n) = terrain.hit_normal(camera.position, dir, t)?;
                (d, n)
            } else {
                let m = e
                    .mesh_data
                    .as_deref()
                    .or_else(|| lib.get(e.mesh_kind.as_ref()?))?;
                ray_mesh_hit(camera.position, dir, t, m)?
            };
            let mut n = normalize(rotate_euler(
                std::array::from_fn(|i| n[i] / t.scale[i]),
                t.rotation,
            ));
            if dot(n, dir) > 0. {
                n = n.map(|x| -x);
            }
            Some((distance, n))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let mut out = source.clone();
    let up = normal;
    let cross =
        |[x, y, z]: [f32; 3], [a, b, c]: [f32; 3]| [y * c - z * b, z * a - x * c, x * b - y * a];
    let right = normalize(cross(
        up,
        if up[2].abs() > 0.999 {
            AXES[1]
        } else {
            AXES[2]
        },
    ));
    out.transform.rotation = compose([right, up, cross(right, up)]);
    let m = source
        .mesh_data
        .as_deref()
        .or_else(|| lib.get(source.mesh_kind.as_ref()?))?;
    let bottom = m
        .vertices
        .iter()
        .map(|v| v.position[1] * source.transform.scale[1])
        .min_by(f32::total_cmp)?;
    out.transform.position =
        std::array::from_fn(|i| camera.position[i] + distance * dir[i] - bottom * normal[i]);
    (out.transform != source.transform).then_some(out)
}

#[test]
fn free_drag_uses_surface_and_support_point() -> Result<()> {
    let camera = EngineCamera::default();
    let view = Rect::from_min_size(Pos2::ZERO, Vec2::splat(500.));
    let mut a = new_entity(0, "piece", Some("cube"), false);
    a.transform.position = [0., 0., -4.];
    a.transform.scale = [1., 2., 1.];
    let wall = new_entity(1, "wall", Some("cube"), false);
    let lib = HashMap::from([(
        "cube".to_owned(),
        crate::geometry::primitive_geometry("cube")?,
    )]);
    let selected = HashSet::from([0]);
    assert!(
        place(
            &a,
            view.center(),
            view,
            camera,
            std::slice::from_ref(&a),
            &lib,
            &selected
        )
        .is_none()
    );
    let result = place(
        &a,
        view.center(),
        view,
        camera,
        &[a.clone(), wall],
        &lib,
        &selected,
    )
    .unwrap();
    assert!((result.transform.position[2] + 3.).abs() < 1e-5);
    assert!(rotate_euler(AXES[1], result.transform.rotation)[2] < -0.999);
    Ok(())
}
