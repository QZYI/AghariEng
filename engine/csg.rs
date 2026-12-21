//! Closed-mesh operations in base coordinates. Store geometry with the scene until export.
use crate::{
    geometry::MeshData,
    script::SceneEntity,
    ui::{inverse_rotate_euler, rotate_euler},
};
use anyhow::{Context, Result, ensure};
use boolmesh::prelude::*;
use std::collections::{HashMap, HashSet};
use std::io::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum Operation {
    Union,
    Subtract,
    Intersect,
    Separate,
}
pub const TOOLS: [(Operation, &str, &str); 4] = [
    (Operation::Union, "Union", "Ctrl+Alt+U"),
    (Operation::Subtract, "Subtract", "Ctrl+Alt+S"),
    (Operation::Intersect, "Intersect", "Ctrl+Alt+I"),
    (Operation::Separate, "Separate", "Ctrl+Alt+P"),
];

fn solid(mesh: &MeshData, source: &SceneEntity, base: &SceneEntity) -> Result<Manifold> {
    let a = source.transform;
    let b = base.transform;
    ensure!(
        a.scale.iter().chain(&b.scale).all(|s| s.abs() > 1e-6),
        "Zero scale"
    );
    let mut pos = Vec::with_capacity(mesh.vertices.len() * 3);
    for v in &mesh.vertices {
        // Weld the duplicated UV seam and poles of parametric primitives before transformation.
        let local = v.position.map(|x| {
            if source.mesh_primitive.is_some() && x.abs() < 0.000001 {
                0.
            } else {
                x
            }
        });
        let p = if source.id == base.id {
            local
        } else {
            let world = rotate_euler(std::array::from_fn(|i| local[i] * a.scale[i]), a.rotation);
            let d = inverse_rotate_euler(
                std::array::from_fn(|i| world[i] + (a.position[i] - b.position[i])),
                b.rotation,
            );
            std::array::from_fn(|i| d[i] / b.scale[i])
        };
        pos.extend(p.map(|x| if x == 0. { 0. } else { x as f64 }));
    }
    let mut indices: Vec<_> = mesh.indices.iter().map(|&i| i as usize).collect();
    let v = |i: usize| boolmesh::Vec3::from_slice(&pos[3 * i..]);
    let volume = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| v(t[0]).dot(v(t[1]).cross(v(t[2]))))
        .sum::<f64>();
    ensure!(
        volume.is_finite() && volume.abs() > 1e-15,
        "Expected a closed solid"
    );
    if volume < 0. {
        for t in indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
    }
    Manifold::new(&pos, &indices).map_err(anyhow::Error::msg)
}
fn combine(
    inputs: &[SceneEntity],
    library: &HashMap<String, MeshData>,
    op: Operation,
) -> Result<Manifold> {
    let mut solids = inputs.iter().map(|e| {
        let mesh = e
            .mesh_kind
            .as_ref()
            .and_then(|k| library.get(k))
            .context("Select closed meshes")?;
        solid(mesh, e, &inputs[0]).with_context(|| format!("{} needs a watertight mesh", e.name))
    });
    let mut result = solids.next().context("Select a mesh")??;
    let kind = || match op {
        Operation::Union => OpType::Add,
        Operation::Subtract => OpType::Subtract,
        Operation::Intersect => OpType::Intersect,
        Operation::Separate => unreachable!(),
    };
    for other in solids {
        result = compute_boolean(&result, &other?, kind()).map_err(anyhow::Error::msg)?;
        ensure!(result.nf > 0, "Empty Boolean result");
    }
    compact(result)
}

// Collapse only edges that lie in every incident plane. This removes internal
// tessellation and redundant points on straight creases without rounding corners.
fn compact(mut m: Manifold) -> Result<Manifold> {
    for _ in 0..16 {
        let faces =
            m.hs.as_chunks::<3>()
                .0
                .iter()
                .map(|t| [t[0].tail, t[1].tail, t[2].tail])
                .collect::<Vec<_>>();
        let mut incident = vec![Vec::new(); m.ps.len()];
        for (f, t) in faces.iter().enumerate() {
            for &v in t {
                incident[v].push(f);
            }
        }
        let mut locked = vec![false; m.ps.len()];
        let mut map = (0..m.ps.len()).collect::<Vec<_>>();
        let mut changed = false;
        for (v, ring) in incident.iter().enumerate() {
            if ring.is_empty() || ring.iter().flat_map(|&f| faces[f]).any(|i| locked[i]) {
                continue;
            }
            let neighbors = |i: usize| {
                incident[i]
                    .iter()
                    .flat_map(|&f| faces[f])
                    .filter(|&j| j != i)
                    .collect::<HashSet<_>>()
            };
            let near = neighbors(v);
            for w in ring.iter().flat_map(|&f| faces[f]).filter(|&i| i != v) {
                let delta = m.ps[w] - m.ps[v];
                if !ring.iter().all(|&f| {
                    let n = m.fns[f];
                    if n.dot(delta).abs() > 1e-8 * delta.length() {
                        return false;
                    }
                    if faces[f].contains(&w) {
                        return true;
                    }
                    let [a, b, c] = faces[f].map(|i| m.ps[if i == v { w } else { i }]);
                    (b - a).cross(c - a).dot(n) > m.eps * m.eps
                }) || near.intersection(&neighbors(w)).count() != 2
                {
                    continue;
                }
                map[v] = w;
                for i in ring.iter().flat_map(|&f| faces[f]) {
                    locked[i] = true;
                }
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
        let mut pos = Vec::new();
        let mut index = HashMap::new();
        let mut idx = Vec::new();
        for t in faces {
            let [a, b, c] = t.map(|i| map[i]);
            if a == b || b == c || a == c {
                continue;
            }
            for v in [a, b, c] {
                idx.push(*index.entry(v).or_insert_with(|| {
                    let i = pos.len() / 3;
                    pos.extend(m.ps[v].to_array());
                    i
                }));
            }
        }
        m = Manifold::new(&pos, &idx).map_err(anyhow::Error::msg)?;
    }
    Ok(m)
}
fn obj(m: &Manifold) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    for p in &m.ps {
        writeln!(buf, "v {} {} {}", p.x as f32, p.y as f32, p.z as f32)?;
    }
    for (i, t) in m.hs.as_chunks::<3>().0.iter().enumerate() {
        let n = m.fns[i];
        let f = i + 1;
        writeln!(buf, "vn {} {} {}", n.x, n.y, n.z)?;
        writeln!(
            buf,
            "f {}//{f} {}//{f} {}//{f}",
            t[0].tail + 1,
            t[1].tail + 1,
            t[2].tail + 1
        )?;
    }
    Ok(buf)
}
fn identity(source: &str) -> String {
    // Stable across save/load and duplication. The colon is illegal in asset paths.
    let hash = source.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("asset:embedded:{hash:016x}")
}
pub fn register(scene: &[SceneEntity], library: &mut HashMap<String, MeshData>) -> Result<()> {
    for e in scene {
        if let Some(source) = &e.components.embedded_obj {
            let key = identity(source);
            ensure!(
                Some(&key) == e.mesh_kind.as_ref(),
                "Inconsistent embedded mesh on {}",
                e.name
            );
            if let std::collections::hash_map::Entry::Vacant(slot) = library.entry(key) {
                let mesh = crate::geometry::parse_obj(source)?;
                mesh.validate()?;
                slot.insert(mesh);
            }
        }
        register(&e.components.operands, library)?;
    }
    Ok(())
}
pub fn export(
    assets: &crate::assets::AssetManager,
    e: &SceneEntity,
    local: bool,
) -> Result<String> {
    let source = e
        .components
        .embedded_obj
        .as_ref()
        .context("Select a Boolean mesh")?;
    let prefix = if local { "scene/" } else { "" };
    for n in 1..=10000 {
        let key = format!("{prefix}Boolean-{}-{n}.obj", e.id);
        let path = assets.resolve(&key)?;
        if path.exists() {
            continue;
        }
        std::fs::File::create_new(path)?.write_all(source.as_bytes())?;
        return Ok(key);
    }
    anyhow::bail!("No free mesh name")
}
pub struct Edit {
    pub scene: Vec<SceneEntity>,
    pub selected: Vec<u32>,
    pub asset: Option<(String, MeshData)>,
}
pub fn apply(
    all: &[SceneEntity],
    ids: &[u32],
    op: Operation,
    library: &HashMap<String, MeshData>,
) -> Result<Edit> {
    let set: HashSet<_> = ids.iter().copied().collect();
    let id = *ids.last().context("Select a mesh")?;
    let mut root = all
        .iter()
        .find(|e| e.id == id)
        .context("Missing active mesh")?
        .clone();
    ensure!(
        set.len() == ids.len() && all.iter().filter(|e| set.contains(&e.id)).count() == ids.len(),
        "Invalid selection"
    );
    let mut scene = all.to_vec();
    if op == Operation::Separate {
        let mut parts = std::mem::take(&mut root.components.operands);
        ensure!(
            ids.len() == 1 && parts.len() >= 2,
            "Select one Boolean mesh to separate"
        );
        let mut next = all.iter().map(|e| e.id).max().unwrap_or_default();
        let mut selected = vec![];
        for (i, e) in parts.iter_mut().enumerate() {
            ensure!(
                e.mesh_kind
                    .as_ref()
                    .is_some_and(|k| library.contains_key(k)),
                "Missing source mesh"
            );
            e.id = if i == 0 {
                id
            } else {
                next = next.checked_add(1).context("No free IDs")?;
                next
            };
            e.components.parent = if i == 0 {
                root.components.parent
            } else {
                Some(id)
            };
            selected.push(e.id);
        }

        let new = root.transform;
        let mut pivot = parts[0].clone();
        pivot.transform = new;
        crate::ui::apply_update(&mut parts, pivot);
        for e in parts.iter_mut().skip(1) {
            e.components.parent = root.components.parent;
        }
        let original = parts.remove(0);
        root.mesh_kind = original.mesh_kind;
        root.mesh_primitive = original.mesh_primitive;
        root.appearance.submeshes = original.appearance.submeshes;
        root.components.operands = original.components.operands;
        root.components.embedded_obj = original.components.embedded_obj;
        root.transform = new;

        scene.extend(parts);
        *scene.iter_mut().find(|e| e.id == id).unwrap() = root;
        crate::project::validate(&scene)?;
        return Ok(Edit {
            scene,
            selected,
            asset: None,
        });
    }
    ensure!(ids.len() >= 2, "Select two or more closed meshes");
    let mut inputs = vec![root.clone()];
    for e in all.iter().filter(|e| e.id != id && set.contains(&e.id)) {
        ensure!(
            e.components.parent == root.components.parent
                && !all.iter().any(|c| c.components.parent == Some(e.id)),
            "Use sibling meshes without children as cutters"
        );
        inputs.push(e.clone());
    }
    let result = combine(&inputs, library, op)?;
    let source = String::from_utf8(obj(&result)?)?;
    let mesh = crate::geometry::parse_obj(&source)?;
    mesh.validate()?;
    let key = identity(&source);
    root.mesh_kind = Some(key.clone());
    root.components.embedded_obj = Some(source);
    root.mesh_primitive = None;
    root.appearance.submeshes.clear();
    root.components.operands = inputs;
    scene.retain(|e| e.id == id || !set.contains(&e.id));
    *scene.iter_mut().find(|e| e.id == id).unwrap() = root;
    crate::project::validate(&scene)?;
    Ok(Edit {
        scene,
        selected: vec![id],
        asset: Some((key, mesh)),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bake_reload_and_separate() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("aghari-boolean-{}", std::process::id()));
        let manager = crate::assets::AssetManager::new(&dir)?;
        let a = crate::ui::new_entity(10, "Block", Some("cube"), false);
        let mut b = crate::ui::new_entity(11, "Bore", Some("cylinder"), false);
        b.transform.scale = [0.35, 2., 0.35];
        let mut lib = HashMap::from([
            ("cube".into(), crate::geometry::primitive_geometry("cube")?),
            (
                "cylinder".into(),
                crate::geometry::primitive_geometry("cylinder")?,
            ),
        ]);
        let edit = apply(&[a, b], &[11, 10], Operation::Subtract, &lib)?;
        let (_, mesh) = edit.asset.unwrap();
        let mut scene: Vec<SceneEntity> =
            serde_json::from_slice(&serde_json::to_vec(&edit.scene)?)?;
        assert_eq!(scene.len(), 1);
        let key = scene[0].mesh_kind.as_ref().unwrap();
        assert!(manager.load_meshes()?.is_empty());
        let mut saved = HashMap::new();
        register(&scene, &mut saved)?;
        let path = export(&manager, &scene[0], false)?;
        assert!(
            manager
                .load_meshes()?
                .contains_key(&format!("asset:{path}"))
        );
        assert_eq!(saved[key].indices.len(), mesh.indices.len());
        solid(&saved[key], &scene[0], &scene[0])?;
        lib.extend(saved);
        scene[0].transform.position[0] = 4.;
        let result = apply(&scene, &[10], Operation::Separate, &lib)?;
        assert_eq!(result.scene.len(), 2);
        assert_eq!(result.scene[1].transform.position[0], 4.);
        assert_eq!(result.scene[1].mesh_kind.as_deref(), Some("cylinder"));
        std::fs::remove_file(manager.resolve(&path)?)?;
        std::fs::remove_dir(dir)?;
        Ok(())
    }
    #[test]
    fn solids_and_flat_faces() -> Result<()> {
        let mut a = crate::ui::new_entity(1, "a", Some("cube"), false);
        for name in ["cube", "sphere", "torus", "cylinder"] {
            a.mesh_primitive = Some(name.into());
            solid(&crate::geometry::primitive_geometry(name)?, &a, &a).with_context(|| name)?;
        }
        a.mesh_primitive = Some("cube".into());
        let mut b = a.clone();
        b.id = 2;
        b.transform.position[0] = 1.;
        let lib = HashMap::from([("cube".into(), crate::geometry::primitive_geometry("cube")?)]);
        for op in [Operation::Union, Operation::Intersect, Operation::Subtract] {
            let m = combine(&[a.clone(), b.clone()], &lib, op)?;
            assert_eq!(m.nf, 12, "{op:?}");
        }
        Ok(())
    }
}
