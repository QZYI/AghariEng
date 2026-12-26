# Aghari game project

Run `cargo run` from the repository root. The engine starts with an empty project. Create `out/src/game.ts` or `out/src/game.tsx` to add Play scripts. The editor loads game.tsx first.

See the [engine guide](../README.md) for editor controls and [API reference](../API.md) for scripting, material properties and project shader overrides.

## Render resolution

Call `Scene.SetRenderResolution(1280, 720)` during Play to render the 3D scene at a fixed size while the HUD stays at the viewport resolution. Read `Scene.RenderResolution.Width` and `.Height` for the current pixel dimensions. Each requested dimension must be an integer from 1 to 4096. Use `Scene.ResetRenderResolution()` to follow the viewport again. Stop and scene switches also reset the setting.

## Editor and scripting

Use the [Web client](../API.md#engineweb) for WebSockets and HTTP and [event routing](../API.md#event-routing) for scene and construct messages. See [animation](../API.md#engineanimation) for automatic IK and Bézier easing.

Open Terrain with Ctrl+6 to adjust global water and grass. The View panel controls viewport overlays. Hold P in Node Image to preview nodes. The [engine guide](../README.md) covers the profiler, canvas tools and [project shaders](../API.md#project-shader-overrides).
