use serde::Deserialize;
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
pub enum Variant {
    #[default]
    Fbm,
    Ridged,
    Billowed,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Noise {
    pub seed: u32,
    pub octaves: u32,
    pub frequency: f32,
    pub lacunarity: f32,
    pub gain: f32,
    pub warp: f32,
    pub variant: Variant,
}
impl Default for Noise {
    fn default() -> Self {
        Self {
            seed: 42,
            octaves: 5,
            frequency: 3.,
            lacunarity: 2.,
            gain: 0.47,
            warp: 0.16,
            variant: Variant::Fbm,
        }
    }
}

// Periodic gradient noise. Wrap the lattice, not the sample coordinates,
// so both the value and the first derivative agree at opposite edges.
fn field(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (x, y) = (x * period as f32, y * period as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (u, v) = (x - x.floor(), y - y.floor());
    let dot = |a: i32, b: i32| {
        let mut h = seed
            ^ ((i + a).rem_euclid(period) as u32).wrapping_mul(0x9e3779b9)
            ^ ((j + b).rem_euclid(period) as u32).wrapping_mul(0x85ebca6b);
        h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
        h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
        let (s, c) = (h as f32 * (std::f32::consts::TAU / u32::MAX as f32)).sin_cos();
        c * (u - a as f32) + s * (v - b as f32)
    };
    let fade = |t: f32| t * t * t * (t * (t * 6. - 15.) + 10.);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(dot(0, 0), dot(1, 0), fade(u)),
        mix(dot(0, 1), dot(1, 1), fade(u)),
        fade(v),
    )
}
impl Noise {
    pub fn sample(self, x: f32, y: f32) -> f32 {
        let (mut x, mut y) = (x.rem_euclid(1.), y.rem_euclid(1.));
        let warp = self.warp.clamp(0., 0.6);
        let dx = field(x, y, 3, self.seed ^ 0xb1a2);
        let dy = field(x, y, 3, self.seed ^ 0xc59e);
        x += warp * dx;
        y += warp * dy;
        let (mut freq, mut amp, mut sum, mut total) = (self.frequency.clamp(1., 16.), 1., 0., 0.);
        for octave in 0..self.octaves.clamp(1, 10) {
            // Suppress frequencies that the 64-cell height grid cannot represent.
            let weight = amp * ((24. - freq) / 8.).clamp(0., 1.);
            if weight <= 0. {
                break;
            }
            let n = field(
                x + 0.317 + octave as f32 * 0.137,
                y + 0.571,
                freq.round() as i32,
                self.seed.wrapping_add(octave),
            ) * 1.65;
            sum += weight
                * match self.variant {
                    Variant::Fbm => n,
                    Variant::Ridged => 0.62 - 1.9 * n.abs(),
                    Variant::Billowed => 1.9 * n.abs() - 0.62,
                };
            total += weight;
            freq *= self.lacunarity.clamp(1.1, 3.5);
            amp *= self.gain.clamp(0., 1.);
        }
        sum / total
    }
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        use Variant::*;
        ui.horizontal(|ui| {
            for (v, label) in [(Fbm, "fBm"), (Ridged, "Ridged"), (Billowed, "Billowed")] {
                ui.selectable_value(&mut self.variant, v, label);
            }
        });
        ui.add(egui::DragValue::new(&mut self.seed).prefix("Seed  "))
            .on_hover_text("Repeat the same terrain with this number");
        ui.add(egui::Slider::new(&mut self.octaves, 1..=10).text("Octaves"));
        ui.add(egui::Slider::new(&mut self.frequency, 1.0..=16.).text("Frequency"));
        ui.add(egui::Slider::new(&mut self.lacunarity, 1.1..=3.5).text("Lacunarity"));
        ui.add(egui::Slider::new(&mut self.gain, 0.0..=1.).text("Gain"));
        ui.add(egui::Slider::new(&mut self.warp, 0.0..=0.6).text("Warp"));
        let response = ui
            .horizontal(|ui| {
                crate::icons::mark(ui, crate::icons::Icon::Image, crate::icons::TEAL);
                ui.label("Noise preview");
            })
            .response
            .on_hover_text("Height field before applying the brush");
        response.context_menu(|ui| {
            if ui.button("Reset noise").clicked() {
                *self = Default::default();
                ui.close();
            }
        });
        let id = ui.scope_id().with("noise-preview");
        let preview = ui.data_mut(|d| d.get_temp::<(Noise, egui::TextureHandle)>(id));
        let tex = if let Some((_, tex)) = preview.filter(|(n, _)| n == self) {
            tex
        } else {
            let pixels = (0..65 * 65)
                .map(|k| {
                    let v = self.sample((k % 65) as f32 / 64., (k / 65) as f32 / 64.);
                    egui::Color32::from_gray((120. + v * 170.) as u8)
                })
                .collect();
            let tex = ui.ctx().load_texture(
                "noise preview",
                egui::ColorImage::new([65, 65], pixels),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|d| d.insert_temp(id, (*self, tex.clone())));
            tex
        };
        ui.image((tex.id(), egui::Vec2::splat(130.)));
    }
}

#[test]
fn periodic_noise() {
    for variant in [Variant::Fbm, Variant::Ridged, Variant::Billowed] {
        let n = Noise {
            variant,
            ..Default::default()
        };
        for k in 0..65 {
            let t = k as f32 / 64.;
            assert_eq!(n.sample(t, 0.), n.sample(t, 1.));
            assert_eq!(n.sample(0., t), n.sample(1., t));
        }
        assert_ne!(n.sample(0.1, 0.4), Noise { seed: 7, ..n }.sample(0.1, 0.4));
    }
}
