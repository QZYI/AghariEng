use super::*;
use crate::assets::AssetManager;
use std::fs;

pub(crate) const PARTS: &[(&str, &str)] = &[
    ("common", include_str!("../shaders/common.wgsl")),
    ("fullscreen", include_str!("../shaders/fullscreen.wgsl")),
    ("mesh", include_str!("../shaders/mesh.wgsl")),
    ("overlay", include_str!("../shaders/overlay.wgsl")),
    ("grass", include_str!("../shaders/grass.wgsl")),
    ("water", include_str!("../shaders/water.wgsl")),
    ("particles", include_str!("../shaders/particles.wgsl")),
    ("post", include_str!("../shaders/post.wgsl")),
    ("resolve", include_str!("../shaders/resolve.wgsl")),
    ("screen", include_str!("../shaders/screen.wgsl")),
    ("graph", include_str!("../shaders/graph.wgsl")),
    ("mip", include_str!("../shaders/mip.wgsl")),
];
#[derive(Default)]
pub(super) struct Core(HashMap<&'static str, String>);
impl Core {
    pub fn load() -> Result<Self> {
        if std::env::args().any(|a| a == "--builtin-shaders") {
            return Ok(Self::default());
        }
        Self::project(None)
    }
    fn project(candidate: Option<(&str, &str)>) -> Result<Self> {
        let manager = AssetManager::project("")?;
        let mut parts = HashMap::new();
        for &(key, _) in PARTS {
            let path = manager.resolve(&format!("Core/{key}.wgsl"))?;
            if let Some((_, source)) = candidate.filter(|(name, _)| *name == key) {
                parts.insert(key, source.to_owned());
            } else if path.try_exists()?
                && !manager
                    .resolve(&format!("Core/{key}.disabled"))?
                    .try_exists()?
            {
                let code = fs::read_to_string(&path)?;
                anyhow::ensure!(!code.trim().is_empty(), "Empty override {}", path.display());
                parts.insert(key, code);
            }
        }
        Ok(Self(parts))
    }
    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or_else(
            || {
                PARTS
                    .iter()
                    .find(|p| p.0 == key)
                    .expect("known core shader")
                    .1
            },
            String::as_str,
        )
    }
}
pub(crate) fn check(key: &str, source: &str) -> Result<()> {
    anyhow::ensure!(!source.trim().is_empty(), "Shader source is empty");
    let core = Core::project(Some((key, source)))?;
    super::passes::validate_core(&core)
}

pub(crate) fn save(
    manager: &AssetManager,
    key: &str,
    source: &str,
    previous: Option<&str>,
    enable: bool,
) -> Result<()> {
    anyhow::ensure!(PARTS.iter().any(|p| p.0 == key), "Unknown shader");
    manager.create_folder("Core")?;
    let path = manager.resolve(&format!("Core/{key}.wgsl"))?;
    let flag = manager.resolve(&format!("Core/{key}.disabled"))?;
    let disk = if path.try_exists()? {
        Some(fs::read_to_string(&path)?)
    } else {
        None
    };
    anyhow::ensure!(
        disk.as_deref() == previous,
        "Source changed outside the editor. Reload before saving."
    );
    if enable {
        check(key, source)?;
        if previous != Some(source) {
            crate::project::atomic_write(&path, source.as_bytes())?;
        }
        if flag.try_exists()? {
            fs::remove_file(flag)?;
        }
    } else {
        crate::project::atomic_write(&flag, b"Use built-in shader")?;
    }
    Ok(())
}
