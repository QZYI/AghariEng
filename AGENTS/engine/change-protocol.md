# Engine change protocol

Use this protocol for changes to the Rust host, SWC/V8 scripting runtime, script API, scene data, GPU renderer, and shaders in [`engine/`](../../engine/). Read [`out/README.md`](../../out/README.md) for the current user-facing API and run instructions.

## Keep responsibilities clear

- `engine/project.rs` owns scene files and scoped asset changes. `engine/node_image.rs` evaluates image graphs. `engine/canvas.rs` and `engine/studio.rs` draw the HUD and its editors. `engine/modules.js` implements UI factories, graph scripting and physics.
- `engine/main.rs` owns SDL setup, the event loop, and coordination between the runtime and renderer.
- `engine/script.rs` owns SWC transpilation, V8 execution, and the typed boundary between scripts and native rendering.
- `engine/script_api.js` implements the runtime API. `out/src/engine.d.ts` is its TypeScript declaration contract; update both when the public API changes.
- `engine/geometry.rs` owns primitive mesh data, mesh validation, and mesh-file decoding; `engine/assets.rs` manages project asset paths and imports.
- `engine/renderer.rs` owns GPU resources, mesh registration, instance data, and draw submission. `engine/shaders/` contains reusable shader programs.
- `out/src/` is for game scripts and their declarations. Keep native engine implementation out of it, and keep geometry, GPU setup, and shader code out of game scripts.

## Preserve the engine's reusable scene model

- Treat a scene as a collection of renderable entities. Never select only the first entity, assume one active object, or store scene objects in process-wide singleton state.
- Keep runtime state owned by its engine/runtime instance. Pass scene data explicitly from the scripting boundary to the renderer.
- Send each renderable's mesh identity, primitive (when applicable), transform, and changed runtime geometry through the scene snapshot. Validate that boundary and return actionable errors for malformed or unsupported data.
- Share immutable mesh resources and batch compatible instances. A shader should target a vertex/material contract, not a particular primitive; adding a mesh must not require a shape-specific shader.
- Keep built-in geometry and imported source meshes in engine-owned resources. Scripts may request mutable mesh instances through the Geometry API and edit their vertices or indices; the runtime must validate and update those instances without making game scripts responsible for GPU resources.

## Make changes end to end

1. Identify the owning layer and search its callers, data contracts, and existing tests before editing.
2. Keep dependencies flowing from the host into runtime and renderer components; do not make renderer behavior depend on script implementation details.
3. If scene or scripting data changes, update the JavaScript API, Rust snapshot parsing/types, TypeScript declarations, and game-facing documentation together. If assets are involved, keep import paths confined to the global `out/assets/` or the active scene’s `out/scenes/<name>/assets/` directory and update the asset catalog and runtime mesh library together.
4. Add focused tests for changed behavior, especially multiple entities, empty scenes, transform updates, mesh decoding/manipulation, and invalid boundary data where relevant.
5. Verify Rust formatting, tests, compilation, and linting:

   ```powershell
   cargo fmt --all -- --check
   cargo test
   cargo check
   cargo clippy --all-targets -- -D warnings
   ```

6. For renderer or shader changes, run the app with `cargo run` and confirm the Vulkan window renders, resizes, and handles multiple mesh instances. `cargo check` alone does not validate runtime shader or surface behavior.
7. Check the TypeScript language-service diagnostics for `out/src/game.ts` or `out/src/game.tsx` and `out/src/engine.d.ts` using `out/tsconfig.json`. Keep its settings aligned with SWC's decorator and target configuration.
8. Update `out/README.md` when the public scripting API, build/run behavior, or supported engine behavior changes.

On Windows, if `rusty_v8` encounters a cross-drive symlink issue during a build, place `CARGO_TARGET_DIR` on the same drive as the workspace. Do not mask errors with silent fallbacks, broad exception handling, ignored diagnostics, or weakened compiler settings.
