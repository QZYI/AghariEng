use crate::{assets::AssetManager, script::SceneEntity};
use anyhow::{Context, Result, ensure};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs::File, io::BufReader, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioSource {
    pub clip: Option<String>,
    pub volume: f32,
    pub bus: String,
    #[serde(skip_serializing)]
    pub gain: f32,
    pub pitch: f32,
    pub looping: bool,
    pub playing: bool,
    pub paused: bool,
    pub generation: u32,
    pub spatial: bool,
    pub range: f32,
}
impl Default for AudioSource {
    fn default() -> Self {
        Self {
            clip: None,
            volume: 1.,
            bus: "Master".into(),
            gain: 1.,
            pitch: 1.,
            looping: false,
            playing: false,
            paused: false,
            generation: 0,
            spatial: false,
            range: 20.,
        }
    }
}
impl AudioSource {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (0.0..=16.).contains(&self.gain)
                && (0.0..=4.).contains(&self.volume)
                && (0.05..=4.).contains(&self.pitch)
                && self.range.is_finite()
                && self.range > 0.,
            "Invalid audio volume, pitch or range"
        );
        Ok(())
    }
}
pub fn decode(path: &Path) -> Result<Decoder<BufReader<File>>> {
    Ok(Decoder::new(BufReader::new(File::open(path)?))?)
}
struct Voice {
    clip: String,
    generation: u32,
    looping: bool,
    sink: Sink,
}
#[derive(Default)]
pub struct Mixer {
    voices: HashMap<u32, Voice>,
    output: Option<(OutputStream, OutputStreamHandle)>,
}
impl Mixer {
    pub fn sync(&mut self, assets: &AssetManager, entities: &[SceneEntity]) -> Result<Vec<u32>> {
        let mut ended = Vec::new();
        self.voices.retain(|id, _| {
            entities.iter().any(|e| {
                e.id == *id
                    && e.components
                        .audio
                        .as_ref()
                        .is_some_and(|s| s.playing && s.clip.is_some())
                    && crate::project::visible(entities, e)
            })
        });
        let listener = entities
            .iter()
            .find(|e| e.is_camera && e.camera.active)
            .map_or([0.; 3], |e| e.camera.position);
        for e in entities {
            let Some(s) = &e.components.audio else {
                continue;
            };
            let Some(path) = &s.clip else { continue };
            if !s.playing || !crate::project::visible(entities, e) {
                continue;
            }
            s.validate()?;
            if self.voices.get(&e.id).is_none_or(|v| {
                v.clip != *path || v.generation != s.generation || v.looping != s.looping
            }) {
                let decoder =
                    decode(&assets.resolve(path)?).with_context(|| format!("Audio {path}"))?;
                if self.output.is_none() {
                    self.output = Some(OutputStream::try_default()?)
                }
                let sink = Sink::try_new(&self.output.as_ref().unwrap().1)?;
                sink.pause();
                if s.looping {
                    sink.append(decoder.repeat_infinite())
                } else {
                    sink.append(decoder)
                }
                self.voices.insert(
                    e.id,
                    Voice {
                        sink,
                        clip: path.clone(),
                        generation: s.generation,
                        looping: s.looping,
                    },
                );
            }
            let sink = &self.voices[&e.id].sink;
            if sink.empty() {
                ended.push(e.id);
                continue;
            }
            let gain = if s.spatial {
                let d2 = e
                    .transform
                    .position
                    .iter()
                    .zip(listener)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>();
                (1. - d2.sqrt() / s.range).clamp(0., 1.).powi(2)
            } else {
                1.
            };
            sink.set_volume(s.volume * gain * s.gain);
            sink.set_speed(s.pitch);
            if s.paused { sink.pause() } else { sink.play() }
        }
        Ok(ended)
    }
}
