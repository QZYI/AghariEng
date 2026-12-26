use crate::geometry::{MeshData, load_mesh};
use crate::material::{Catalog, Material};
use anyhow::{Context, Result, bail};
use std::{
    collections::HashMap,
    fs,
    path::{Component, Path, PathBuf},
};

pub struct AssetManager {
    root: PathBuf,
    scoped: bool,
    local: Option<Box<Self>>,
    pub graphs: crate::node_image::Graphs,
}

pub fn font_bytes(path: &Path) -> Result<Vec<u8>> {
    const LIMIT: usize = 32 * 1024 * 1024;
    anyhow::ensure!(
        fs::metadata(path)?.len() <= LIMIT as u64,
        "Font exceeds 32 MiB"
    );
    let bytes = fs::read(path)?;
    let bytes = if bytes.starts_with(b"wOF2") {
        anyhow::ensure!(
            bytes.len() >= 48 && u32::from_be_bytes(bytes[16..20].try_into()?) as usize <= LIMIT,
            "Invalid WOFF2 size"
        );
        woff2_patched::convert_woff2_to_ttf(&mut bytes.as_slice())
            .map_err(|e| anyhow::anyhow!("WOFF2 decoding failed: {e:?}"))?
    } else {
        bytes
    };
    anyhow::ensure!(
        bytes.len() <= LIMIT && ttf_parser::Face::parse(&bytes, 0).is_ok(),
        "Invalid or oversized font"
    );
    Ok(bytes)
}
impl AssetManager {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)
            .with_context(|| format!("failed to create assets directory {}", root.display()))?;
        Ok(Self {
            root: root.canonicalize()?,
            local: None,
            scoped: false,
            graphs: Default::default(),
        })
    }

    pub fn project(name: &str) -> Result<Self> {
        let mut assets = Self::new(crate::project::root().join("assets"))?;
        assets.scoped = true;
        if !name.is_empty() {
            let dir = Self::new(crate::project::scene_dir(name)?)?;
            assets.local = Some(Box::new(Self::new(dir.resolve("assets")?)?));
        }
        Ok(assets)
    }
    fn paths(&self) -> Result<Vec<String>> {
        let mut paths = Vec::new();
        self.collect_files(&self.root, &mut paths)?;
        if let Some(local) = &self.local {
            paths.extend(local.paths()?.into_iter().map(|p| format!("scene/{p}")));
        }
        paths.sort();
        Ok(paths)
    }
    pub fn copy_local_to(&self, name: &str) -> Result<()> {
        let Some(local) = &self.local else {
            return Ok(());
        };
        let base = crate::project::scene_dir(name)?;
        anyhow::ensure!(!base.exists(), "Save as requires an unused scene folder");
        let destination = Self::project(name)?;
        for source in local.paths()? {
            let target = destination.resolve(&format!("scene/{source}"))?;
            fs::create_dir_all(target.parent().context("missing local asset folder")?)?;
            let mut out = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(target)?;
            std::io::copy(&mut fs::File::open(local.resolve(&source)?)?, &mut out)?;
        }
        Ok(())
    }
    pub fn graph(&self, path: &str) -> Result<crate::node_image::Graph> {
        if let Some(graph) = self.graphs.get(path) {
            return Ok(graph.clone());
        }
        Ok(serde_json::from_slice(&fs::read(self.resolve(path)?)?)?)
    }
    pub fn animation(&self, name: &str) -> Result<crate::motion::Clip> {
        anyhow::ensure!(
            extension(Path::new(name)) == "ahmotion",
            "Expected .ahmotion"
        );
        let clip: crate::motion::Clip = serde_json::from_slice(&fs::read(self.resolve(name)?)?)?;
        clip.validate_any()?;
        Ok(clip)
    }
    pub fn save_animation(&self, name: &str, clip: &crate::motion::Clip) -> Result<()> {
        clip.validate_any()?;
        let path = self.resolve(name)?;
        anyhow::ensure!(
            name.ends_with(".ahmotion") && !path.exists(),
            "Choose an unused .ahmotion path"
        );
        fs::create_dir_all(path.parent().context("missing animation folder")?)?;
        use std::io::Write;
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?
            .write_all(&serde_json::to_vec_pretty(clip)?)?;
        Ok(())
    }
    pub fn save_graph(&self, name: &str, g: &crate::node_image::Graph, create: bool) -> Result<()> {
        let path = self.resolve(name)?;
        anyhow::ensure!(
            name.ends_with(".ahimage") && (!create || !path.exists()),
            "Choose an unused .ahimage path"
        );
        anyhow::ensure!(
            name.starts_with("scene/")
                || !g
                    .nodes
                    .iter()
                    .any(|n| n.image.replace('\\', "/").starts_with("scene/")),
            "Store images using local sources under scene/"
        );
        g.compile(self)?;
        fs::create_dir_all(path.parent().context("invalid image folder")?)?;
        crate::project::atomic_write(&path, &serde_json::to_vec_pretty(g)?)
    }
    pub fn catalog(&self) -> Result<Catalog> {
        let mut catalog = Catalog::default();
        let paths = self.paths()?;
        for path in paths {
            match extension(Path::new(&path)).as_str() {
                "obj" | "glb" | "gltf" => catalog.meshes.push(path),
                "png" | "jpg" | "jpeg" | "ahimage" => catalog.images.push(path),
                "otf" | "ttf" | "woff2" => catalog.fonts.push(path),
                "mp3" | "ogg" | "wav" | "flac" => catalog.audio.push(path),
                "wgsl" => {
                    let source = fs::read_to_string(self.resolve(&path)?)?;
                    let fields = crate::material::declarations(&source)
                        .with_context(|| format!("Shader {path}"))?;
                    catalog.declarations.insert(path.clone(), fields);
                    catalog.shaders.push(path)
                }
                "ahprefab" => catalog.prefabs.push(path),
                "ahmotion" => catalog.animations.push(path),
                "mat" => {
                    let material = serde_json::from_slice(&fs::read(self.resolve(&path)?)?)
                        .with_context(|| format!("invalid material {path}"))?;
                    catalog.materials.insert(path, material);
                }
                _ => {}
            }
        }
        for material in catalog.materials.values_mut() {
            if let Some(fields) = material
                .shader
                .as_ref()
                .and_then(|s| catalog.declarations.get(s))
            {
                material.bind_fields(fields);
            }
        }
        catalog.folders = self.folders()?;
        Ok(catalog)
    }
    pub fn folders(&self) -> Result<Vec<String>> {
        let mut result = Vec::new();
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let path = entry.path();
                result.push(
                    path.strip_prefix(&self.root)?
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
                stack.push(path);
            }
        }
        if let Some(local) = &self.local {
            result.extend(local.folders()?.into_iter().map(|p| format!("scene/{p}")));
        }
        result.sort();
        Ok(result)
    }

    pub fn resolve(&self, path: &str) -> Result<PathBuf> {
        let relative = safe_relative_path(path)?;
        if self.scoped
            && let Ok(rest) = relative.strip_prefix("scene")
        {
            return self
                .local
                .as_ref()
                .context("Save the scene before using scene/ assets")?
                .resolve(&rest.to_string_lossy());
        }
        let mut result = self.root.clone();
        for component in relative.components() {
            result.push(component);
            if let Ok(meta) = fs::symlink_metadata(&result)
                && meta.is_symlink()
            {
                bail!("asset links are unsupported");
            }
            if result.exists() && !result.canonicalize()?.starts_with(&self.root) {
                bail!("asset path escapes the project");
            }
        }
        Ok(result)
    }

    pub fn save_material(&self, name: &str, material: &Material, create: bool) -> Result<()> {
        let path = self.resolve(name)?;
        material.scope(name)?;
        if extension(&path) != "mat" {
            bail!("Material names must end with .mat");
        }
        fs::create_dir_all(path.parent().context("missing material folder")?)?;
        let json = serde_json::to_vec_pretty(material)?;
        use std::io::Write;
        fs::OpenOptions::new()
            .write(true)
            .truncate(!create)
            .create_new(create)
            .open(path)?
            .write_all(&json)?;
        Ok(())
    }

    pub fn list_meshes(&self) -> Result<Vec<String>> {
        let mut meshes = self.paths()?;
        meshes.retain(|p| matches!(extension(Path::new(p)).as_str(), "obj" | "glb" | "gltf"));
        meshes.sort();
        Ok(meshes)
    }

    pub fn load_catalog_meshes(&self, catalog: &Catalog) -> Result<HashMap<String, MeshData>> {
        self.decode_meshes(catalog.meshes.iter().cloned())
    }
    pub fn load_meshes(&self) -> Result<HashMap<String, MeshData>> {
        self.decode_meshes(self.list_meshes()?.into_iter())
    }
    fn decode_meshes(
        &self,
        paths: impl Iterator<Item = String>,
    ) -> Result<HashMap<String, MeshData>> {
        paths
            .map(|path| {
                let mesh = load_mesh(&self.resolve(&path)?)
                    .with_context(|| format!("failed to load asset `{path}`"))?;
                Ok((format!("asset:{path}"), mesh))
            })
            .collect()
    }

    pub fn create_folder(&self, folder: &str) -> Result<()> {
        let folder = safe_relative_path(folder)?;
        if folder.as_os_str().is_empty() {
            bail!("asset folder name cannot be empty");
        }
        let path = self.resolve(&folder.to_string_lossy())?;
        fs::create_dir_all(&path)
            .with_context(|| format!("failed to create asset folder {}", path.display()))
    }

    pub fn delete_asset(
        &self,
        key: &str,
        entities: &[crate::script::SceneEntity],
        catalog: &Catalog,
    ) -> Result<()> {
        anyhow::ensure!(self.paths()?.iter().any(|p| p == key), "Unknown asset");
        let refs =
            serde_json::to_string(&(entities, &catalog.materials.values().collect::<Vec<_>>()))?;
        for name in [key.to_owned(), format!("asset:{key}")] {
            anyhow::ensure!(
                !refs.contains(&serde_json::to_string(&name)?),
                "Asset in use by scene or material"
            );
        }
        for graph in catalog
            .images
            .iter()
            .filter(|p| p.ends_with(".ahimage") && *p != key)
        {
            anyhow::ensure!(
                !self.graph(graph)?.nodes.iter().any(|n| n.image == key),
                "Used by {graph}"
            );
        }
        fs::remove_file(self.resolve(key)?)?;
        Ok(())
    }
    pub fn import_asset(&self, source: &Path, folder: &str) -> Result<String> {
        let extension = source
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if extension == "blend" {
            return crate::blender::convert(self, source, folder);
        }
        if !matches!(
            extension.as_str(),
            "obj"
                | "gltf"
                | "glb"
                | "png"
                | "jpg"
                | "jpeg"
                | "wgsl"
                | "mat"
                | "ahimage"
                | "ahmotion"
                | "ahprefab"
                | "mp3"
                | "ogg"
                | "wav"
                | "flac"
                | "ttf"
                | "otf"
                | "woff2"
        ) {
            bail!(
                "expected Blender, OBJ, glTF, GLB, PNG, JPEG, MP3, OGG, WAV, FLAC, TTF, OTF, WOFF2, WGSL, .ahprefab, .ahimage, .ahmotion or .mat"
            );
        }
        let source = source
            .canonicalize()
            .with_context(|| format!("asset source {} does not exist", source.display()))?;
        if !source.is_file() {
            bail!("asset source {} is not a file", source.display());
        }
        let is_mesh = matches!(extension.as_str(), "obj" | "gltf" | "glb");
        if extension == "ahprefab" {
            let file = crate::project::decode_scene(&fs::read(&source)?)?;
            crate::project::validate(&file.entities)?;
            anyhow::ensure!(
                file.entities
                    .iter()
                    .filter(|e| e.components.parent.is_none())
                    .count()
                    == 1,
                "A prefab needs one root"
            );
        } else if extension == "ahmotion" {
            let clip: crate::motion::Clip = serde_json::from_slice(&fs::read(&source)?)?;
            clip.validate_any()?;
        } else if extension == "ahimage" {
            let graph: crate::node_image::Graph = serde_json::from_slice(&fs::read(&source)?)?;
            graph.compile(self)?;
            anyhow::ensure!(
                folder.starts_with("scene/")
                    || folder == "scene"
                    || !graph.nodes.iter().any(|n| n.image.starts_with("scene/")),
                "Store images using local sources under scene/"
            );
        } else if extension == "mat" {
            let mat: Material =
                serde_json::from_slice(&fs::read(&source)?).context("invalid Aghari material")?;
            mat.scope(&folder.replace('\\', "/"))?;
            mat.validate(&self.catalog()?)?;
        } else if matches!(extension.as_str(), "wav" | "mp3" | "ogg" | "flac") {
            crate::audio::decode(&source)?;
        } else if matches!(extension.as_str(), "ttf" | "otf" | "woff2") {
            font_bytes(&source)?;
        } else if extension == "wgsl" {
            fs::read_to_string(&source)?;
        } else if !is_mesh {
            decode_image(&source)?;
        } else {
            load_mesh(&source)
                .with_context(|| format!("source mesh {} could not be loaded", source.display()))?;
        }
        let folder = safe_relative_path(folder)?;
        let destination_dir = self.resolve(&folder.to_string_lossy())?;
        fs::create_dir_all(&destination_dir).with_context(|| {
            format!(
                "failed to create asset folder {}",
                destination_dir.display()
            )
        })?;
        let file_name = source
            .file_name()
            .context("asset source path has no file name")?;
        let destination = destination_dir.join(file_name);
        if destination.exists() && destination.canonicalize()? == source {
            return self.relative_asset_path(&destination);
        }
        if destination.exists() {
            bail!(
                "asset `{}` already exists; choose a different folder or source filename",
                destination.display()
            );
        }
        copy_gltf_dependencies(&source, &destination, &extension)?;
        fs::copy(&source, &destination)
            .with_context(|| format!("failed to copy asset {} into assets", source.display()))?;
        let relative = self.relative_asset_path(&destination)?;
        if is_mesh {
            load_mesh(&destination)
                .with_context(|| format!("imported asset `{relative}` could not be loaded"))?;
        }
        Ok(relative)
    }

    fn relative_asset_path(&self, path: &Path) -> Result<String> {
        if let Some(local) = &self.local
            && path.starts_with(&local.root)
        {
            return Ok(format!("scene/{}", local.relative_asset_path(path)?));
        }
        let relative = path
            .strip_prefix(&self.root)
            .context("imported asset escaped the assets directory")?;
        Ok(relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"))
    }

    fn collect_files(&self, directory: &Path, output: &mut Vec<String>) -> Result<()> {
        for entry in fs::read_dir(directory)
            .with_context(|| format!("failed to read asset directory {}", directory.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_symlink() {
                continue;
            }
            if path.is_dir() {
                self.collect_files(&path, output)?;
            } else if path.is_file() {
                let relative = path
                    .strip_prefix(&self.root)
                    .context("asset path escaped the assets directory")?;
                output.push(
                    relative
                        .components()
                        .map(|component| component.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/"),
                );
            }
        }
        Ok(())
    }
}

pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub fn decode_image(path: &Path) -> Result<image::RgbaImage> {
    let mut reader = image::ImageReader::open(path)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    Ok(reader.decode()?.into_rgba8())
}

fn safe_relative_path(path: &str) -> Result<PathBuf> {
    let path = path.trim().replace('\\', "/");
    let relative = Path::new(&path);
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        bail!("asset path must stay inside the assets directory");
    }
    Ok(relative.to_path_buf())
}

fn copy_gltf_dependencies(source: &Path, destination: &Path, extension: &str) -> Result<()> {
    if extension != "gltf" {
        return Ok(());
    }

    let document: serde_json::Value = serde_json::from_slice(
        &fs::read(source).with_context(|| format!("failed to read glTF {}", source.display()))?,
    )
    .with_context(|| format!("glTF {} contains invalid JSON", source.display()))?;
    let mut uris = Vec::new();
    for section in ["buffers", "images"] {
        if let Some(items) = document.get(section).and_then(serde_json::Value::as_array) {
            for item in items {
                if let Some(uri) = item.get("uri").and_then(serde_json::Value::as_str)
                    && !uri.starts_with("data:")
                {
                    uris.push(uri);
                }
            }
        }
    }
    let source_root = source
        .parent()
        .context("glTF source has no parent directory")?
        .canonicalize()?;
    let destination_root = destination
        .parent()
        .context("asset destination has no parent directory")?;
    let mut resources = Vec::new();
    for uri in uris {
        let relative = safe_relative_path(uri)?;
        let uri_path = relative.as_path();
        if uri_path.is_absolute() {
            bail!("glTF external resources must use paths relative to the source file");
        }
        let source_resource = source_root.join(uri_path).canonicalize().with_context(|| {
            format!("glTF resource `{uri}` does not exist next to the source file")
        })?;
        if !source_resource.starts_with(&source_root) || !source_resource.is_file() {
            bail!("glTF resource `{uri}` must remain within the source directory");
        }
        let destination_resource = AssetManager::new(destination_root)?.resolve(uri)?;
        if destination_resource.exists() {
            if destination_resource.canonicalize()? == source_resource {
                continue;
            }
            bail!(
                "glTF resource destination `{}` already exists",
                destination_resource.display()
            );
        }
        resources.push((source_resource, destination_resource, uri.to_owned()));
    }
    for (source_resource, destination_resource, uri) in resources {
        if let Some(parent) = destination_resource.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&source_resource, &destination_resource)
            .with_context(|| format!("failed to copy glTF resource `{uri}`"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_materials_and_shader_catalog_stay_inside_project() -> Result<()> {
        let root = std::env::temp_dir().join(format!("aghari-materials-{}", std::process::id()));
        let manager = AssetManager::new(root.join("assets"))?;
        for file in ["color.png", "normal.jpg", "ao.jpeg"] {
            let path = root.join(file);
            image::RgbImage::from_pixel(2, 2, image::Rgb([15, 40, 120])).save(&path)?;
            manager.import_asset(&path, "textures")?;
        }
        manager.create_folder("empty/nested")?;
        assert!(manager.folders()?.contains(&"empty/nested".to_owned()));
        let shader = root.join("lit.wgsl");
        fs::write(&shader, "fn test(){}")?;
        manager.import_asset(&shader, "")?;
        let catalog = manager.catalog()?;
        assert_eq!(catalog.images.len(), 3);
        assert_eq!(catalog.shaders, ["lit.wgsl"]);
        assert!(catalog.meshes.is_empty());
        let mut mat = Material::default();
        for slot in crate::material::MAPS {
            mat.maps.insert(slot.into(), catalog.images[0].clone());
        }
        mat.shader = Some("lit.wgsl".into());
        mat.validate(&catalog)?;
        manager.save_material("rock.mat", &mat, true)?;
        assert_eq!(manager.catalog()?.materials["rock.mat"], mat);
        assert!(manager.save_material("rock.mat", &mat, true).is_err());
        let file = root.join("external.mat");
        fs::write(&file, serde_json::to_vec(&mat)?)?;
        assert_eq!(
            manager.import_asset(&file, "surfaces")?,
            "surfaces/external.mat"
        );
        assert_eq!(manager.catalog()?.materials["surfaces/external.mat"], mat);
        fs::write(&file, b"invalid")?;
        assert!(manager.import_asset(&file, "").is_err());
        assert!(!root.join("assets/external.mat").exists());
        assert!(manager.save_material("../outside.mat", &mat, true).is_err());
        let refs = manager.catalog()?;
        assert!(manager.delete_asset("../outside.mat", &[], &refs).is_err());
        assert!(manager.delete_asset("lit.wgsl", &[], &refs).is_err());
        assert!(
            manager
                .delete_asset(&catalog.images[0], &[], &refs)
                .is_err()
        );
        manager.delete_asset("surfaces/external.mat", &[], &refs)?;
        assert!(
            !manager
                .catalog()?
                .materials
                .contains_key("surfaces/external.mat")
        );
        mat.maps.insert("ColorMap".into(), "../outside.png".into());
        assert!(mat.validate(&catalog).is_err());
        fs::write(root.join("bad.png"), "bad data")?;
        assert!(manager.import_asset(&root.join("bad.png"), "").is_err());
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn imports_obj_into_managed_folders_and_rejects_parent_paths() -> Result<()> {
        let test_root =
            std::env::temp_dir().join(format!("aghari-engine-assets-{}", std::process::id()));
        let asset_root = test_root.join("assets");
        let source = test_root.join("source.obj");
        fs::create_dir_all(&test_root)?;
        fs::write(&source, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n")?;
        let result = (|| {
            let manager = AssetManager::new(&asset_root)?;
            manager.create_folder("models/props")?;
            assert!(manager.create_folder("../outside").is_err());
            let imported = manager.import_asset(&source, "models/props")?;
            assert_eq!(imported, "models/props/source.obj");
            assert_eq!(manager.list_meshes()?, [imported]);
            assert_eq!(manager.load_meshes()?.len(), 1);
            Ok(())
        })();
        let _ = fs::remove_dir_all(&test_root);
        result
    }

    #[test]
    fn imports_gltf_with_its_external_buffer() -> Result<()> {
        let test_root =
            std::env::temp_dir().join(format!("aghari-engine-gltf-assets-{}", std::process::id()));
        let source_root = test_root.join("source");
        let asset_root = test_root.join("project").join("assets");
        fs::create_dir_all(&source_root)?;
        let source = source_root.join("mesh.gltf");
        let mut bytes = Vec::new();
        for value in [0.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for index in [0_u16, 1, 2] {
            bytes.extend_from_slice(&index.to_le_bytes());
        }
        fs::write(source_root.join("mesh.bin"), bytes)?;
        fs::write(
            &source,
            r#"{
              "asset":{"version":"2.0"},
              "buffers":[{"uri":"mesh.bin","byteLength":42}],
              "bufferViews":[
                {"buffer":0,"byteOffset":0,"byteLength":36,"target":34962},
                {"buffer":0,"byteOffset":36,"byteLength":6,"target":34963}
              ],
              "accessors":[
                {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
                {"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}
              ],
              "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}]
            }"#,
        )?;
        let result = (|| {
            let manager = AssetManager::new(&asset_root)?;
            assert_eq!(
                manager.import_asset(&source, "characters")?,
                "characters/mesh.gltf"
            );
            assert!(asset_root.join("characters/mesh.bin").is_file());
            assert_eq!(manager.load_meshes()?.len(), 1);
            Ok(())
        })();
        let _ = fs::remove_dir_all(&test_root);
        result
    }
}
