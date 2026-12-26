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
        let manager = AssetManager::project("")?;
        let mut parts = HashMap::new();
        for &(key, _) in PARTS {
            let path = manager.resolve(&format!("Core/{key}.wgsl"))?;
            if path.try_exists()? {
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
pub(crate) fn export(manager: &AssetManager, key: &str) -> Result<String> {
    use std::io::Write;
    let (_, source) = PARTS
        .iter()
        .find(|p| p.0 == key)
        .context("Unknown core shader")?;
    let name = format!("Core/{key}.wgsl");
    manager.create_folder("Core")?;
    fs::File::create_new(manager.resolve(&name)?)?.write_all(source.as_bytes())?;
    Ok(name)
}
