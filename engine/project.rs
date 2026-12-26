use crate::{assets::AssetManager, material::Lighting, script::SceneEntity};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Queryable(pub bool);
impl Default for Queryable {
    fn default() -> Self {
        Self(true)
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Components {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub operands: Vec<SceneEntity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedded_obj: Option<String>,
    pub animation: Option<Box<crate::motion::Clip>>,
    pub bone: bool,
    pub skeleton: bool,
    pub particles: Option<Box<crate::particles::System>>,
    pub light: Option<Light>,
    pub instances: Option<Vec<crate::renderer::EngineTransform>>,
    pub persistent: bool,
    pub audio: Option<crate::audio::AudioSource>,
    pub input_binding: Option<InputBinding>,
    #[serde(deserialize_with = "crate::terrain::read")]
    pub terrain: Option<crate::terrain::Terrain>,
    pub parent: Option<u32>,
    pub group: bool,
    pub properties: std::collections::BTreeMap<String, ConstructProperty>,
    pub folder: bool,
    pub billboard: bool,
    pub decal: bool,
    pub projection: DecalProjection,
    pub layer: u8,
    pub queryable: Queryable,
    pub curve: Option<BezierCurve>,
    pub body: Option<Body>,
    pub canvas: Option<crate::canvas::Canvas>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Light {
    pub kind: String,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
    pub angle: f32,
    pub shadows: bool,
}
impl Default for Light {
    fn default() -> Self {
        Self {
            kind: "Point".into(),
            color: [1., 0.9, 0.75],
            range: 10.,
            intensity: 3.,
            angle: 45.,
            shadows: false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DecalProjection {
    pub depth: f32,
    pub distance: f32,
    pub angle_fade: f32,
    pub opacity: f32,
    pub mask: u32,
}
impl Default for DecalProjection {
    fn default() -> Self {
        Self {
            depth: 0.2,
            distance: 1.,
            angle_fade: 0.45,
            opacity: 1.,
            mask: u32::MAX,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Body {
    pub shape: String,
    pub mode: String,
    pub size: [f32; 3],
    pub velocity: [f32; 3],
    #[serde(rename = "angularVelocity")]
    pub angular_velocity: [f32; 3],
    #[serde(rename = "lockPosition")]
    pub lock_position: [bool; 3],
    #[serde(rename = "lockRotation")]
    pub lock_rotation: [bool; 3],
    pub mass: f32,
    pub gravity: f32,
    pub bounce: f32,
    pub friction: f32,
    pub sensor: bool,
    pub contour: bool,
    pub layer: u8,
    #[serde(rename = "collidesWith", alias = "collides_with")]
    pub collides_with: u32,
    pub continuous: bool,
    pub attached: bool,
}
impl Default for Body {
    fn default() -> Self {
        Self {
            shape: "Box".into(),
            mode: "Dynamic".into(),
            size: [1.; 3],
            velocity: [0.; 3],
            angular_velocity: [0.; 3],
            lock_position: [false; 3],
            lock_rotation: [false; 3],
            mass: 1.,
            gravity: 1.,
            bounce: 0.1,
            friction: 0.5,
            sensor: false,
            contour: false,
            layer: 0,
            collides_with: u32::MAX,
            continuous: false,
            attached: false,
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub enum CurveKind {
    #[default]
    Bezier,
    Circle,
    Polyline,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BezierCurve {
    pub kind: CurveKind,
    pub points: [[f32; 3]; 4],
    pub range: [f32; 2],
}
impl Default for BezierCurve {
    fn default() -> Self {
        Self {
            kind: CurveKind::Bezier,
            points: [[-2., 0., 0.], [-1., 2., 0.], [1., 2., 0.], [2., 0., 0.]],
            range: [0., 1.],
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputBinding {
    pub action: String,
    pub controls: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum ConstructProperty {
    Boolean(bool),
    Number(f64),
    Text(String),
}
impl Components {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.billboard || self.canvas.is_some(),
            "billboard needs a canvas"
        );
        if let Some(c) = &self.animation {
            ensure!(!self.folder, "Folders cannot animate");
            c.validate(&crate::motion::SCENE)?;
        }
        ensure!(!(self.bone && self.skeleton), "Choose a bone or skeleton");
        let p = &self.projection;
        ensure!(
            self.layer < 32
                && (0.0..=1.).contains(&p.opacity)
                && (0.0..=1.).contains(&p.angle_fade)
                && p.distance >= 0.
                && p.distance.is_finite()
                && p.depth > 0.
                && p.depth.is_finite(),
            "Invalid decal projection or layer"
        );
        if let Some(p) = &self.particles {
            p.validate()?;
        }
        if let Some(l) = &self.light {
            ensure!(
                matches!(l.kind.as_str(), "Point" | "Spot" | "Directional")
                    && l.color.iter().all(|x| x.is_finite() && *x >= 0.)
                    && l.intensity.is_finite()
                    && l.intensity >= 0.
                    && l.range.is_finite()
                    && l.range > 0.
                    && (1.0..=179.).contains(&l.angle),
                "Invalid light parameters"
            );
        }
        if let Some(transforms) = &self.instances {
            ensure!(transforms.len() <= 250_000, "Instance limit exceeded");
            for &t in transforms {
                crate::script::validate_transform(t)?;
            }
        }
        if let Some(a) = &self.audio {
            a.validate()?
        }
        if let Some(t) = &self.terrain {
            t.validate()?
        }
        if let Some(curve) = &self.curve {
            ensure!(
                curve
                    .points
                    .iter()
                    .flatten()
                    .chain(&curve.range)
                    .all(|x| x.is_finite())
                    && curve.range[0] < curve.range[1],
                "invalid curve points or range"
            );
        }
        if let Some(b) = &self.body {
            ensure!(
                b.layer < 32
                    && matches!(b.shape.as_str(), "Box" | "Sphere" | "Capsule")
                    && matches!(b.mode.as_str(), "Dynamic" | "Static" | "Kinematic"),
                "invalid physics mode or collider"
            );
            ensure!(
                b.mass > 0.
                    && b.mass.is_finite()
                    && b.size.iter().all(|v| v.is_finite() && *v > 0.)
                    && b.velocity
                        .iter()
                        .chain(&b.angular_velocity)
                        .all(|v| v.is_finite())
                    && b.gravity.is_finite()
                    && (0.0..=1.).contains(&b.bounce)
                    && (0.0..=1.).contains(&b.friction),
                "invalid body parameters"
            );
        }
        if let Some(c) = &self.canvas {
            c.validate()?;
        }
        Ok(())
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct SceneFile {
    pub entities: Vec<SceneEntity>,
    pub lighting: Lighting,
}

pub fn descendants(all: &[SceneEntity], root: u32) -> HashSet<u32> {
    let mut ids = HashSet::from([root]);
    loop {
        let n = ids.len();
        for e in all {
            if e.components.parent.is_some_and(|p| ids.contains(&p)) {
                ids.insert(e.id);
            }
        }
        if n == ids.len() {
            return ids;
        }
    }
}
pub fn visible(all: &[SceneEntity], e: &SceneEntity) -> bool {
    let mut cur = e;
    while cur.enabled {
        let Some(id) = cur.components.parent else {
            return true;
        };
        let Some(p) = all.iter().find(|p| p.id == id) else {
            return false;
        };
        cur = p;
    }
    false
}
pub fn validate(all: &[SceneEntity]) -> Result<()> {
    let ids: std::collections::HashMap<_, _> = all.iter().map(|e| (e.id, e)).collect();
    ensure!(ids.len() == all.len(), "duplicate entity ID");
    for e in all {
        ensure!(
            e.id < u32::MAX && !(e.is_camera && e.mesh_kind.is_some()),
            "invalid construct"
        );
        crate::script::validate_transform(e.transform)?;
        ensure!(
            e.camera
                .target
                .is_none_or(|s| s.iter().all(|n| (1..=2048).contains(n))),
            "Expected a camera texture size up to 2048"
        );
        ensure!(
            e.appearance
                .submeshes
                .iter()
                .all(|s| s.start.is_multiple_of(3)
                    && s.count > 0
                    && s.count.is_multiple_of(3)
                    && s.start.checked_add(s.count).is_some()),
            "Invalid submesh range"
        );
        ensure!(
            e.camera.near > 0.
                && e.camera.near < e.camera.far
                && e.camera.far.is_finite()
                && e.camera.orthographic_size >= 0.
                && e.camera.orthographic_size.is_finite()
                && (0.0..=1.).contains(&e.appearance.opacity),
            "Invalid camera clipping, size or opacity"
        );
        ensure!(
            (1.0..=179.).contains(&e.camera.fov) && e.appearance.tint.iter().all(|x| x.is_finite()),
            "invalid camera or tint"
        );
        ensure!(
            !e.components.folder
                || (e.transform == Default::default()
                    && e.mesh_kind.is_none()
                    && !e.is_camera
                    && e.components.body.is_none()),
            "Folders are organizational only"
        );
        ensure!(
            e.mesh_kind.is_none() || e.components.body.is_none(),
            "Parent visuals to a RigidBody or Dynamic construct"
        );
        e.components.validate()?;
        if e.components.terrain.is_some() {
            ensure!(
                e.transform.scale.iter().all(|v| *v > 0.)
                    && e.transform.rotation[0] == 0.
                    && e.transform.rotation[2] == 0.,
                "Terrain requires positive scale and yaw-only rotation"
            );
        }
        ensure!(
            !e.components.decal || e.mesh_kind.as_deref() == Some("plane"),
            "decal needs a plane mesh"
        );
        let mut cur = e;
        let mut seen = HashSet::new();
        while let Some(p) = cur.components.parent {
            ensure!(seen.insert(p), "cyclic hierarchy");
            cur = ids.get(&p).context("unknown parent")?;
        }
    }
    Ok(())
}

pub enum Operation {
    Save(String),
    Open(String),
    Recover(String),
    New(String),
}
pub struct Scope {
    pub assets: AssetManager,
    pub catalog: crate::material::Catalog,
    pub meshes: std::collections::HashMap<String, crate::geometry::MeshData>,
}
impl Scope {
    pub fn prepare(name: &str, entities: &[SceneEntity]) -> Result<Self> {
        let assets = AssetManager::project(name)?;
        let catalog = assets.catalog()?;
        let mut meshes = assets.load_catalog_meshes(&catalog)?;
        for primitive in ["cube", "torus", "cylinder", "sphere", "plane"] {
            meshes.insert(
                primitive.into(),
                crate::geometry::primitive_geometry(primitive)?,
            );
        }
        crate::csg::register(entities, &mut meshes)?;
        for entity in entities {
            if let Some(a) = &entity.components.audio
                && let Some(path) = &a.clip
            {
                ensure!(catalog.audio.contains(path), "Missing audio {path}");
            }
            if let Some(t) = &entity.components.terrain {
                t.check_materials(&catalog)?;
            }
            if let Some(key) = &entity.mesh_kind {
                ensure!(meshes.contains_key(key), "Missing mesh {key}");
            }
            if let Some(key) = &entity.appearance.material {
                ensure!(
                    catalog.materials.contains_key(key)
                        || entity.components.decal
                            && key.ends_with(".ahimage")
                            && catalog.images.contains(key),
                    "Missing material {key}"
                );
            }
        }
        Ok(Self {
            assets,
            catalog,
            meshes,
        })
    }
    pub fn install(&self, renderer: &mut crate::renderer::Renderer) -> Result<()> {
        for material in self.catalog.materials.values() {
            material.validate(&self.catalog)?;
        }
        renderer.invalidate_imports();
        renderer.clear_materials();
        Ok(())
    }
}
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("out")
}
pub fn scene_dir(name: &str) -> Result<PathBuf> {
    ensure!(
        !name.trim().is_empty()
            && name.trim() == name
            && name.len() <= 96
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || " _-".contains(c)),
        "Use letters, numbers, spaces, - or _ for the scene name"
    );
    AssetManager::new(root().join("scenes"))?.resolve(name)
}
pub fn names() -> Vec<String> {
    let mut names = vec![];
    if let Ok(entries) = fs::read_dir(root().join("scenes")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if scene_dir(&name).is_ok_and(|d| d.join(format!("{name}.ahscene")).is_file()) {
                names.push(name)
            }
        }
    }
    names.sort();
    names
}
pub fn load(name: &str) -> Result<SceneFile> {
    read_scene(name, "ahscene")
}
pub fn recover(name: &str) -> Result<SceneFile> {
    read_scene(name, "recovery")
}
pub fn has_recovery(name: &str) -> bool {
    let Ok(dir) = scene_dir(name) else {
        return false;
    };
    let modified = |ext: &str| {
        fs::metadata(dir.join(format!("{name}.{ext}")))
            .ok()?
            .modified()
            .ok()
    };
    modified("recovery") > modified("ahscene")
}
fn read_scene(name: &str, ext: &str) -> Result<SceneFile> {
    let path = AssetManager::new(
        scene_dir(name)?
            .canonicalize()
            .context("Scene folder not found")?,
    )?
    .resolve(&format!("{name}.{ext}"))?;
    let data = decode_scene(&fs::read(path)?)?;
    validate(&data.entities)?;
    Ok(data)
}
fn migrate_legacy_tags(bytes: &[u8]) -> Result<SceneFile> {
    let mut scene: serde_json::Value = serde_json::from_slice(bytes)?;
    for entity in scene["entities"]
        .as_array_mut()
        .context("Expected scene entities")?
    {
        let Some(c) = entity.get_mut("components").and_then(|v| v.as_object_mut()) else {
            continue;
        };
        let primary = c
            .remove("tag")
            .map(serde_json::from_value::<String>)
            .transpose()?
            .unwrap_or_default();
        let other = c
            .remove("tags")
            .map(serde_json::from_value::<Vec<String>>)
            .transpose()?
            .unwrap_or_default();
        if !primary.is_empty() || !other.is_empty() {
            let props = c
                .entry("properties")
                .or_insert_with(|| serde_json::json!({}))
                .as_object_mut()
                .context("Expected construct properties")?;
            for key in other.into_iter().chain([primary]).filter(|k| !k.is_empty()) {
                props.entry(key).or_insert(true.into());
            }
        }
        if c.get("folder").and_then(|v| v.as_bool()) == Some(true) {
            if !c.get("body").is_none_or(|v| v.is_null()) {
                c.insert("folder".into(), false.into());
                c.insert("group".into(), true.into());
            } else {
                entity.as_object_mut().unwrap().remove("transform");
            }
        }
    }
    Ok(serde_json::from_value(scene)?)
}
pub fn decode_scene(bytes: &[u8]) -> Result<SceneFile> {
    // Current scenes take a single typed parse. Components rejects legacy tag keys.
    let mut scene: SceneFile = match serde_json::from_slice(bytes) {
        Ok(scene) => scene,
        Err(_) => migrate_legacy_tags(bytes)?,
    };
    for e in &mut scene.entities {
        if e.components.folder {
            if e.components.body.is_some() {
                e.components.folder = false;
                e.components.group = true;
            } else {
                e.transform = Default::default();
            }
        }
    }
    let mut next = scene
        .entities
        .iter()
        .map(|e| e.id)
        .max()
        .unwrap_or_default();
    let mut parents = Vec::new();
    for visual in &mut scene.entities {
        if visual.mesh_kind.is_none() {
            continue;
        }
        let Some(mut body) = visual.components.body.take() else {
            continue;
        };
        next = next
            .checked_add(1)
            .context("Scene ID overflow during body migration")?;
        let kind = if body.contour { "Dynamic" } else { "RigidBody" };
        let mut parent =
            crate::ui::new_entity(next, &format!("{} {kind}", visual.name), None, false);
        parent.transform = visual.transform;
        parent.enabled = visual.enabled;
        visual.enabled = true;
        parent.components.parent = visual.components.parent.replace(next);
        parent.components.layer = visual.components.layer;
        parent.components.queryable = visual.components.queryable;
        body.attached = true;
        parent.components.body = Some(body);
        parents.push(parent);
    }
    scene.entities.extend(parents);
    Ok(scene)
}
pub fn save(name: &str, entities: &[SceneEntity], lighting: Lighting, create: bool) -> Result<()> {
    validate(entities)?;
    let dir = AssetManager::new(scene_dir(name)?)?;
    dir.create_folder("assets")?;
    let path = dir.resolve(&format!("{name}.ahscene"))?;
    ensure!(!create || !path.exists(), "Scene already exists");
    atomic_write(&path, &encode_scene(entities, lighting)?)
}
pub fn autosave(name: &str, entities: &[SceneEntity], lighting: Lighting) -> Result<()> {
    validate(entities)?;
    let dir = AssetManager::new(scene_dir(name)?)?;
    let path = dir.resolve(&format!("{name}.recovery"))?;
    let bytes = encode_scene(entities, lighting)?;
    let saved = load(name)?;
    if bytes != encode_scene(&saved.entities, saved.lighting)?
        && fs::read(&path).ok().as_ref() != Some(&bytes)
    {
        atomic_write(&path, &bytes)?;
    }
    Ok(())
}
fn encode_scene(entities: &[SceneEntity], lighting: Lighting) -> Result<Vec<u8>> {
    let mut doc = serde_json::json!({"entities":entities,"lighting":lighting});
    for entity in doc["entities"].as_array_mut().unwrap() {
        if entity["components"]["folder"] == true {
            entity.as_object_mut().unwrap().remove("transform");
        }
    }
    Ok(serde_json::to_vec_pretty(&doc)?)
}
pub fn prefab(assets: &AssetManager, path: &str) -> Result<Vec<SceneEntity>> {
    ensure!(path.ends_with(".ahprefab"), "Expected a .ahprefab path");
    let file = decode_scene(&fs::read(assets.resolve(path)?)?)?;
    validate(&file.entities)?;
    ensure!(
        file.entities
            .iter()
            .filter(|e| e.components.parent.is_none())
            .count()
            == 1,
        "A prefab needs one root"
    );
    Ok(file.entities)
}
pub fn save_prefab(
    assets: &AssetManager,
    path: &str,
    all: &[SceneEntity],
    root: u32,
) -> Result<()> {
    let ids = descendants(all, root);
    let mut group: Vec<_> = all
        .iter()
        .filter(|e| ids.contains(&e.id))
        .cloned()
        .collect();
    let top = group
        .iter_mut()
        .find(|e| e.id == root)
        .context("Select a prefab root")?;
    top.components.parent = None;
    validate(&group)?;
    let dest = assets.resolve(path)?;
    ensure!(
        path.ends_with(".ahprefab") && !dest.exists(),
        "Choose an unused .ahprefab path"
    );
    let data = encode_scene(&group, Lighting::default())?;
    fs::create_dir_all(dest.parent().context("Missing prefab folder")?)?;
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dest)?
        .write_all(&data)?;
    Ok(())
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, path)?;
    Ok(())
}

#[test]
fn legacy_properties_and_folders() -> Result<()> {
    let mut folder = crate::ui::new_entity(9, "Folder", None, false);
    folder.components.folder = true;
    folder.transform.position = [3., 4., 5.];
    let mut doc = serde_json::json!({"entities":[folder],"lighting":{}});
    let c = &mut doc["entities"][0]["components"];
    c["tag"] = "level".into();
    c["tags"] = serde_json::json!(["level", "hero", "count"]);
    c["properties"] = serde_json::json!({"count":4});
    let file = decode_scene(&serde_json::to_vec(&doc)?)?;
    validate(&file.entities)?;
    let props = &file.entities[0].components.properties;
    assert_eq!(props["hero"], ConstructProperty::Boolean(true));
    assert_eq!(props["level"], ConstructProperty::Boolean(true));
    assert_eq!(props["count"], ConstructProperty::Number(4.));
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_mesh_body_once() -> Result<()> {
        let mut mesh = crate::ui::new_entity(44, "Old", Some("cube"), false);
        mesh.transform.position = [1., 2., 3.];
        mesh.components.body = Some(Body {
            contour: true,
            ..Default::default()
        });
        let file = SceneFile {
            entities: vec![mesh],
            ..Default::default()
        };
        let migrated = decode_scene(&serde_json::to_vec(&file)?)?;
        let loaded = decode_scene(&encode_scene(&migrated.entities, migrated.lighting)?)?;
        validate(&loaded.entities)?;
        assert_eq!(loaded.entities.len(), 2);
        let [mesh, body] = &loaded.entities[..] else {
            unreachable!()
        };
        assert_eq!(mesh.id, 44);
        assert!(mesh.components.body.is_none());
        assert_eq!(mesh.components.parent, Some(body.id));
        assert_eq!(mesh.transform, body.transform);
        assert!(body.components.body.as_ref().unwrap().contour);
        Ok(())
    }
    #[test]
    fn scoped_assets_and_scene_roundtrip() -> Result<()> {
        assert!(scene_dir("../outside").is_err());
        let name = format!("RoundTrip{}", std::process::id());
        let dir = scene_dir(&name)?;
        ensure!(!dir.exists(), "Test scene already exists");
        let mut entity = crate::ui::new_entity(11, "Body", None, false);
        entity.components.body = Some(Default::default());
        let light = Lighting {
            wind: 2.5,
            ..Default::default()
        };
        let mut terrain = crate::ui::new_entity(12, "Hills", None, false);
        terrain.components.terrain = Some(Default::default());
        let mut folder = crate::ui::new_entity(13, "Level", None, false);
        folder.components.folder = true;
        folder
            .components
            .properties
            .insert("level".into(), ConstructProperty::Boolean(true));
        terrain.components.parent = Some(folder.id);
        let mut audio = crate::ui::new_entity(14, "Wind", None, false);
        audio.components.audio = Some(Default::default());
        let mut action = crate::ui::new_entity(15, "Leap", None, false);
        action.components.input_binding = Some(InputBinding {
            action: "Leap".into(),
            controls: vec!["Key.J".into()],
        });
        save(
            &name,
            &[entity, terrain, folder, audio, action],
            light,
            true,
        )?;
        assert!(save(&name, &[], light, true).is_err());
        let manager = AssetManager::project(&name)?;
        manager.save_graph("scene/local.ahimage", &Default::default(), true)?;
        assert!(
            manager
                .catalog()?
                .images
                .iter()
                .any(|n| n == "scene/local.ahimage")
        );
        assert!(manager.resolve("scene/../outside").is_err());
        assert!(
            AssetManager::project("")?
                .resolve("scene/local.ahimage")
                .is_err()
        );
        let loaded = load(&name)?;
        assert_eq!(loaded.lighting.wind, 2.5);
        assert!(loaded.entities[0].components.body.is_some());
        assert_eq!(
            loaded.entities[1].components.terrain,
            Some(Default::default())
        );
        assert!(loaded.entities[2].components.folder);
        assert!(loaded.entities[3].components.audio.is_some());
        assert_eq!(
            loaded.entities[4]
                .components
                .input_binding
                .as_ref()
                .unwrap()
                .controls,
            ["Key.J"]
        );
        save(&name, &[], light, false)?;
        assert!(load(&name)?.entities.is_empty());
        fs::remove_file(manager.resolve("scene/local.ahimage")?)?;
        fs::remove_file(dir.join(format!("{name}.ahscene")))?;
        fs::remove_dir(dir.join("assets"))?;
        fs::remove_dir(dir)?;
        Ok(())
    }
}
