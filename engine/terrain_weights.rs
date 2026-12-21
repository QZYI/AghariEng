use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const EDGE: usize = 256;
pub const COUNT: usize = EDGE * EDGE;

// One byte per material per sample. Store runs to avoid copying empty areas
// across the scene JSON and scripting boundary every frame.
pub fn serialize<S: Serializer>(maps: &[Vec<u8>], s: S) -> Result<S::Ok, S::Error> {
    maps.iter()
        .map(|m| {
            m.chunk_by(|a, b| a == b)
                .map(|r| ((r.len() as u32) << 8) | r[0] as u32)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>()
        .serialize(s)
}
pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<u8>>, D::Error> {
    use serde::de::Error;
    let maps = Vec::<Vec<u32>>::deserialize(d)?;
    if maps.len() > 32 {
        return Err(Error::custom("Too many paint layers"));
    }
    maps.into_iter()
        .map(|runs| {
            let mut m = Vec::with_capacity(COUNT);
            for r in runs {
                let n = (r >> 8) as usize;
                if n == 0 || n > COUNT - m.len() {
                    return Err(Error::custom("Invalid paint run"));
                }
                m.resize(m.len() + n, r as u8);
            }
            if m.len() != COUNT {
                return Err(Error::custom("Incomplete paint layer"));
            }
            Ok(m)
        })
        .collect()
}
pub fn migrate(old: &[u8], count: usize) -> Vec<Vec<u8>> {
    let mut maps = vec![vec![0; COUNT]; count];
    let axis = |k: usize| {
        let p = ((k as f32 + 0.5) * 64. / EDGE as f32 - 0.5).clamp(0., 63.);
        [
            (p as usize, 1. - p.fract()),
            ((p as usize + 1).min(63), p.fract()),
        ]
    };
    for z in 0..EDGE {
        for x in 0..EDGE {
            let mut weights = [0.; 33];
            for (j, b) in axis(z) {
                for (i, a) in axis(x) {
                    weights[old[j * 64 + i] as usize] += a * b;
                }
            }
            let mut sum = 0.;
            for (map, &w) in maps.iter_mut().zip(&weights[1..]) {
                let prev = (sum * 255.0_f32).round();
                sum += w;
                map[z * EDGE + x] = ((sum * 255.).round() - prev) as u8;
            }
        }
    }
    maps
}

// Source-over uses the weight relative to all layers drawn so far.
pub fn masks(maps: &[Vec<u8>]) -> Vec<std::sync::Arc<Vec<u8>>> {
    let mut available = vec![255u16; COUNT];
    let mut result = Vec::new();
    for map in maps.iter().rev() {
        let mask = map
            .iter()
            .zip(&mut available)
            .map(|(&w, sum)| {
                let alpha = (w as f32 * 255. / (*sum).max(1) as f32).round() as u8;
                *sum = sum.saturating_sub(w as u16);
                alpha
            })
            .collect();
        result.push(std::sync::Arc::new(mask));
    }
    result.reverse();
    result
}
