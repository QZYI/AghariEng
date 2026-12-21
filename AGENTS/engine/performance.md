# Runtime measurements

## Terrain and Capsule Circuit

These runs used the Windows **debug** executable and Vulkan on a Radeon RX 6600 XT. The timings are host frame intervals. They depend on the machine, camera and driver and do not measure GPU time in isolation.

```powershell
Get-Content AGENTS/engine/terrain-bench.jsonl | cargo run -- --agent
# Higher resolution run with 2,097,152 source triangles
(Get-Content AGENTS/engine/terrain-bench.jsonl).Replace('"size":12','"size":12,"resolution":256').Replace('"terrainBench"','"terrainDense"') | cargo run -- --agent
```

The [terrain replay](terrain-bench.jsonl) resizes to 1440 × 900, generates sixteen 64 × 64 noisy tiles (131,072 source triangles) with two full-coverage blended materials and warms up for 40 frames. The table uses the next 300 frames. Promoting a fully opaque paint pass to the base material removed a redundant draw layer per tile. The replay keeps Dyntopo off to isolate this change.

| Run | Mean ms | p95 ms | Worst ms | Mesh items | Draws | Frames over 16.67 ms |
|---|---:|---:|---:|---:|---:|---:|
| Terrain before | 8.04 | 10.32 | 14.56 | 48 | 58 | 0 |
| Terrain after | 5.35 | 8.22 | 10.30 | 32 | 48 | 0 |
| Terrain final repeat | 5.68 | 9.03 | 10.74 | 32 | 48 | 0 |
| Terrain 256 × 256 cells per tile | 6.59 | 8.96 | 11.63 | 32 | 48 | 0 |
| Capsule Circuit at spawn | 8.31 | 10.58 | 12.41 | 447 | 8 | 0 |
| Capsule Circuit repeat | 7.75 | 8.99 | 10.54 | 447 | 8 | 0 |

For the [Capsule Circuit replay](circuit.cjs), run `cargo build` and `node AGENTS/engine/circuit.cjs`. Capsule Circuit used a 1540 × 940 window, 35 warm-up frames, a capture and 180 measured frames during Play. This measures the first-person view at spawn. A separate input test jumped the first hurdle, entered Ball Funnel, collected 30 balls, returned with one token and checked a miss and a guaranteed win. The test forced a losing roll and supplied a third-attempt state through the runtime console for repeatable branch coverage.

## Ball Funnel and canvas measurements

These local measurements used the Windows release build on a Radeon RX 6600 XT with Vulkan. The agent reports CPU wall time in milliseconds. Peak values for individual stages may come from different frames.

## Collector effect

Run the following command at the repository root with the sample scene available.

```powershell
Get-Content AGENTS/engine/collector.jsonl | cargo run --release -- --agent
```

The replay opens Ball Funnel, enters Play, spawns one marble, and puts it 0.10 units above the exit threshold with downward velocity. The next 60 frames include the first collector burst. Check the last inspect reply for Collector sparks and Collector puff. The scene keeps its randomized ball properties. The test viewport was 840 × 592.

| Run order | Shader warm-up | Mean frame | Worst frame | Peak script | Peak materials | Frames over 16.67 ms |
|---|---|---:|---:|---:|---:|---:|
| 1 | On | 2.76 | 13.10 | 2.18 | 0.66 | 0 |
| 2 | Off | 3.08 | 32.47 | 2.40 | 20.98 | 1 |
| 3 | Off | 3.86 | 38.74 | 2.34 | 24.39 | 1 |
| 4 | On | 2.41 | 9.94 | 1.55 | 0.55 | 0 |

Each run used a fresh process with the same executable and gameplay code. The comparison disabled the `// @prewarm` marker on the collector shader for runs 2 and 3. The largest change was the material stage. Preparing the pipeline on Play moves its first compilation cost to startup. The renderer reuses pipelines across material instances with matching shader source and surface. The per-material parameters remain independent.

In a separate unassisted drop, the 80-frame interval spanning the collector burst had a 9.13 ms worst frame, a 1.47 ms script peak and a 0.66 ms material peak. The HUD counted one collected ball. These observations cover this scene and hardware, with no guarantee of identical frame times on other systems.

## Animated canvas

At 1440 × 900, six image elements shared one animated 200 × 200 `Texture 2.ahimage` asset. After the first five frames, 250 frames averaged 2.02 ms, with 4.12 ms at p95 and 8.36 ms worst. Average UI time was 0.53 ms. The two captures differed. This measures continued playback of a shared graph. First decode, many distinct graphs and large image effects can still cost more.
