# Aghari Engine

Aghari is a native 3D editor with TypeScript and TSX scripting. See the [API reference](API.md), [agent skill](AGENTS/skills/aghari-engine/SKILL.md) and [command reference](AGENTS/engine/automation.md). Native host and renderer code lives in the repository-root `engine/`; `out/src/` contains TypeScript game scripts and their declarations. The Rust host creates an SDL3 window, transpiles scripts with SWC, runs them in V8, and renders mesh instances through a shared wgpu Vulkan pipeline.

The engine UI uses egui/egui-wgpu for widgets and rendering, with Taffy for panel layout. egui-wgpu 0.38 uses wgpu 30, so the engine's wgpu dependency is aligned to that version; SDL3 input is translated by the UI module.

## Diagnostics

Open **View** (Shift+F3) for wireframe, normals, colliders and editor guides. Animation bones are visible during posing by default. Use Bones outside animation to keep them in the scene. The active editor uses the Play presentation path. FPS includes idle and unfocused throttling.

Open **Profiler → Resources** (Shift+F2) to see native frame times and, during Play, V8 heap usage, scene buffer bytes, subsystem timings, registered scripts, methods and construct snapshot costs. Timings are elapsed milliseconds. Native figures cover the last frame. Script totals accumulate while profiling and include nested calls, so avoid adding them together. Heap and scene buffer measurements are session totals. The profiler does not assign shared heap allocations to individual functions.

## Requirements

- Rust and Cargo (edition 2024).
- CMake and a C/C++ toolchain; SDL3 is built from source by Cargo.
- A Vulkan 1.1-capable graphics driver and Vulkan loader. On macOS, install a Vulkan portability implementation such as MoltenVK.
- Network access on the first build for Rust crates, SDL3 source, and the prebuilt V8 library.

The renderer enables only wgpu's Vulkan backend; it does not fall back to Direct3D, Metal, or OpenGL.

## Run

From the repository root:

```powershell
cargo run
```

The editor opens with an empty scene. Add a mesh, then press **F5** to play and **Shift+F5** to stop. The engine also runs without an entry script. Create `out/src/game.ts` or `out/src/game.tsx` when you need Play scripts.

## Authoring

- **Scenes**. Open **File**, enter a name and choose **Save as** to copy the current scene or **New** to start fresh. Use **Ctrl+S** to save. Each scene has an `out/scenes/<name>/<name>.ahscene` file and an adjacent `assets` folder. Asset names beginning with `scene/` use that folder. Other names use `out/assets`. The Asset Manager splits Global and Scene into separate sections. Select a heading to target that scope. Click a folder to enter it, or right-click to import, create a material or node image, copy the path, prepare a subfolder, or remove an empty folder. Enter a relative folder path and press the folder icon to create it. Save As copies local assets to the new scene. After saving a scene named NextScene, call `Scene.Switch("NextScene", {score: 7})` in Play and register `Scene.OnSceneSwitched` in the destination's OnInit.
- **Hierarchy and physics**. Add a Group and drag Explorer rows onto it, or use Parent in the Inspector. Reparenting preserves world transforms. Moving a parent moves its descendants. Use Add construct → Rigid Body to configure a collider and drag visuals underneath. Dynamic uses triangles from child meshes. Old scenes migrate on load. Use a Static box for a floor and a Dynamic body for a falling object.
- **Studio**. Open the searchable Element library above Layers to insert or drag a canvas element. Blue squares resize, teal circles move individual anchors and gold circles bend them. In the canvas and graph editors, right-click the work area for duplicate, copy, paste, group, order, alignment and deletion. Shift-click layers or nodes to extend the selection. In the Layers panel drag a layer before another or hold Alt to nest. Click a ruler to add a guide, middle-drag to pan and scroll to zoom. Hold Alt to bypass snapping. Use the handles for size, rotation, pivot, corners and layout spacing. Right-click picker tiles to manage favorites. Recent picks and favorites persist with your layout.
- **Node images**. Right-click the Asset Manager and choose **New Node Image** or right-click an existing image to edit it. A raster source starts a new graph. Add nodes, drag an output socket to an input, drag an input to detach or reconnect it, and choose **Set output**. Drag empty grid space to box-select, middle-drag to pan and use the wheel to zoom. The amber unsaved indicator stays visible until you save. Hold P to see snapshots inside visible nodes. Adjust gain and bias for each node or tune generator-specific controls such as octaves, stagger and edge feathering. Set Speed on a generator for animation. Save the graph as an `.ahimage` asset and drop it on a material map. Use `@engine/nodeImage` for script-created textures.
- **Canvas**. Insert a Canvas and double-click its Explorer row or choose **Edit canvas** from the context menu. Drag elements from the palette, press **V** to move or resize shapes, and double-click a vector to edit points. Use **R** for rectangles, **O** for ovals, **T** for text and **D** for a freehand closed path. Place ImageMask on the artboard for an image or inside a shape for an image fill. Give buttons unique IDs and bind them from `@engine/ui`. Use **Back to scene** and save the scene to keep edits. The [API reference](API.md) includes TSX, graph and physics examples.
- **Scripting**. The host chooses `out/src/game.tsx` first at startup, falling back to `out/src/game.ts`. Use static imports such as `import { spawn } from "./actors/spawn";` to share local TypeScript or TSX modules under `out/src`. Use `import * as UI from "@engine/ui";` with the configured JSX factory.

## Terrain, sound and rendering

- **Terrain → General** (Ctrl+6) contains global Grass and Water settings even with nothing selected. Render distance is a continuous multiplier of 41 world units, from 0.1 to 8. Large surfaces use increasingly sparse overlapping grids with a distance fade.
- Insert **Terrain**, select it and open the mountain icon beside Inspector (**Ctrl+6**). Set span and grid resolution per terrain. Changing resolution resamples heights. **Dyntopo** simplifies flat 8 × 8 patches and restores detail as you sculpt, up to the chosen resolution. This works on a heightfield with Standard materials. Keep the terrain upright with positive scale.
- Brush on the viewport or the panel map. Use Raise, Lower, Smooth, Flatten, Terrace, Sharpen, Noise, Retopologize, Scrape, Slope, Dither, Pull, Push, Swirl or Wave. Choose Noise for whole-terrain generation. Ctrl+Z undoes a stroke.
- Drop a material onto bare terrain to fill it. On a painted surface, drop over the material to replace its layer everywhere, preserving the paint weights. A drop in Explorer samples the center. Paint and Erase use 256 × 256 weights. Select a layer in **Material mixer** to adjust its properties and maps on this terrain alone. **Reset** reconnects it to the asset. Grass uses paint weights for the ground and blade density. Water still takes over at half coverage. Pick a circle, square, diamond or oval footprint for sculpting, deformation or painting. For a level pond, flatten the pond surface first.
- Insert **AudioSource**, select an imported WAV, MP3, Vorbis OGG or FLAC clip, and enable Play on start. Set loop, volume, pitch and attenuation in the inspector. The output device opens when the first voice starts. **InputBinding** maps an action to comma-separated control codes. **Folder** organizes a subtree without transforms. Use Group to move its children together. Layout and saved editor tabs restore on reopening. Use Reset layout in File to restore defaults.
- Open **File** for scenes, recents, recovery and custom playtest contexts. Search **Preferences** for shortcut bindings, appearance, navigation, grid snap, quality, history and autosave.
- Select a material asset to preview it in **Material Editor** (Ctrl+3, below Lighting). Drag the preview to rotate, choose a shape and switch between Studio, Scene and Sunset lighting. Save the material before returning to the scene to keep edits.
- Open Scene lighting with Ctrl+2 to set anti-aliasing, streaming and occlusion. Open the Material Editor with Ctrl+3 or the button under Lighting. It controls filtering, inline WGSL and shader asset selection. Use the Grass, Water and Cloud materials in Daylight for special surfaces. The [API guide](API.md#shader-authoring) covers vertex hooks, full WGSL mesh pipelines and script-created materials.
- The canvas toolbar previews the design inside phone, tablet, desktop and ultrawide frames. Zoom adjusts the workspace view. The original design dimensions are preserved. Use the searchable node library to add generators, inputs and operators.
- The [script reference](API.md#events-and-search) covers events, math, queries, random numbers and debug samples. Migrate Scene.Raycast and Scene.Shapecast to the Physics module. Use NodeImage.Kind and UI.Kind for element choices.

## Selection, placement and Booleans

- To place a mesh, use Move and drag its surface away from the gizmo. The nearest visible mesh or terrain under the pointer supplies the contact point and normal. The mesh's local Y axis follows that normal. Moving over empty space leaves the last position in place. Use the gizmo for unconstrained positioning.
- Click the Parent field and pick a row in Explorer. Click × beside an assigned parent to detach. Escape cancels the pick. Rotation fields show degrees. Scene files and script transforms still use radians.
- Select closed sibling meshes. Pick the base last. From the context menu choose Union (Ctrl+Alt+U), Subtract (Ctrl+Alt+S) or Intersect (Ctrl+Alt+I). Cutters must have no children. The result uses the base material and an immutable OBJ with face normals and planar UVs. Original texture coordinates and submesh material ranges are not transferred. Coplanar edge collapses simplify flat faces. Separate (Ctrl+Alt+P) restores the stored operands relative to the moved result. The result and operands live in the scene. Right-click the result and choose **Save mesh to assets** to export an OBJ. Keep referenced source assets for Separate.
- On a canvas, Shift-click siblings or drag a selection box from empty space. The same shortcuts create an editable BooleanGroup from rectangles, ellipses, stars, vector shapes and other Boolean groups. The last selected shape is the base for subtraction. Select children through Layers to edit them. Separate releases the operands. Flatten (Ctrl+Alt+F) replaces them with one VectorShape, including holes and islands. Undo restores the group.
- In Move mode, click empty space to clear the canvas selection. Drag a nested row to **Canvas root** to detach it. Drag the dividers beside the artboard to resize either panel. Select a layer and add a mask or constraint from Elements. **SizeConstraint** clamps dimensions and **AspectConstraint** fits a width-to-height ratio.
- In **Points** mode (P), click an edge to insert an anchor. Use **Bend** (B) to drag an anchor into a smooth curve, or Alt-drag it in Points mode. Drag either handle to adjust both, or hold Alt while dragging a handle for independent control. Double-click the point to straighten it. The inspector offers rectangle, oval, ring and star presets. **Simplify** shows a point count at the chosen tolerance and applies a straight-segment approximation when you click Apply. Layer blur filters the fill and its alpha, including holes and image fills.
- In the rig editor select one or more pose diamonds, then choose **Easing** to change outgoing transform keys. Close the timeline before selecting a different rig. The purple icons in the scene and canvas toolbars run Union, Subtract, Intersect and Separate.
- **Annotations** stores typed values on constructs. Attached script fields stay under each script. Use `entity.Annotations` and `Scene.FindByAnnotation` in new scripts.
- **File → Project shaders** switches between scene clouds and a static sky for the entire project. Choose a shader part, edit its WGSL, validate and save under `out/assets/Core`. Disable retains the source. Restart to apply changes. Use `cargo run -- --builtin-shaders` for recovery. See [shader overrides and named properties](API.md#project-shader-overrides).
- The editor requests synchronized presentation and limits active editing to 60 FPS, idle editing to 30 FPS and background editing to 12 FPS. Play and agent runs skip the editor timer. The sky pass runs at one third of the viewport dimensions.
- See [curve sampling](API.md#spatial-constructs), [OS and fun helpers](API.md#window-and-time), and [shader property access](API.md#project-shader-overrides).

## Motion and studio

- Create a **Skeleton**, add **Bone** children, select a bone and choose **Animator** or open **Animation** (Ctrl+4). Each row shows one bone. Drag the playhead, pose with the viewport gizmos and press **I** to key the pose. Drag a box to select poses and drag a diamond to retime. **M** adds a marker. Edit it under **Events**. Use Left and Right for 30 fps frame steps and Shift with either arrow to jump between keys. Choose Easing on a selected pose to drag the timing curve handles. Turn on IK to pose a parent chain by moving its tip. Playback ends at the last key or marker unless Loop is enabled. Canvas tracks and existing scalar clips retain their channel editor. See [clips, tweening and IK](API.md#engineanimation).
- Import a **.blend** with Ctrl+I or a file drop. A local Blender installation converts it to GLB with scripts disabled. Set `BLENDER_PATH` to the Blender executable if needed. Drop the result for a static mesh or right-click a skinned GLB/glTF and choose **Insert animated rig**. The first animation and up to four skin influences per vertex drive the visual mesh. Keep unique joint names. Physics and picking use the rest mesh.
- In a canvas, **Assets** opens image import and thumbnails. Drag an image onto the canvas or a previous image. **Motion** or Ctrl+4 toggles the selected layer’s timeline. Drag the bottom handles to resize the artboard or timeline. Set typography, fill effects and stroke in the layer inspector. Choose Pixels to follow image transparency or TextSpace glyphs.
- Click a shader asset to open it in VS Code. Press Ctrl+5 for a new Node Image. See the [Glass shader](out/assets/Daylight/Glass.wgsl) and [post-processing example](API.md#scripted-post-processing).
- In Preferences, search for animations to disable editor motion, or snap to set translation, scale and rotation increments. Ctrl bypasses increments while dragging. Alt scales proportionally and Shift holds the opposite face in place. Use local axes for rotated objects. Multi-selection uses the active object as pivot.
- Click a shortcut in Preferences and press a new combination. Conflicting bindings are rejected. Escape cancels recording. Reset one action or all bindings.
- Drag an Explorer row to **Drop at scene root** to detach it. Manage playtest contexts in their own window from File.
- Right-click a graph or press Shift+A to search the library. O sets output, X disconnects inputs and Space pauses preview. Ctrl+A selects all nodes or sibling canvas layers. Page Up and Page Down reorder. H and Ctrl+L toggle visibility and locking on the canvas. Ctrl+S saves the scene from the canvas.
- Use the inline shader window to check and apply a draft, then save the material. Enable physical properties per material. See [physics](API.md#angular-response-and-joints) and [project data and OS services](API.md#project-data-and-operating-system).

### Timeline shortcuts

Bone tracks support Space, Home, End, I, M, Escape, Delete, Ctrl+A and scene undo/redo. Drag across rows to select a group of poses. Use 1, 2 and 3 for move, rotate and scale. The full table below applies to the channel editor.

| Input | Action |
|---|---|
| Space, Home, End | Play or pause, jump to start or end |
| Left / Right, Shift+Left / Right | Step one frame or jump to the adjacent key on the channel |
| I, M | Key the source value or place an event marker |
| Tab | Switch between the key rows and the selected channel’s curve. Drag cubic handles to change slope |
| Shift-click, Ctrl+A | Toggle a key or select all keys |
| Ctrl+C / X / V, Ctrl+D | Copy, cut, paste at playhead or duplicate after the selection |
| Delete or X, Escape | Delete selected keys, or clear selection and exit preview |
| Ctrl+wheel, middle drag, Ctrl+0 | Zoom, pan or fit time |
| Ctrl+Z, Ctrl+Y | Undo or redo |

Settings contains snap, FPS, clip length and autoplay. The File menu includes reusable clips and JSON. Key shortcuts stay inside Motion while it is open. Focus a text field for normal text editing.

## Editor controls

Right-click in Explorer or the viewport to add constructs. New constructs inherit the selected parent and start at its position. Use **Copy transform** then **Apply** for a whole transform or individual position, rotation or scale. In Assets, right-click a file and confirm **Delete asset** to remove it. Check other scenes before deleting shared files. Console output stays visible after Stop and clears on the next Play. Press **Ctrl+Space** to search for commands. **Add construct** includes geometry, groups, cameras, bodies, colliders and canvases. The menu also includes actions for the panel under the pointer. Right-click a row to target that object, or right-click empty space in Explorer for filter tools. Drag a panel title onto a docking target to move it.

Select a mesh in Explorer or the viewport. The yellow contour follows its visible silhouette. Change its properties and attach scripts in the Inspector. The editor reads script metadata in an isolated context. **Play** starts gameplay from the current scene. **Stop** discards gameplay changes and keeps attached script property values. Play uses the editor view until a scene camera is selected.

| Control | Effect |
| --- | --- |
| Right-drag, Alt + right-drag, middle-drag | Look from the current eye, orbit the current pivot, pan |
| WASD, Q / E, Shift, wheel | Fly, descend / rise, move faster, zoom |
| F or double-click a mesh row | Frame the object using its transformed mesh bounds. Adding and selecting objects leave the view in place |
| Home | Return to the initial view |
| 1 / 2 / 3 | Move, rotate or scale with the gizmo |
| L | Toggle local and global gizmo axes. Scale responds to camera distance and drag length |
| Ctrl+R / Ctrl+T | Rotate 90° around global X / Y |
| Ctrl+S | Save the current scene or the active node image |
| Ctrl+1 / Ctrl+2 / Ctrl+3 | Inspector, Lighting or Material Editor |
| F2, H, Delete, Escape | Edit name, toggle enabled, delete, deselect |
| Ctrl+C, Ctrl+V, Ctrl+D | Copy, paste or duplicate a subtree, preserving names. Text fields keep their editing shortcuts |
| Ctrl+I | Import files into the current asset folder |
| Ctrl+Space | Find editor commands |
| Ctrl or Shift + click, Shift + drag | Extend the selection or draw a selection box around pivots |
| Ctrl+A | Select all objects, sibling layers or nodes |
| Ctrl+4, Ctrl+5, Ctrl+6 | Animation, new Node Image, Terrain |
| Ctrl+G, Ctrl+Shift+G | Group selected roots or ungroup the active group, preserving world transforms |
| Hold B or V while dragging the move gizmo | Snap the pivot to a surface or a mesh vertex |
| Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y | Undo or redo scene edits |
| F5, Shift+F5 | Play, stop |
| Shift+F2, Shift+F3 | Profiler or viewport diagnostics when debugging is enabled |

Registered `@Script` classes and their editable property defaults are inspected without running lifecycle hooks, so they can be attached and edited before Play. The script catalog refreshes when the chosen entry changes; matching inspector values are retained while added, changed, and removed properties are reconciled. SWC transpiles TypeScript for isolated metadata inspection and again when Play starts; V8 runs the gameplay lifecycle only in the Play runtime.

## Layout

- `engine/main.rs` owns SDL3 window creation and the application loop.
- `engine/project.rs` handles scene files, hierarchy and validation.
- `engine/node_image.rs` evaluates texture graphs. `engine/studio.rs` and `engine/canvas.rs` implement the visual editors and HUDs.
- `engine/fun.js` supplies the `@engine/ILoveFunStuff` animation helpers.
- `engine/modules.js` supplies runtime UI, graphs, physics and parenting.
- `engine/assets.rs` manages the project assets directory and imports mesh files.
- `engine/geometry.rs` owns mesh data, built-in primitive geometry, and OBJ/glTF loading.
- `engine/script.rs` transpiles TypeScript on Play, embeds V8, runs script lifecycles, and reads/updates scene entities.
- `engine/scene.js` implements camera state, casts and scene memory.
- `engine/script_api.js` implements the script runtime, geometry/mesh API, entity and transform constructors, and decorators.
- `engine/ui.rs` translates SDL input for egui and lays out the toolbar, searchable Explorer, dockable Asset Manager and Console, viewport gizmos, profiler graph, and inspector.
- `engine/renderer.rs` owns mesh GPU resources, instance batching, built-in geometry, the depth-tested selection contour, the editor camera, and the Vulkan-backed rendering pipeline.
- `engine/shaders/mesh.wgsl` transforms and shades mesh vertices independently of their geometry.
- `out/src/engine.d.ts` declares the scripting API for TypeScript tooling.
- `out/src/game.ts` is the editable game script. Use the [editor replay](AGENTS/engine/editor.jsonl) for motion and shape editing and the [collector replay](AGENTS/engine/collector.jsonl) for Play.
- `out/tsconfig.json` includes the engine declarations and enables the legacy decorator typing used by SWC.

## Scripting API

Scripts register classes with `@Script` and extend `Runtime`. The editor discovers registered classes in the active entry and exposes them in the Inspector's Add script menu; no class name needs to be typed, and the catalog refreshes after edits are saved. The host calls `PreInit`, `OnInit`, and `OnUpdate`; normal shutdown calls `OnScriptRemove`. Changing a script's `Enabled` property invokes `OnDisable` or `OnEnable`. Exceptions in script requirements or lifecycle hooks are reported in the runtime Console; the default policy disables the throwing instance. Set `Debug.HookErrorPolicy` to `log` or `pause` for other behavior. `@Priority` controls initialization order, `OnFixedUpdate` runs before each physics step and `OnLateUpdate` runs after frame updates. The deprecated `@FixUpdate` keeps legacy 60 Hz behavior. Each `Construct` has a stable, read-only `Id` used by the engine's scene hierarchy and inspector.

Use **Add construct** to create a BillboardCanvas, Decal or BezierCurve. Double-click a billboard to edit its controls. Select a curve and drag its four handles in the viewport. The Inspector exposes all three coordinates and the sampling range. Parent a decal to a mesh and point local −Y toward the receiver. Use a Standard material or .ahimage and adjust depth, distance, opacity, angle fade and layer mask.

Scripts can call `Remove()` on any construct, register `OnRemoval` and `OnCollision` callbacks, and import `@engine/builtin/scheduler`, `@engine/builtin/input` and `@engine/builtin/compression`. See the [API examples](API.md#scene-services). Use UpperCamelCase for methods and lower camel case for data records. Existing lowercase method aliases remain available.

## Geometry and assets

Import `@engine/geometry` to use `Geometry.Primitive` (`Cube`, `Torus`, `Cylinder`, `Sphere`, and `Plane`) and `Geometry.Mesh`. `Construct.Mesh(name, primitive)` creates a mesh construct; pass a loaded mesh as the second argument to create one from an asset. `Geometry.Mesh.LoadFromPath` resolves catalog keys in the active asset scope. The Asset Manager imports OBJ, glTF, GLB, PNG, JPG, JPEG, WGSL, .ahimage, .ahmotion and .mat files. Choose a destination folder relative to assets. Drag a mesh onto the viewport to create a construct at the orbit target depth. Drag it onto the Inspector Mesh field to replace the current geometry.

Mesh geometry exposes `Vertices`, `Normals`, `Colors`, and triangle `Indices`, along with `GetVertex`, `SetVertex`, `SetVertexPosition`, `AddVertex`, `RemoveVertex`, `SetIndex`, `AddTriangle`, `Clear`, and `RecalculateNormals`. `SetVertexPosition` updates a vertex in place and avoids allocating a `Vector3` for deformation-heavy scripts. Keep indices in complete triangles and recalculate normals after deformation. Geometry changes made in script updates are sent to the renderer and retained between frames. Changed geometry travels through typed buffers. Use the mesh methods for edits and treat attribute arrays as read-only.

```ts
import * as Geometry from "@engine/geometry";

// Inside OnInit
const primitiveMesh = Construct.Mesh("Ripple", Geometry.Primitive.Cube);
const importedMesh = Geometry.Mesh.LoadFromPath("MonkeyHead.obj");
const prop = Construct.Mesh("Imported prop", importedMesh);
```

The runtime also declares `@DisallowMultiple`, `@RequireComponent`, generic `@Property<T>()`, `@Serialize`, `@Expose`, and `@RunInEditor` in the `.d.ts` file. `@RequireComponent` is checked before script lifecycle hooks. `@Property` defines editable inspector values for attached scripts. `@Expose` is a deprecated alias for one release; property defaults are read from initialized script instances in an isolated inspection context, without calling lifecycle hooks. `@Serialize` includes supported instance fields in the runtime scene snapshot. `@RunInEditor` remains metadata-only because scripts intentionally do not run before Play. Save the scene to persist script attachments and editor properties.

Use the global `Debug` object to change runtime settings. The Console remains visible in editor and play modes; it accepts JavaScript expressions while playing and shows timestamped, color-coded messages. Runtime entries include stack details on hover and a source link that opens the corresponding TypeScript line in VS Code when a source location is available. **Shift+F2** opens the profiler and its frame-time graph; **Shift+F3** opens viewport settings. `Console.Oneln(...)` and `console.log(...)` write output and `Console.Getln()` retrieves submitted console input. Prefix a message with `Warning:` to display it as a warning. Set `Debug.EnableRuntimeDebug = false` in a running script to disable the profiler and viewport debug controls; the Console remains visible. Toggle wireframe, normals or collider bounds in the viewport panel or through `Debug.Viewport.ShowWireframe`, `ShowNormals` and `ShowColliders`.

```ts
Debug.Console.Oneln("Runtime started");
Debug.EnableRuntimeDebug = false;
```

## Camera and Scene

Use `Runtime<MeshConstruct>` together with `@RequireComponent("mesh")` for direct access to `this.Entity.Mesh`. For camera scripts use `Runtime<Camera>` and `@RequireComponent("camera")`. Scripts require an attachment by default. Use `@Global` with `@Script` for a single unattached instance with a null entity. Keep object creation and changes inside lifecycle hooks. The metadata inspector evaluates module code before a Play scene is available.

```ts
import * as Physics from "@engine/physics";

@Script
@Global
class View extends Runtime {
  override OnInit(): void {
    const view = Construct.Camera("Main");
    view.Transform = new Transform(new Vector3(0, 2, -8), new Vector3(0.2, 0, 0));
    view.FieldOfView = 52;
    view.PerspectiveMode = "Perspective";
    Scene.UsedCamera = view;

    const prop = Construct.Mesh("Sample");
    prop.Material = "Daylight/Glass.mat";
    prop.ColorTint = new Vector3(0.4, 0.8, 1);
    const hit = Physics.Raycast(new Vector3(0, 0, -5), new Vector3(0, 0, 1));
    if (hit) prop.Name = hit.Entity.Name + " at " + hit.Distance;
  }
}
```

- **UsedCamera** selects an enabled camera for Play. Set it to null for the editor view. You can also set **Use in Play** in the Inspector. Camera forward is +Z at rest. Rotations use radians. Positive pitch about X looks down.
- **FieldOfView** is vertical degrees from 1 to 179, initially 45. **PerspectiveMode** accepts `"Perspective"` or `"Orthographic"`. `OrthographicSize` sets half the visible height. Zero matches the perspective view at 8 units. **ScreenResolution** exposes the current viewport in pixels as read-only Width and Height. **Frozen** holds the pose and lens until cleared. Scripts continue to run.
- **Entities** returns a shallow copy of the scene list. `Physics.Raycast(origin, direction, options?)` returns the nearest hit or null. `Physics.Shapecast(origin, direction, shape, options?)` returns hits ordered by distance. Pass a radius or box half extents. Directions are normalized, distances use world units and the default limit is infinite. Hits expose Entity, Position, Normal and Distance. Casts include scripted geometry edits. Picking and casts use CPU geometry before GPU-only displacement and procedural animation.
- **Uptime** counts simulated seconds since Play, including the host's frame delta cap. **AssetStreaming** defaults to true. Imported mesh data is decoded in V8 on demand and unused static imported GPU meshes are evicted. Set false to preload and retain them. CPU geometry remains in the project catalog for picking. This is synchronous residency management.
- **AllocateMemory(bytes)** returns a zeroed Uint8Array. **Memory** counts bytes held by this scene's explicit allocations, with a 256 MiB budget. **FreeMemory(buffer)** releases the scene's reference and accounting. Drop other references for garbage collection. Play teardown releases the scene.

## Materials and daylight

Drop TTF, OTF, WOFF2, .blend, OBJ, glTF, GLB, PNG, JPEG, WGSL, .ahimage or .mat files from the desktop into the editor to import into the Asset Manager's current folder. Material dependencies must already be in the project or arrive in the same drop at the paths in the material. Within the editor you can drag any catalog entry.

| Drag | Destination |
| --- | --- |
| Mesh | Viewport to place a new object at pivot depth, or an Explorer mesh row or Inspector Mesh field to replace geometry |
| Material | Visible mesh or terrain, Explorer mesh or terrain row, or Inspector Material field |
| Image | Any of the nine material map fields |
| WGSL | Material's shader field |

Click a raster image or shader to start a new material draft. Drop it on a mesh or its Explorer row to base the draft on that mesh's material. The draft uses the image as ColorMap or the shader as its shading hook. Creating the new material assigns it to the target, leaving the previous file intact.

Use **New material** in the Asset Manager. Name the file, choose a surface and maps, then create it. Click its name to edit and save. Choose the material on any mesh in the Inspector. Mesh tint is linear RGB. In scripts set `Material` to an assets-relative .mat path or null. Project material files persist across launches. Save the scene to keep layout and lighting edits.

| Map | Interpretation |
| --- | --- |
| ColorMap and AlbedoMap | Two sRGB layers multiplied with vertex color and tint |
| NormalMap | Tangent-space XYZ, neutral near RGB 128,128,255 |
| RoughnessMap | Red channel multiplied by roughness |
| MetalnessMap | Red channel replaces the scalar metalness |
| AOMap | Red channel scales ambient light |
| OpacityMap | Red channel multiplies opacity in the main, mirror and shadow passes |
| EmissiveMap | sRGB multiplied by emission color and intensity |
| DisplacementMap | Red channel moves existing vertices along local normals, including the shadow pass |

OBJ texture seams and glTF UV set zero are preserved. Built-ins include UVs and static meshes refine for displacement up to a 131,072 triangle subdivision budget. Animated material graphs update on the GPU. Assign texture maps explicitly. Embedded glTF materials and OBJ material libraries are not converted.

Select the sun on the floating toolbar beside the Inspector for lighting. The sliders above it return to object properties. All changes preview live. Lighting controls daylight, atmosphere and grading. Open Terrain for global water and grass. The HDR renderer combines a 2048-square sun shadow map, hemispheric illumination, screen-space diffuse bounce and AO. Off-screen surfaces cannot contribute to that bounce. Sky clouds use a reduced-resolution volume march. The Cloud mesh surface is separate.

- **Atmosphere** integrates mist density between the eye and the surface. Set Base altitude near water level. Increase Height falloff to carry haze higher into the hills. Clear distance protects nearby colors. The default far clip is 1,000 units.
- **Water** works best on horizontal meshes with the origin at water level. Each distinct water height renders a mirrored sky and opaque scene. Place a sloping floor underneath to see refraction, moving caustics and foam. Absorption determines how quickly the floor disappears into the deeper color. Only opaque geometry visible in the main view is available for refraction. Reflections use the ground surface beneath grass and omit other water surfaces. Setting Reflections to zero skips the reflection passes.
- **Grass** generates tapered, wind-driven blades on upward-facing triangles, with density in blades per square world unit and an adjustable wildflower fraction. Roots follow vertex animation and displacement. Large surfaces concentrate the scatter budget around the camera to preserve nearby blade spacing as the mesh grows. Render distance controls how far blades extend. Their density and size decrease toward the edge. Ground blend samples the surface below each blade. Blade variation adjusts brightness. Set density to zero for just the ground.

Open `out/assets/Daylight` for editable Sand, Stone, Brick and Glass node images. Glass uses view-dependent sky reflections. Update old Limestone and Porcelain references to Stone and Glass.

To customize a material, import a trusted WGSL file and select it under **WGSL file**. Save the material after editing the file to recompile. Validation errors appear in the Asset Manager. A failed edit leaves the previous GPU material installed. Define the following function, which receives lit linear color before fog and post-processing. `frame` is declared in `engine/shaders/common.wgsl`. See `out/assets/Daylight/Glass.wgsl` for an example.

```wgsl
fn shade(color: vec3f, world: vec3f, normal: vec3f, uv: vec2f, time: f32) -> vec3f {
    return color * (0.9 + 0.1 * sin(time + world.y * 3.0));
}
```

## Automation and profiling

Shift+F2 shows rolling frame statistics, entity and draw counts and CPU time for the script, snapshot, UI, materials and render work. These are host timings. For a runtime material that must be ready on the first frame of an effect, put `// @prewarm` in the first four lines of its WGSL file. The editor prepares it at Play startup.

Run `cargo run --release` for performance measurements. Presentation requests uncapped mode where supported. The development profile keeps assertions and symbols with targeted compile optimization for the interactive editor. The opt-in [agent interface](AGENTS/engine/automation.md) accepts ordered JSON Lines through stdin and writes replies to stdout.

```powershell
Get-Content AGENTS/engine/editor.jsonl | cargo run --release -- --agent
```

This replay captures the timeline, canvas and rig in `target/captures`. See [measurements and setup](AGENTS/engine/performance.md). FPS depends on device, viewport, driver and workload.

## Platform notes

SDL3 is built by its crate on Windows, Linux, and macOS. Vulkan presentation still requires a system Vulkan loader and a driver that supports the window system. Linux additionally needs the usual X11 or Wayland development/runtime libraries. This starter is configured for those platforms, but must be built and exercised on each target before considering the ports verified.

### Scene composition and scripting

Right-click a construct and choose Save as prefab. Click the .ahprefab in the Asset Manager to insert it. Use Point Light, Spot Light or Directional Light to supplement global lighting. Enable Colliders in Viewport settings to inspect body bounds during Play. Select Persistent to keep a subtree when switching scenes. Use @Property for grouped fields, colors, arrays and references. The script watcher reloads methods while playing. Restart Play after structural changes. See the [API reference](API.md#composition-and-play-services) for scene loading, storage and hot reload.


Add a ParticleSystem to preview an effect in the viewport. In the Inspector use Presets, playback, Seek, and the expandable modules. [Particle scripting](API.md#particle-systems) covers runtime playback, curves, shape emitters and ImageNode maps.
