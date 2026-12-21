//! Offline .blend conversion and glTF skin binding. Blender never writes the source.
use crate::{
    assets::AssetManager,
    geometry::{self, MeshData, identity_matrix, multiply_matrices, transform_position},
    renderer::{EngineRenderItem, EngineTransform},
    script::SceneEntity,
    ui,
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

fn executable() -> PathBuf {
    if let Some(path) = std::env::var_os("BLENDER_PATH") {
        return path.into();
    }
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("ProgramFiles")
        && let Ok(dirs) = fs::read_dir(PathBuf::from(root).join("Blender Foundation"))
        && let Some(path) = dirs
            .flatten()
            .map(|d| d.path().join("blender.exe"))
            .filter(|p| p.is_file())
            .max()
    {
        return path;
    }
    "blender".into()
}
pub fn convert(assets: &AssetManager, source: &Path, folder: &str) -> Result<String> {
    let source = source.canonicalize()?;
    ensure!(source.is_file(), "Expected a Blender file");
    let dir = std::env::temp_dir().join(format!(
        "aghari-blend-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&dir)?;
    let dest = dir
        .join(source.file_name().context("Missing file name")?)
        .with_extension("glb");
    let result = (|| -> Result<String> {
        let out=std::process::Command::new(executable())
            .args(["--background","--factory-startup","--disable-autoexec"])
            .arg(source).args(["--python-exit-code","1","--python-expr",
             "import bpy,sys; assert 'FINISHED' in bpy.ops.export_scene.gltf(filepath=sys.argv[-1],export_format='GLB',export_animations=True,export_skins=True)", "--"])
            .arg(&dest).output().context("Install Blender or set BLENDER_PATH to the Blender executable")?;
        ensure!(
            out.status.success() && dest.is_file(),
            "Blender export failed: {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assets.import_asset(&dest, folder)
    })();
    if dest.exists() {
        fs::remove_file(dest)?;
    }
    fs::remove_dir(dir)?;
    result
}

type Matrix = [[f32; 4]; 4];
fn label(node: &gltf::Node<'_>) -> String {
    node.name()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("Joint {}", node.index()))
}
fn transform(matrix: Matrix) -> EngineTransform {
    let (position, _, scale) = gltf::scene::Transform::Matrix { matrix }.decomposed();
    let rotation = ui::compose(std::array::from_fn(|i| {
        std::array::from_fn(|j| matrix[i][j] / scale[i])
    }));
    EngineTransform {
        position,
        rotation,
        scale,
    }
}
struct Track {
    node: usize,
    property: gltf::animation::Property,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
    step: bool,
}
impl Track {
    fn sample(&self, t: f32) -> [f32; 4] {
        let i = self.times.partition_point(|v| *v <= t).saturating_sub(1);
        let a = self.values[i];
        if self.step || i + 1 == self.times.len() || t <= self.times[i] {
            return a;
        }
        let b = self.values[i + 1];
        let f = (t - self.times[i]) / (self.times[i + 1] - self.times[i]);
        let rotation = self.property == gltf::animation::Property::Rotation;
        let sign = if rotation && a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() < 0. {
            -1.
        } else {
            1.
        };
        let mut v: [f32; 4] = std::array::from_fn(|i| a[i] * (1. - f) + b[i] * sign * f);
        if rotation {
            let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            v = v.map(|x| x / len);
        }
        v
    }
}
pub fn instantiate(assets: &AssetManager, path: &str, next: u32) -> Result<Vec<SceneEntity>> {
    use gltf::animation::{Interpolation, Property, util::ReadOutputs};
    let file = assets.resolve(path)?;
    geometry::validate_gltf_resources(&file)?;
    let (doc, buffers, _) = gltf::import(file)?;
    let joints = doc
        .skins()
        .flat_map(|s| s.joints().map(|j| j.index()).collect::<Vec<_>>())
        .collect::<std::collections::HashSet<_>>();
    ensure!(
        !joints.is_empty(),
        "No skin joints found. Drop the model to add a static mesh."
    );
    let mut tracks = vec![];
    let mut times = vec![];
    if let Some(take) = doc.animations().next() {
        for c in take.channels() {
            let reader = c.reader(|b| Some(&buffers[b.index()]));
            let inputs = reader
                .read_inputs()
                .context("Missing animation times")?
                .collect::<Vec<_>>();
            let xyz = |[x, y, z]: [f32; 3]| [x, y, z, 0.];
            let mut values: Vec<_> =
                match reader.read_outputs().context("Missing animation samples")? {
                    ReadOutputs::Translations(it) => it.map(xyz).collect(),
                    ReadOutputs::Scales(it) => it.map(xyz).collect(),
                    ReadOutputs::Rotations(it) => it.into_f32().collect(),
                    _ => continue,
                };
            let mode = c.sampler().interpolation();
            if mode == Interpolation::CubicSpline {
                values = values.into_iter().skip(1).step_by(3).collect();
            }
            ensure!(
                !inputs.is_empty()
                    && inputs.len() == values.len()
                    && inputs.windows(2).all(|p| p[0] < p[1]),
                "Invalid glTF key sequence"
            );
            times.extend_from_slice(&inputs);
            tracks.push(Track {
                node: c.target().node().index(),
                property: c.target().property(),
                times: inputs,
                values,
                step: mode == Interpolation::Step,
            });
        }
    }
    times.sort_by(f32::total_cmp);
    times.dedup();
    ensure!(
        times.len() <= 16384 / 9,
        "Animation exceeds 1,820 sampled poses per bone"
    );
    let mut parents = vec![None; doc.nodes().len()];
    for node in doc.nodes() {
        for child in node.children() {
            parents[child.index()] = Some(node.index());
        }
    }
    let root = ui::new_entity(next, path, Some(&format!("asset:{path}")), false);
    let mut skeleton = ui::new_entity(next + 1, "Skeleton", None, false);
    skeleton.components.skeleton = true;
    skeleton.components.parent = Some(next);
    let mut out = vec![root, skeleton];
    let nodes = doc.nodes().collect::<Vec<_>>();
    let mut ids = HashMap::<usize, usize>::new();
    let mut names = std::collections::HashSet::new();
    let mut order = vec![];
    for node in &nodes {
        let mut chain = vec![node.index()];
        while let Some(p) = parents[*chain.last().unwrap()] {
            ensure!(chain.len() <= nodes.len(), "Cyclic node graph");
            chain.push(p);
        }
        order.push((chain.len(), node.index()));
    }
    order.sort_unstable();
    for &(_, i) in &order {
        if !joints.contains(&i) {
            continue;
        }
        let name = label(&nodes[i]);
        ensure!(names.insert(name.clone()), "Duplicate joint name {name}");
        let mut bone = ui::new_entity(next + out.len() as u32, &name, None, false);
        bone.components.bone = true;
        let mut parent = parents[i];
        while let Some(p) = parent
            && !joints.contains(&p)
        {
            parent = parents[p];
        }
        bone.components.parent = Some(parent.map_or(next + 1, |p| out[ids[&p]].id));
        ids.insert(i, out.len());
        out.push(bone);
    }
    let mut matrices = vec![identity_matrix(); nodes.len()];
    for time in std::iter::once(None).chain(times.into_iter().map(Some)) {
        for &(_, i) in &order {
            let mut local = nodes[i].transform().matrix();
            if let Some(t) = time {
                let (mut translation, mut rotation, mut scale) = nodes[i].transform().decomposed();
                for track in tracks.iter().filter(|c| c.node == i) {
                    let v = track.sample(t);
                    match track.property {
                        Property::Translation => translation = [v[0], v[1], v[2]],
                        Property::Scale => scale = [v[0], v[1], v[2]],
                        Property::Rotation => rotation = v,
                        _ => {}
                    }
                }
                local = gltf::scene::Transform::Decomposed {
                    translation,
                    rotation,
                    scale,
                }
                .matrix();
            }
            matrices[i] =
                multiply_matrices(parents[i].map_or(identity_matrix(), |p| matrices[p]), local);
            if let Some(&j) = ids.get(&i) {
                let bone = &mut out[j];
                let pose = transform(matrices[i]);
                if let Some(t) = time {
                    let mut sample = ui::new_entity(bone.id, "", None, false);
                    sample.transform = pose;
                    let clip = bone.components.animation.get_or_insert_default();
                    clip.duration = clip.duration.max(t);
                    for (ch, mut value) in crate::motion::SCENE[..9]
                        .iter()
                        .zip(crate::motion::scene_values(&sample))
                    {
                        if ch.starts_with("Rotation")
                            && let Some(last) = clip.keys.iter().rev().find(|k| k.channel == *ch)
                        {
                            value += ((last.value - value) / std::f32::consts::TAU).round()
                                * std::f32::consts::TAU;
                        }
                        clip.keys.push(crate::motion::Key {
                            time: t,
                            channel: ch.to_string(),
                            value,
                            easing: Default::default(),
                            interpolation: Default::default(),
                            incoming: 0.,
                            outgoing: 0.,
                        });
                    }
                } else {
                    bone.transform = pose;
                }
            }
        }
    }
    crate::project::validate(&out)?;
    Ok(out)
}

struct Weight {
    vertex: usize,
    joints: [usize; 4],
    weights: [f32; 4],
    point: [f32; 3],
}
struct Skin {
    joints: Vec<(String, Matrix)>,
    weights: Vec<Weight>,
}
impl Skin {
    fn read(path: &Path) -> Result<Self> {
        geometry::validate_gltf_resources(path)?;
        let (doc, buffers, _) = gltf::import(path)?;
        let mut skin = Self {
            joints: vec![],
            weights: vec![],
        };
        let mut at = 0;
        let mut stack = doc
            .default_scene()
            .or_else(|| doc.scenes().next())
            .context("Missing glTF scene")?
            .nodes()
            .collect::<Vec<_>>();
        stack.reverse();
        while let Some(node) = stack.pop() {
            stack.extend(node.children().collect::<Vec<_>>().into_iter().rev());
            let Some(mesh) = node.mesh() else { continue };
            let base = skin.joints.len();
            if let Some(binding) = node.skin() {
                let inv = binding
                    .reader(|b| Some(&buffers[b.index()]))
                    .read_inverse_bind_matrices()
                    .map(|it| it.collect::<Vec<_>>())
                    .unwrap_or_default();
                for (i, j) in binding.joints().enumerate() {
                    skin.joints.push((
                        label(&j),
                        inv.get(i).copied().unwrap_or_else(identity_matrix),
                    ));
                }
            }
            for p in mesh.primitives() {
                let r = p.reader(|b| Some(&buffers[b.index()]));
                let positions = r.read_positions().context("Invalid positions")?;
                let count = positions.len();
                if node.skin().is_some()
                    && let (Some(indices), Some(weights)) = (r.read_joints(0), r.read_weights(0))
                {
                    for (i, ((point, j), w)) in positions
                        .zip(indices.into_u16())
                        .zip(weights.into_f32())
                        .enumerate()
                    {
                        let joints = j.map(|v| base + usize::from(v));
                        ensure!(
                            joints.iter().all(|&x| x < skin.joints.len()),
                            "Skin joint out of bounds"
                        );
                        skin.weights.push(Weight {
                            vertex: at + i,
                            joints,
                            weights: w,
                            point,
                        });
                    }
                }
                at += count;
            }
        }
        Ok(skin)
    }
}
#[derive(Default)]
pub struct Cache(HashMap<PathBuf, Skin>);
impl Cache {
    pub fn apply(
        &mut self,
        assets: &AssetManager,
        scene: &[SceneEntity],
        library: &HashMap<String, MeshData>,
        items: &mut [EngineRenderItem],
    ) -> Result<()> {
        for rig in scene.iter().filter(|e| e.components.skeleton) {
            let Some(root) = scene.iter().find(|e| Some(e.id) == rig.components.parent) else {
                continue;
            };
            let Some(key) = &root.mesh_kind else { continue };
            let Some(path) = key
                .strip_prefix("asset:")
                .filter(|p| p.ends_with(".glb") || p.ends_with(".gltf"))
            else {
                continue;
            };
            let file = assets.resolve(path)?;
            if !self.0.contains_key(&file) {
                self.0.insert(file.clone(), Skin::read(&file)?);
            }
            let skin = &self.0[&file];
            if skin.weights.is_empty() {
                continue;
            }
            let bones = crate::rig::bones(scene, rig.id);
            let mut matrices = Vec::new();
            for (name, inv) in &skin.joints {
                let Some(b) = bones.iter().find(|e| e.name == *name) else {
                    break;
                };
                let mut m = identity_matrix();
                for (i, col) in m.iter_mut().take(3).enumerate() {
                    let mut v = [0.; 3];
                    v[i] = b.transform.scale[i];
                    col[..3].copy_from_slice(&ui::rotate_euler(v, b.transform.rotation));
                }
                m[3][..3].copy_from_slice(&b.transform.position);
                matrices.push(multiply_matrices(m, *inv));
            }
            if matrices.len() != skin.joints.len() {
                continue;
            }
            let mut mesh = library.get(key).context("Missing skin source")?.clone();
            for w in &skin.weights {
                let mut point = [0.; 3];
                for i in 0..4 {
                    let v = transform_position(matrices[w.joints[i]], w.point);
                    for j in 0..3 {
                        point[j] += v[j] * w.weights[i];
                    }
                }
                if let Some((local, _)) = ui::local_ray(point, [0.; 3], root.transform) {
                    mesh.vertices
                        .get_mut(w.vertex)
                        .context("Invalid skin vertex")?
                        .position = local;
                }
            }
            mesh.recalculate_normals();
            mesh.validate()?;
            let mesh = Arc::new(mesh);
            for item in items
                .iter_mut()
                .filter(|i| i.id == root.id && i.mesh_kind == *key)
            {
                item.mesh_kind = format!("runtime:skin:{}", root.id);
                item.mesh_data = Some(mesh.clone());
            }
        }
        Ok(())
    }
}

#[test]
#[ignore = "Requires Blender and an animated .blend fixture in AGHARI_TEST_BLEND"]
fn import_animated_blend() -> Result<()> {
    let source = PathBuf::from(std::env::var("AGHARI_TEST_BLEND")?);
    let assets = AssetManager::new(
        std::env::temp_dir().join(format!("aghari-skin-{}", std::process::id())),
    )?;
    let key = assets.import_asset(&source, "")?;
    let mut scene = instantiate(&assets, &key, 0)?;
    let bones = crate::rig::bones(&scene, 0);
    ensure!(!bones.is_empty(), "No joints");
    let end = bones[0]
        .components
        .animation
        .as_ref()
        .context("No take")?
        .end();
    ensure!(end > 0., "No motion");
    let library = assets.load_meshes()?;
    let mut cache = Cache::default();
    let mut samples = vec![];
    for t in [0., end] {
        for b in scene.iter_mut().filter(|e| e.components.bone) {
            crate::motion::pose(b, t);
        }
        let mut items = crate::render_items_for_scene(&scene);
        cache.apply(&assets, &scene, &library, &mut items)?;
        samples.push(items[0].mesh_data.clone().context("Skin not bound")?);
    }
    assert_ne!(samples[0].vertices, samples[1].vertices);
    fs::remove_file(assets.resolve(&key)?)?;
    Ok(())
}
