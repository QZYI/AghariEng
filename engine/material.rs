use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Filtering {
    Nearest,
    Bilinear,
    #[default]
    Trilinear,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum AntiAliasing {
    Off,
    #[default]
    #[serde(rename = "FXAA")]
    Fxaa,
    #[serde(rename = "SMAA")]
    Smaa,
    #[serde(rename = "MSAA")]
    Msaa,
}
pub const MAPS: [&str; 9] = [
    "ColorMap",
    "NormalMap",
    "RoughnessMap",
    "MetalnessMap",
    "AlbedoMap",
    "AOMap",
    "DisplacementMap",
    "OpacityMap",
    "EmissiveMap",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Surface {
    #[default]
    Standard,
    Water,
    Grass,
    Cloud,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PhysicalProperties {
    pub enabled: bool,
    pub friction: f32,
    pub bounce: f32,
}
impl Default for PhysicalProperties {
    fn default() -> Self {
        Self {
            enabled: false,
            friction: 0.5,
            bounce: 0.1,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Material {
    pub physics: PhysicalProperties,
    pub filter: Filtering,
    pub source: Option<String>,
    pub maps: BTreeMap<String, String>,
    pub surface: Surface,
    pub roughness: f32,
    pub metalness: f32,
    pub displacement: f32,
    pub opacity: f32,
    pub emissive: [f32; 3],
    pub intensity: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uniforms: Vec<[f32; 4]>,
    pub tiling: f32,
    pub motion: f32,
    pub shader: Option<String>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            filter: Default::default(),
            physics: Default::default(),
            source: None,
            maps: Default::default(),
            surface: Surface::Standard,
            roughness: 0.72,
            metalness: 0.,
            displacement: 0.15,
            opacity: 1.,
            emissive: [1.; 3],
            intensity: 0.,
            names: Vec::new(),
            uniforms: Vec::new(),
            tiling: 1.,
            motion: 1.,
            shader: None,
        }
    }
}

#[derive(Clone, Default, Serialize)]
pub struct Catalog {
    pub folders: Vec<String>,
    #[serde(skip)]
    pub declarations: BTreeMap<String, Vec<(String, [f32; 4])>>,
    pub animations: Vec<String>,
    pub prefabs: Vec<String>,
    pub meshes: Vec<String>,
    pub images: Vec<String>,
    pub audio: Vec<String>,
    pub fonts: Vec<String>,
    pub shaders: Vec<String>,
    pub materials: BTreeMap<String, Material>,
}

#[test]
fn shader_fields_preserve_named_edits() -> Result<()> {
    let mut m = Material::default();
    m.bind_fields(&declarations(
        "// @property Tint 1 0 0 1\n// @property Gain 0.2",
    )?);
    m.uniforms[1][0] = 0.7;
    m.bind_fields(&declarations("// @property Gain 1\n// @property Bias 0.1")?);
    assert_eq!(m.uniforms, [[0.7, 0., 0., 0.], [0.1, 0., 0., 0.]]);
    assert!(declarations("// @property x 0\n// @property x 1").is_err());
    assert!(declarations("// @property x NaN").is_err());
    Ok(())
}
pub fn declarations(source: &str) -> Result<Vec<(String, [f32; 4])>> {
    let mut fields = Vec::new();
    for line in source
        .lines()
        .filter_map(|s| s.trim().strip_prefix("// @property "))
    {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or_default();
        let numbers = words
            .map(str::parse::<f32>)
            .collect::<Result<Vec<_>, _>>()?;
        anyhow::ensure!(
            !name.is_empty()
                && fields.len() < 16
                && !fields.iter().any(|(n, _): &(String, _)| n == name)
                && (1..=4).contains(&numbers.len())
                && numbers.iter().all(|n| n.is_finite()),
            "Invalid WGSL property: {line}"
        );
        let mut slot = [0.; 4];
        slot[..numbers.len()].copy_from_slice(&numbers);
        fields.push((name.into(), slot));
    }
    Ok(fields)
}

impl Material {
    pub fn bind_fields(&mut self, fields: &[(String, [f32; 4])]) {
        if fields.is_empty() {
            return;
        }
        self.uniforms = fields
            .iter()
            .enumerate()
            .map(|(i, (key, default))| {
                let index = if self.names.is_empty() {
                    Some(i)
                } else {
                    self.names.iter().position(|name| name == key)
                };
                index
                    .and_then(|i| self.uniforms.get(i))
                    .copied()
                    .unwrap_or(*default)
            })
            .collect();
        self.names = fields.iter().map(|(name, _)| name.clone()).collect();
    }

    pub fn scope(&self, name: &str) -> Result<()> {
        if !name.starts_with("scene/")
            && name != "scene"
            && self
                .maps
                .values()
                .chain(self.shader.iter())
                .any(|p| p.starts_with("scene/"))
        {
            bail!("Store materials using local assets under scene/");
        }
        Ok(())
    }
    pub fn validate(&self, catalog: &Catalog) -> Result<()> {
        self.validate_runtime(catalog, &Default::default())
    }
    pub fn validate_runtime(
        &self,
        catalog: &Catalog,
        graphs: &crate::node_image::Graphs,
    ) -> Result<()> {
        for (slot, path) in &self.maps {
            if !MAPS.contains(&slot.as_str())
                || !(catalog.images.contains(path) || graphs.contains_key(path))
            {
                bail!("Unknown map or image {slot} = {path}");
            }
        }
        if let Some(shader) = &self.shader
            && !catalog.shaders.contains(shader)
        {
            bail!("Missing shader {shader}");
        }
        if !(0.0..=1.0).contains(&self.physics.friction)
            || !(0.0..=1.0).contains(&self.physics.bounce)
            || !(0.0..=1.0).contains(&self.metalness)
            || !(0.0..=1.0).contains(&self.roughness)
            || !(0.001..=1000.).contains(&self.tiling)
            || !self.displacement.is_finite()
            || !self.motion.is_finite()
            || !(0.0..=1.).contains(&self.opacity)
            || !(0.0..=10000.).contains(&self.intensity)
            || !self.emissive.iter().all(|v| (0.0..=1.).contains(v))
            || self.names.len() > 16
            || self
                .names
                .iter()
                .enumerate()
                .any(|(i, n)| n.trim().is_empty() || self.names[..i].contains(n))
            || self.uniforms.len() > 16
            || self.uniforms.iter().flatten().any(|v| !v.is_finite())
        {
            bail!("Invalid material parameters");
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lighting {
    pub aa: AntiAliasing,
    pub occlusion: bool,
    pub streaming: bool,
    pub sun: [f32; 3],
    pub sunlight: [f32; 3],
    pub sky: [f32; 3],
    pub haze: [f32; 3],
    pub intensity: f32,
    pub indirect: f32,
    pub shadow: f32,
    pub shadow_range: f32,
    pub ao: f32,
    pub bloom: f32,
    pub threshold: f32,
    pub fog: f32,
    pub exposure: f32,
    pub saturation: f32,
    pub contrast: f32,
    pub warmth: f32,
    pub clouds: f32,
    pub wind: f32,
    pub stylize: f32,
    pub haze_height: f32,
    pub haze_base: f32,
    pub haze_start: f32,
    pub water_absorption: f32,
    pub reflections: f32,
    pub waves: f32,
    pub caustics: f32,
    pub foam: f32,
    pub grass_render_distance: f32,
    pub grass_variation: f32,
    pub grass_blend: f32,
    pub grass_density: f32,
    pub grass_height: f32,
    pub flowers: f32,
}
impl Default for Lighting {
    fn default() -> Self {
        Self {
            aa: Default::default(),
            occlusion: true,
            streaming: true,
            sun: [-0.48, 0.82, -0.36],
            sunlight: [1., 0.88, 0.69],
            sky: [0.028, 0.19, 0.62],
            haze: [0.53, 0.78, 1.],
            intensity: 3.1,
            indirect: 0.85,
            shadow: 0.88,
            shadow_range: 32.,
            ao: 0.8,
            bloom: 0.18,
            threshold: 0.97,
            fog: 0.009,
            exposure: 0.87,
            saturation: 1.05,
            contrast: 1.08,
            warmth: 0.02,
            clouds: 0.49,
            wind: 0.35,
            stylize: 0.65,
            haze_height: 11.,
            haze_base: 0.,
            haze_start: 7.,
            water_absorption: 1.,
            reflections: 1.,
            waves: 1.,
            caustics: 1.,
            foam: 1.,
            grass_render_distance: 1.,
            grass_blend: 0.,
            grass_variation: 0.22,
            grass_density: 300.,
            grass_height: 0.235,
            flowers: 0.019,
        }
    }
}
