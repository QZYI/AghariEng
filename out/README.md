# Aghari game project

Run `cargo run` from the repository root. Start in [game.ts](src/game.ts), or use game.tsx for TSX. The editor loads game.tsx first.

See the [engine guide](../README.md) for editor controls and [API reference](../API.md) for scripting, material properties and project shader overrides.

## Render resolution

Call `Scene.SetRenderResolution(1280, 720)` during Play to render the 3D scene at a fixed size while the HUD stays at the viewport resolution. Read `Scene.RenderResolution.Width` and `.Height` for the current pixel dimensions. Each requested dimension must be an integer from 1 to 4096. Use `Scene.ResetRenderResolution()` to follow the viewport again. Stop and scene switches also reset the setting.
