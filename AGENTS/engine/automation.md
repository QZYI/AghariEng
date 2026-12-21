# Driving Aghari from an agent

Start the editor from the repository root with `cargo run --release -- --agent`. This is a local, opt-in JSON Lines interface. It needs a visible SDL/Vulkan desktop session. Normal launches do not read commands. There is no network listener.

Write one JSON object per line to stdin. Read one JSON reply per line from stdout in order. Cargo and GPU diagnostics go to stderr. Flush each request when driving interactively. Keep stdin open for the entire session. Closing the pipe exits after queued work. The editor continues to render between requests. A batch that can be replayed is also a way to keep scene setup under source control.

## Replays

Run `Get-Content AGENTS/engine/editor.jsonl | cargo run --release -- --agent` at the repository root with default layout and 100% scaling. This [editor replay](editor.jsonl) makes an unsaved scene and stores captures in target/captures. Verify the following in successive inspect replies.

1. Delete removes all five keys while retaining Arm. Undo restores the five keys.
2. Double-click splits the vector edge into five anchors. A marquee selects both layers. Ctrl+Alt+U makes a BooleanGroup with two editable operands. Ctrl+Alt+F replaces it with a VectorShape.
3. Resizing the window keeps the artboard between the panels. The last capture shows a selected Bone and its owning mesh in Studio.

The [collector replay](collector.jsonl) exercises the first Ball Funnel effect. See the [timing comparison](performance.md) for the setup and measured results. Pointer coordinates depend on the layout and display scale.

The [terrain replay](terrain-bench.jsonl) builds 16 noisy, two-material tiles in an empty scene. See [the measurements](performance.md). To exercise the game, load Capsule Circuit and enter Play. Send matching play_input down and up requests for Key.T with a few rendered frames between them. The active scene becomes Ball Funnel. Repeat to return. For an automated round trip, run `cargo build` then `node AGENTS/engine/circuit.cjs` from the repository root. The [replay](circuit.cjs) uses the debug binary and a fresh Play session. It forces the losing roll and the third-attempt state in the in-game console. No scene assets are written.

### Blender import check

Use a separate background Blender process. The [fixture script](rig_fixture.py) creates a weighted cube and one animated joint under target. The test converts the file, creates a rig and checks vertex positions at two times. With BLENDER_PATH set to the executable, run the following in PowerShell.

```powershell
& $env:BLENDER_PATH --background --factory-startup --python-exit-code 1 --python AGENTS/engine/rig_fixture.py
$env:AGHARI_TEST_BLEND = "target/RigFixture.blend"
cargo test import_animated_blend -- --ignored
```

## Protocol

Success replies contain `ok: true` and `result`. Invalid commands return `ok: false` and an error string. Check `inspect` after console evaluation for runtime messages and updated state. Commands use the same scene and undo history as the editor. Avoid concurrent manual edits during automation.

| Operation | Fields and behavior |
| --- | --- |
| scenes | List saved scene names. Use bare names without extensions |
| new_scene | Supply name to create and open a new empty scene with its own assets folder |
| save_scene | Supply name. Save the current scene or create a copy under an unused name |
| open_scene | Supply name. Load the saved editor scene and lighting, reset undo and refresh the asset catalog |
| node_image | Supply name ending in .ahimage and graph. Optional replace defaults to false |
| material | Supply name ending in .mat and material. Use replace true for an existing file |
| edit_image | Open the node editor. Omit name for a new graph, or supply an image asset path |
| context | In Editor, choose an existing name or supply settings as a JSON object to create or update it. Inspect returns context. |
| autosave | Write a recovery snapshot of a changed named scene without replacing its primary file |
| recover_scene | Load the recovery snapshot by scene name |
| boolean | In Edit, supply operation (Union, Subtract, Intersect, Separate) and ids. The last ID is the base. Use closed sibling meshes and childless cutters. Separate takes only the baked mesh ID. |
| key | Editor keystroke by key name, with optional ctrl, shift or alt. Wait two frames before inspecting the result. |
| edit_material | Preview a .mat by name in Lighting |
| edit_animation | Editor only. Supply id and optional time in seconds. Use in_scene true to keep the environment or element with a canvas layer ID to open its timeline. Omit time for rest pose. |
| save_animation | Write clip to a new name ending in .ahmotion in global or scene/ assets. Use load_animation to read it back by name. |
| select_many | Supply ids. Last is the active transform pivot. An empty array clears selection. |
| snap | Supply enabled. Optional increments are grid (0.01–10), angle in degrees (0.1–90), scale (0.001–5). |
| pointer | Supply x, y and optional pressed, ctrl, alt, shift. Repeat held modifiers on each move. |
| edit_canvas | Open the UI editor for a canvas id |
| close_editor | Return to the 3D editor. Unsaved image edits are discarded |
| press_button | In Play, dispatch a button event with canvas id and element key |
| undo, redo | Step through editor entity history |
| terrain_noise | Replace heights on terrain id, with strength and noise containing seed, frequency, octaves, gain, lacunarity, warp and variant (Fbm, Ridged or Billowed). Undoable in editor mode. |
| inspect | Read scene, status, local gizmo mode, runtime_images, entities, scripts, console messages, catalog, lighting, selected ID, selection, animation_panel, animation_time, editor_eye, scene_panel, logical viewport size and Play state |
| click | Queue a window click at logical pixel coordinates x and y. Set secondary to true for the context menu. Allow a few frames for menu layout before capture |
| add | Editor only. Requires name. Optionally supply mesh, transform, appearance, scripts, components or camera. Returns id |
| edit | Editor only. Requires id. Supply the fields to replace. Nested objects replace their whole value. Also accepts enabled |
| select | Editor only. Supply id or null to deselect |
| pick | Editor only. Supply x and y in [0,1] from top left of viewport. Returns the picked id or null |
| gizmo | Supply mode of move, rotate or scale in the editor. Set optional local to true for local axes |
| property | Set id, script, name and a correctly typed value for an attached property |
| delete | Remove id and its descendants in the editor |
| import_rig | Editor only. Supply name of a catalog .glb or .gltf with a skin. Adds the mesh, skeleton and bones with the first animation. |
| play_input | Play only. Supply code (e.g. Key.W, Key.T or Mouse.Left) and boolean down. Release held keys with down false. |
| play, stop | Start or end the V8 session |
| console | Evaluate source in the Play console. Use only trusted script input |
| lighting | Supply settings using the fields returned by inspect. Missing fields take daylight defaults |
| resize | Set window width and height in logical pixels. Allow frames for SDL to deliver the resize |
| measure | Supply frames from 1 to 100000. Defers the next request while measuring and returns mean, p95, p99 and worst frame time, over_budget (frames over 16.67 ms), FPS, script, snapshot, UI, materials and render CPU timings in ms plus peak_script_ms and peak_materials_ms, mesh count, indexed mesh draw calls across passes (mesh_draws), and submitted particle slots (particle_slots) |
| capture | Supply an alphanumeric name with optional dash or underscore. Saves target/captures/NAME.png, replacing that named capture. Set editor to true to include the UI |
| quit | End this editor session |

Mesh values are cube, plane, torus, cylinder, sphere or a path relative to assets. A camera uses a camera object in place of a mesh. Appearance accepts linear RGB tint and a relative material path. Script lists contain registered class names. The example uses a camera looking along positive Z and a typed construct property.

```jsonl
{"op":"add","name":"View","camera":{"active":true,"fov":55},"transform":{"position":[0,1,-7],"rotation":[0.14,0,0]}}
{"op":"add","name":"Wave","mesh":"MonkeyHead.obj","appearance":{"tint":[0.3,0.65,1],"material":"Daylight/Porcelain.mat"},"components":{"properties":{"amplitude":0.23}}}
{"op":"play"}
{"op":"console","source":"Scene.UsedCamera.ScreenResolution.Width"}
{"op":"measure","frames":60}
{"op":"capture","name":"wave"}
{"op":"inspect"}
{"op":"stop"}
{"op":"quit"}
```

Use [the engine protocol](change-protocol.md) when modifying the native integration. New commands live in `engine/agent.rs`. Route scene mutations through `UiCommand` so history and Play state stay consistent.

## Construct and asset records

Use the [API reference](../../out/API.md) for all node kinds, element fields, body values, lighting controls, material slots and script behavior. Asset keys are relative to out/assets or use the scene/ prefix. The following commands run in editor mode after creating a fresh scene. Change the name on subsequent runs.

```jsonl
{"op":"new_scene","name":"Motion study"}
{"op":"node_image","name":"scene/Pulse.ahimage","graph":{"size":128,"output":1,"nodes":[{"id":0,"kind":"Wave","speed":0.3,"position":[40,80]},{"id":1,"kind":"Ramp","position":[260,80],"inputs":[0,null,null]}]}}
{"op":"material","name":"scene/Pulse.mat","material":{"maps":{"ColorMap":"scene/Pulse.ahimage"}}}
{"op":"add","name":"Stage","components":{"group":true}}
{"op":"add","name":"Floor","mesh":"cube","components":{"parent":0,"body":{"mode":"Static","size":[2,2,2]}},"transform":{"position":[0,-2,0],"scale":[4,0.2,4]}}
{"op":"add","name":"Ball","mesh":"sphere","components":{"parent":0,"body":{"shape":"Sphere","size":[2,2,2],"bounce":0.5}},"appearance":{"material":"scene/Pulse.mat"}}
{"op":"add","name":"HUD","components":{"canvas":{"children":[{"kind":"Button","id":"jump","x":32,"y":32,"text":"Jump"}]}}}
{"op":"save_scene","name":"Motion study"}
{"op":"play"}
{"op":"console","source":"UI.OnClick(Scene.Entities[3],'jump',()=>Physics.Impulse(Scene.Entities[2],[0,4,0]))"}
{"op":"press_button","id":3,"key":"jump"}
{"op":"inspect"}
{"op":"stop"}
{"op":"quit"}
```

- **components** replaces the entire record. The defaults are parent null, group false, body null and canvas null. Use an existing ID as parent. Body and canvas fields follow the scripting API. Cycles, missing parents and invalid dimensions are rejected.
- **graph** has size, output and nodes. Each node has integer id, kind, optional position, optional inputs and the options in the API. Supply three IDs or nulls in input order. Omit inputs for an unconnected node.
- **transform** accepts position, rotation and scale triples. **appearance** accepts tint and material. **camera** accepts fov, mode, active, frozen, position and rotation. Set the entity transform for an unfrozen camera. A script attachment is a registered class name. Change its defaults with property.
- **inspect** returns engine records. For edits translate mesh_kind to mesh and script records to a list of names. Preserve property overrides explicitly when replacing a script list. The runtime exposes UI, Physics, NodeImage, Geometry and Out to console expressions.
- Scene and asset writes are editor operations. Play switching uses `Scene.Switch(name, params)` through console or a script. Check console messages on the next inspect. Viewport-only capture runs before egui composition. Use editor true for canvas and graph captures.

### Spatial constructs

Use the following records with add or edit. Keep the existing transform and other component fields when editing. A billboard uses the regular canvas editor. Curve points are four local XYZ triples and range is an increasing pair.

```jsonl
{"op":"add","name":"Label","components":{"billboard":true,"canvas":{"width":200,"height":60,"children":[]}}}
{"op":"add","name":"Stamp","mesh":"plane","components":{"decal":true,"projection":{"depth":0.2,"distance":1.0,"angle_fade":0.45,"opacity":1,"mask":4294967295}}}
{"op":"add","name":"Path","components":{"curve":{"points":[[-2,0,0],[-1,2,0],[1,2,0],[2,0,0]],"range":[0,1]}}}
```

## Terrain, input and sound

These examples add independent constructs to the current editor scene. Replace the clip with a key from the audio array returned by inspect. The terrain defaults to a flat grid. Inspect before editing a populated terrain so you retain its heights, weights, materials and grass arrays. Legacy paint arrays are converted on load.

```jsonl
{"op":"add","name":"Environment","components":{"folder":true,"properties":{"level":true}}}
{"op":"add","name":"Hills","components":{"terrain":{"size":32,"level":-0.25,"water":true}}}
{"op":"add","name":"Jump","components":{"input_binding":{"action":"Jump","controls":["Key.Space","Pad.1.South"]}}}
{"op":"add","name":"Ambience","components":{"audio":{"clip":"scene/wind.ogg","playing":true,"looping":true,"volume":0.4}}}
{"op":"lighting","settings":{"aa":"MSAA","streaming":true,"occlusion":true}}
```

Set `body.contour` on a mesh to test its triangles against primitive colliders. Shader materials can carry inline WGSL in `source` or refer to a file using `shader`. See [shader authoring](../../out/API.md#shader-authoring) for the entry points.

Use `{"op":"save_prefab","id":0,"path":"scene/Crate.ahprefab"}` in Edit on an unused path to save a subtree. Insert it with `{"op":"instantiate","path":"scene/Crate.ahprefab"}`. Inspect the status and IDs afterward. Use a standalone body in components.body and parent the visual to its id. Mesh and body on the same construct are accepted only in legacy files during migration.


For a drag, send `{"op":"pointer","x":1150,"y":242,"pressed":true}`, one or more moves with new x and y and no pressed field, then a final position with pressed set to false. These commands drive the editor's primary pointer across frames.

## Particle preview and benchmark

Use PascalCase settings in `components.particles`. Add uses the Fire defaults for omitted values. Inspect returns all settings. Edit replaces components. Use the script API during Play for presets and individual fields.

```jsonl
{"op":"add","name":"Mist","components":{"particles":{"EmissionShape":"Sphere","Rate":350,"Lifetime":[1,2],"ParticleSize":{"curve":[[0,0.12],[1,0.16]]}}}}
{"op":"play"}
{"op":"console","source":"Scene.FindByName('Mist').Pause()"}
{"op":"inspect"}
{"op":"capture","name":"mist","editor":false}
{"op":"stop"}
```

Particle slots include shader-rejected births. Confirm the workload through inspect as well as measure.

## Animation records

Use components.animation on any transform or animation directly on a canvas element. Set components.skeleton or components.bone on spatial constructs, and components.parent to link the chain. For available properties see the [animation module](../../out/API.md#engineanimation). Inspect returns the authored clip and rest pose during preview. In Play it reports the sampled pose.

```jsonl
{"op":"add","name":"Keyed","mesh":"cube","components":{"animation":{"duration":2,"keys":[{"time":0,"channel":"PositionY","value":0,"easing":"InOut"},{"time":2,"channel":"PositionY","value":2}]}}}
{"op":"edit_animation","id":0,"time":1}
{"op":"measure","frames":25}
{"op":"capture","name":"keyed","editor":true}
{"op":"close_editor"}
```
