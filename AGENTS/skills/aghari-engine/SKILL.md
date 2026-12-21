---
name: aghari-engine
description: Build, edit and test Aghari scenes, scripts, physics, HUDs and procedural materials in this repository. Use for the native editor, V8 TypeScript or TSX scripting, and the local JSON Lines agent protocol.
---

# Aghari project workflow

Work from the directory containing Cargo.toml. The game project lives in out/. Read [the API index](../../../out/API.md) for signatures, units and examples. For host, renderer or runtime changes read [the change protocol](../../engine/change-protocol.md).

## Inspect the intended scene

Run `cargo run -- --agent` in a Vulkan desktop session. Send one JSON object per line on stdin and read one response per line on stdout. Keep the stream open and check each `ok` value. Start with `{"op":"scenes"}`, then `open_scene` with the chosen name, then `inspect`. A fresh process starts untitled. A second process cannot inspect an unsaved scene in a running editor.

Use IDs returned by add or inspect. Names can repeat. Scene operations replace the editor contents. Save intended edits before opening another scene. When editing nested records, start from inspect and send the entire updated record. Use the [command and field reference](../../engine/automation.md) for payloads and [editor replay](../../engine/editor.jsonl) for an executable example.

## Build the feature

- Place shared files in out/assets. Use `scene/` keys for assets in the active scene folder. Create the scene before creating local assets. A material referencing local maps must itself be local. Create images before materials and materials before meshes.
- Use `node_image` for saved procedural textures. Supply unique node IDs, a valid output and three incoming link slots per node, padded with nulls. Use `@engine/nodeImage` and Graph.Publish for transient textures.
- For hierarchy use components.parent. Transform values are world coordinates. Moving the parent propagates changes to its descendants. Use a body on the moving mesh or parent the visible mesh to a rigid body. Body size is full extent before scale. Use Static for floors and sensor for overlap-only events.
- Use components.canvas for editable HUDs. Nest ImageMask inside the target shape. Give buttons distinct IDs and register handlers in OnInit. Use `@engine/ui` and UI.Create for script-generated controls.
- Edit out/src/game.ts, or the preferred game.tsx entry if present. For TSX import UI as a namespace. SWC supports multiline engine imports and static relative imports of local TS or TSX modules below the entry directory. Use @RequireComponent to restrict attached scripts. Attach every script or opt in to a singleton with @Global. Bind scene callbacks during each bootstrap.
- Save with `save_scene` in editor mode. Play creates a runtime snapshot. Scene.Switch queues a load. Wait a few frames before inspecting it, and expect Stop to restore the original editor scene.

## Motion and selection

Use [Animation](../../../out/API.md#engineanimation) for clips, rig chains and IK. Set components.animation on scene objects or animation on a canvas element. Use edit_animation to preview a time, optionally in_scene or on a canvas element. Save and load .ahmotion clips with save_animation and load_animation. Inspect selection after select_many. Use snap for increments and pointer with ctrl, alt or shift for gizmo tests. Use the [collector replay](../../engine/collector.jsonl) to measure the first collector burst in Ball Funnel.

## Verify the result

Check scene identity, entities, assets, console and status after operations. For visual changes measure a few frames, then capture with editor true to include the HUD. Use press_button to verify script behavior. Stop, reopen and inspect a saved scene to verify persistence. Captures appear in target/captures. Use unique names when preserving older runs. Check scripts with `tsc -p out` and run the native tests with `cargo test`. For renderer changes inspect a real Vulkan capture.

