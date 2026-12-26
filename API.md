# Aghari API

Start with the [editor guide](README.md) or the [complete signature reference](reference.md).

The host selects `out/src/game.tsx` at startup if present, otherwise `out/src/game.ts`. Keep a single game entry. Engine imports can span lines. Use static relative imports such as `import { make } from "./actors";` for local TypeScript and TSX modules under the entry directory. Each module runs once per load in a given script context. The watcher includes nested source files. The embedded host has no npm module loader. The editor runs module initialization and constructors in a separate V8 context to inspect properties. Create game objects inside lifecycle hooks.

Use named constants for fixed choices. Literal values remain compatible with saved JSON. Paths, names, IDs, event channels and user-defined values are strings.

## Modules

- [Runtime and decorators](#runtime-and-decorators)
- [Constructs and coordinates](#constructs-and-coordinates)
- [Scene](#scene)
- [@engine/animation](#engineanimation)
- [@engine/ui](#engineui)
- [@engine/physics](#enginephysics)
- [@engine/geometry](#enginegeometry)
- [@engine/nodeImage](#enginenodeimage)
- [@engine/material](#enginematerial)
- [@engine/shader](#engineshader)
- [Terrain and rendering](#terrain-and-rendering)
- [Particle systems](#particle-systems)
- [@engine/audio](#engineaudio)
- [@engine/builtin/input](#enginebuiltininput)
- [@engine/builtin/scheduler](#enginebuiltinscheduler)
- [@engine/builtin/compression](#enginebuiltincompression)
- [@engine/builtin/debug](#enginebuiltindebug)
- [@engine/storage](#enginestorage)
- [@engine/os](#engineos)
- [Editor files and command records](#editor-files-and-command-records)

### Imports and console names

| Import | Exports | Console name |
|---|---|---|
| `@engine/geometry` | Primitive, Mesh | Geometry |
| `@engine/builtin/scheduler` | Sleep, Await, Delay, Defer, Every | Schedule |
| `@engine/os` | GetInfo, GetWindowInfo, DateTime, UnixTime, MonotonicTime, SetFullscreen, SetWindowSize, SetWindowTitle, CopyText | OS |
| `@engine/web` | Request, Socket, OpenURL | Web |
| `@engine/ILoveFunStuff` | Spirograph, Confetti, Scramble | ILoveFunStuff |
| `@engine/storage` | Get, Set, Remove | Storage |
| `@engine/builtin/input` | Bind, BindAxis, Rebind, SetCursor, Rumble, IsDown, WasPressed, WasReleased, Axis, OnEvent, Gamepads, Pointer, Delta, Scroll, Text, Touches | Input |
| `@engine/builtin/compression` | Compress, Decompress | Compression |
| `@engine/builtin/debug` | Console, Now, Log, Warn, Error, HookErrorPolicy, DrawLine, DrawRay, DrawBox, EnableRuntimeDebug, Viewport, BeginSpan, EndSpan, Counter, Sample, Assert, Snapshot | Debug or Out |
| `@engine/nodeImage` | Graph, Kind, Port | NodeImage |
| `@engine/ui` | Element factories, Canvas, Jsx, Create, Find, OnClick, OnChange, Clear, Move, Set, Remove, Append, Animate, Tween, styling enums | UI |
| `@engine/physics` | Gravity, SetGravity, Mode, Shape, Attach, Impulse, ImpulseAt, AddForce, AddTorque, SetVelocity, SetAngularVelocity, CreateJoint, OnContact, Raycast, RaycastAll, RaycastAny, Shapecast, OverlapSphere, OverlapBox, OverlapsSphere, OverlapsBox | Physics |
| `@engine/audio` | Play, Pause, Resume, Stop, SetPitch, SetVolume, Fade, SetPosition, SetMasterVolume, SetBusVolume, GetBusVolume | Audio |
| `@engine/shader` | Publish, Dispose, LoadSource, SetPostProcess, SetFloat, SetVector, SetColor, SetTexture | Shader |
| `@engine/material` | Create, Load, GetVector, GetFloat, MapSlot, Filter, Surface, Dispose, SetFloat, SetVector, SetColor, SetTexture | Material |
| `@engine/animation` | Animator, Skeleton, Bone, Tween, Get, Channel, UIChannel, Interpolation, Easing | Animation |

Use imports for module-only names in TypeScript. The Play console also exposes short names such as UI and Physics.

Material, Animator, Bone, Skeleton, LightKind, HookPolicy, Construct, MeshConstruct, ParticleSystem, Camera, Vector2, Vector3, Color, Quaternion, Mathf, Transform, Random, Projection, Component, OS, Debug, Viewport, Scene, Runtime and decorators are globals. Ray is a global TypeScript interface. Type names below appear in the declarations. Runtime handles are scoped to one Play session. A scene switch reuses the script context and re-creates the scene and script instances. Avoid retaining entities across switches.

## Runtime and decorators

| Member | Meaning |
|---|---|
| `Runtime<T>` | Base script class. T is the attachment type. Default Construct or null. |
| `Entity` | Read-only attachment reference, null for a global script. |
| `Enabled` | Script switch. Assigning a different value dispatches the corresponding enable hook. |
| `PreInit()`, `OnInit()` | Called in that order on each instance after properties and requirements are applied. |
| `OnUpdate(deltaSeconds)` | Per-frame update in seconds, or fixed ticks with FixUpdate. |
| `OnScriptRemove()` | Teardown on Stop, scene switch or normal host shutdown. |
| `OnEnable()`, `OnDisable()` | Run on script Enabled changes. |
| `@OptionalAttachment` | Suppress the missing-attachment warning for a script used only in some scenes. |
| `@Script` | Register a class. Runs once per attachment. Missing attachments produce a console warning. |
| `@Global` | Run one unattached instance. Cannot be combined with attachments or component requirements. |
| `@RequireComponent(type)` | Restrict attachments by `ComponentType`, for example `Component.Mesh` or `Component.ParticleSystem`. Multiple requirements all apply. |
| `@DisallowMultiple` | Reject more than one attachment of this script across the scene. |
| `@Priority(number)` | Lower values initialize first. Default zero. |
| `OnFixedUpdate(dt)`, `OnLateUpdate(dt)` | Before each 120 Hz physics step and after variable updates respectively. A script can implement both. |
| `@FixUpdate` | Deprecated for one release. Run OnUpdate at 60 Hz with up to five catch-up ticks. Physics uses a separate 120 Hz clock. |
| `@Property`, `@Property(options)` | Include an initialized field in the Inspector and property snapshot. See [field options](#composition-and-play-services). The `@Expose` alias is deprecated for one release. |
| `@Serialize` | Include supported instance fields in serialization, excluding entity. |
| `@RunInEditor` | Metadata flag only. Lifecycle hooks execute in Play. |
| `ComponentType`, `PropertyValue` | Component name union and field values including scalars, Vector3, Color, construct references, null and scalar arrays. |
| `RuntimeScriptConstructor`, `EngineClassDecorator`, `EnginePropertyDecorator` | TypeScript helper types for a parameterless script constructor and the two decorator signatures. |

`Debug.HookErrorPolicy` selects `disable` (default), `pause` or `log`. All three log the stack. Set `Scene.Paused` to pause script updates, tasks and physics, or adjust `Scene.TimeScale` (nonnegative, default 1).

Property accepts min, max, step, tooltip, group, type and choices. Bare @Property and @Property() infer scalar, Vector3, Color and primitive array types. Specify {type:"entity"} for a nullable Construct, {type:"asset"} for an asset path and {choices:["Low","High"]} for a string enum. @Expose remains a deprecated alias. Declare keys on the EventChannels interface to type On, Once and Emit. Unknown channel names still use the string API.

The script watcher swaps prototypes during Play, preserving public fields. Use override OnReload() to refresh derived values. Restart Play after structural changes such as private fields, attachment changes or new constructor state. Source maps translate script frames in console details.

### Playtest contexts and preferences

In File → Playtest, create a named context with a JSON object of settings. Save edits or a new name with the disk icon. Choosing a context applies to the next Play session. Scripts read `Runtime.Context.name` and `Runtime.Context.settings` across scene switches. Settings are game data. For example, the game decides what a platform profile changes. Stack `@RunOnContext("Mobile")` and `@RunOnContext("Tablet")` to allow either. An undecorated script runs in any context, subject to normal attachment and `@Global` rules.

Preferences saves per user on exit alongside the layout. Search for shortcuts to see the keymap. New scene quality sets the initial anti-aliasing mode. For named scenes, autosave writes a separate recovery file when the scene differs from disk. File → Recover autosave opens a newer snapshot. Save explicitly to replace the primary scene.

## Constructs and coordinates

| Member | Contract |
|---|---|
| `new Vector3(X?, Y?, Z?)` | Read-only numeric X, Y, Z. Defaults to zero. |
| `new Transform(Position?, Rotation?, Scale?)` | Read-only Vector3 fields. Defaults to zero position, zero rotation and unit scale. Write the Local or World properties to edit. |
| `new Construct(Name)` | Create an empty entity in the active scene. |
| `Construct.Mesh(name?, source?)` | Pass a primitive name or a Mesh. Defaults to Cube. The third-argument mesh overload is deprecated for one release. |
| `Construct.Camera(Name?)`, `new Camera(name?)` | Create a camera. Select it with Scene.UsedCamera. |
| `Construct.BillboardCanvas()`, `Construct.Decal()`, `Construct.BezierCurve()` | See [spatial constructs](#spatial-constructs) for options, controls and sampling. |
| `Remove()`, `OnRemoval(fn)`, `OnCollision(fn)` | See [scene services](#scene-services) for callback order and cancellation. |
| `Construct.Group(name?)` | Create a non-rendering parent. Any construct can have children. |
| `Construct.RigidBody(name?, options?)` | Create an invisible body with a collider. Parent visuals to it or use Physics.Attach on a mesh. |
| `Construct.BoxCollider(name?)`, `Construct.SphereCollider(name?)` | Create static box or sphere bodies. |
| `Id`, `Name` | Stable numeric ID within the scene and editable display name. Names can repeat. |
| `Enabled`, `Active` | Own enable flag and read-only effective flag including parents. Disabled branches skip rendering, casts, physics and script updates. |
| `Parent`, `Children` | Assign another construct or null. Children returns a snapshot of direct children. Reparenting retains world pose. Cycles are rejected. |
| `IsGroup`, `IsCamera` | Read-only kind flags. |
| `Transform` | World transform. Parent edits move, rotate and scale descendants around the parent. Uses component scale and rotation, without shear. |
| `Mesh`, `Primitive` | Geometry handle and primitive identity or null. MeshConstruct requires a Mesh. Camera cannot hold a mesh. |
| `Body`, `Canvas` | Physics Body or UI CanvasData. Null when absent. |
| `MeshConstruct.ColorTint` | Linear RGB multiplier, initially white. Accepts Color or Vector3. |
| `MeshConstruct.Material` | Relative .mat key or null for default shading. |
| `MeshConstruct.Texture` | Published graph key or saved .ahimage path. Overrides Material with a color-map surface until reset to null. |
| `Camera.FieldOfView` | Vertical degrees, 1–179. Default 45. |
| `Camera.PerspectiveMode` | Perspective or Orthographic. |
| `Camera.ScreenResolution.Width`, `Height` | Current physical viewport pixel dimensions. |
| `Camera.Frozen` | Capture projection and pose until set false. Clones preserve the captured pose. RenderToTexture and TargetSize stay live while frozen. |

Positions use world units. Editor angle fields display degrees. Script and serialized transform rotation uses radians with Y then X then Z applied to a vector. A resting camera looks along +Z and positive X pitch looks down. Object coordinates remain in world space when nested.

Inside a script's OnInit, use the following to parent an imported mesh and select a camera.

```ts
import * as Geometry from "@engine/geometry";

const stage = Construct.Group("Stage");
const prop = Construct.Mesh("Idol", Geometry.Mesh.LoadFromPath("MonkeyHead.obj"));
prop.Parent = stage;
stage.Transform = new Transform(new Vector3(1, 0, 0), new Vector3(0, Math.PI / 2, 0));
const camera = Construct.Camera();
camera.Transform = new Transform(new Vector3(0, 1, -8));
Scene.UsedCamera = camera;
```

Import Geometry with `import * as Geometry from "@engine/geometry";` in game scripts.

**Removal and contacts.** `Remove()` detaches the entire subtree immediately, clears the active camera if needed and calls attached scripts’ `OnScriptRemove` once. `OnRemoval(callback)` receives the removed construct, children first. Calling Remove again is harmless. `OnCollision(callback)` shares the Physics.OnContact event stream and requires bodies for contacts. Both registration methods return unsubscribe functions. Removal callbacks apply to explicit removal during Play. Use OnScriptRemove for session shutdown.

### Spatial constructs

- `Construct.BillboardCanvas(name?, children?, width?, height?)` creates a screen-facing canvas centered at the projected world position in Play. Its default size is 200 × 60 logical pixels. Scale.X controls uniform magnification. Canvas buttons and handlers work as on a HUD.
- `Construct.Decal(name?, material?)` projects along local −Y onto the parent and nearby receivers. Set scale X/Z for half extents and ProjectionBox fields depth (0.2 around origin), distance (1 beyond the box), angle_fade (0.45 normal cosine), opacity (1), and mask (all 32 Layer bits by default). Rotate and scale it to fit a flat surface. Supply a Standard .mat or .ahimage key. A depth bias resolves coplanar overlap. Combined color and albedo alpha multiplies opacity. Decals cast no shadow.
- `curve.SampleProgress(fraction)` returns a world-space `Vector3` by distance along the transformed curve. `curve.Curve.SampleProgress(fraction)` measures and returns local coordinates. Fractions clamp to 0–1. Sampling rebuilds a 192-segment length table for smooth paths to account for edits and non-uniform scale. Use `Sample(value)` for the original parameter range.
- `Construct.CircularCurve(name?, radius = 2, range?)` starts in the XZ plane. The first three points are the center and two axis endpoints. Edit the axes to tilt or stretch the circle. `Construct.PolylineCurve(name?, points?, range?)` joins four points with three line segments. Both expose the same sampling calls as Bézier paths.
- `Construct.BezierCurve(name?, points?, range?)` creates a cubic path with four local XYZ triples. Select it in Explorer, then drag the handles parallel to the view plane or edit XYZ in the Inspector. The parameter range defaults to [0, 1] and must increase. Samples clamp to the endpoints. The path and billboard are viewport overlays without depth occlusion.

```ts
const path = Construct.BezierCurve("Flight", undefined, [0, 5]);
path.Curve.points[1] = [-1, 3, 0];
const midpoint = path.Sample(2.5); // World position including the construct transform
const local = path.Curve.Sample(2.5);
```

Construct.Mesh(name, source) accepts a primitive or Geometry.Mesh. Construct.Instances(name, source, transforms) uses world-space Transform records with a shared mesh and appearance. Edit Instances to update copies. Null draws the original and an empty array draws none. RenderLayer and RenderOrder sort ascending within each pass. Visible controls visual submission, Opacity applies dithered coverage, CastShadow and ReceiveShadow default true. Custom full modules own their fragment logic.

Construct.Light(name, {kind,color,intensity,range,angle,shadows}) creates a Point, Spot or Directional source. Modify the Light record. Direction is local +Z, angle is the full cone in degrees. Up to 16 lights supplement daylight. Optional shadows use the first 32 caster bounds (ellipsoids for spheres, oriented boxes otherwise). The daylight shadow map uses triangles. Camera.Near and Far default to 0.1 and 1000. OrthographicSize is half the visible height. Zero preserves legacy FOV scaling.

Choose lights with `LightKind.Point`, `LightKind.Spot` or `LightKind.Directional`.

### Math and cameras

Vector3 methods work as static functions or instance methods. `Vector3.Add(a,b)` and `a.Add(b)` produce a new vector. Subtract, Multiply and Divide work componentwise. Scale takes a scalar. Dot, Cross, Distance, DistanceSquared, Normalized, Length, LengthSquared, Lerp, Reflect, Angle and EpsilonEquals use world units and radians. Normalizing zero returns zero. Project returns the component parallel to the supplied axis. Unproject subtracts that component. EpsilonEquals uses Euclidean distance with a default tolerance of 0.000001.

Write LocalPosition, LocalRotation, LocalScale, WorldPosition, WorldRotation or WorldScale on a transform. Translate adds a world offset. Rotate applies a world Euler delta. LookAt(target, up?) aims +Z and defaults to world Y up. Constructs expose Forward, Right, Up, LocalToWorldPoint, WorldToLocalPoint and SetWorldTransform(transform) or SetWorldTransform(position, rotation?, scale?). Zero scale has no inverse.

Camera.WorldToScreenPoint returns Vector2 in physical viewport pixels with the top left at zero. WorldToViewportPoint uses normalized coordinates. ScreenToWorldPoint(point, depth) uses forward-axis depth. ScreenPointToRay returns a Ray with Origin and normalized Direction. These functions respect frozen views and Projection.Orthographic. Texture cameras use TargetSize. World-to-screen and world-to-viewport projection throw RangeError on or behind the camera plane.

Globals include Random, Vector2, Vector3, Quaternion, Mathf, Color, Projection and Component. Ray names the TypeScript shape returned by ScreenPointToRay. Coordinates are left-handed with +X right, +Y up, +Z forward. Rotations use radians, applied Y then X then Z. Quaternion supports Euler, ToEuler, LookRotation, FromAxisAngle, Multiply, Rotate and shortest-path Slerp. Mathf provides Deg2Rad, Clamp, Lerp, Remap and SmoothDamp(value,target,{velocity},smoothTime,dt). Reuse the velocity record. Position, Rotation and Scale assign world values and propagate to descendants. Transform is the live record until replaced. Use its World or Local setters or reassign a shortcut to propagate changes. Component-wise mutation bypasses propagation.

Vector2 supports arithmetic, distance, normalization, dot product and interpolation. Quaternion provides Identity, Conjugate, Inverse, Normalized and Angle (radians). Mathf includes Deg2Rad, Rad2Deg, MoveTowards, InverseLerp, SmoothStep, Sign and DeltaAngle (degrees).

Color uses normalized RGBA. FromBytes and FromHex accept sRGB bytes or RGB/RGBA hex. ToLinear and ToSRGB convert explicitly. UI factories and Set convert Color to bytes without implicit gamma correction. Call ToSRGB first for linear input. Graphs and materials take normalized values. Legacy tuples and ColorTint Vector3 remain valid.

`new Random(seed)` creates an independent deterministic sequence. Next returns a value in [0,1). Range(min,max) and NextInt(min,max) use an exclusive upper bound. SetSeed restarts the stream.

Camera.RenderToTexture(width=512,height=width) returns a runtime texture key. Assign it to a mesh Texture or a runtime material map. Up to four cameras render opaque geometry with a solid sky clear, excluding other camera feeds, terrain overlays, grass and water. Set TargetSize to null to release the target after detaching consumers. Each dimension is limited to 2048 pixels.

## Scene

| Member | Behavior |
|---|---|
| `Name` | Current bare scene name. Empty for an untitled editor scene. |
| `Switch(name, params?)` | Queue a switch for the next host frame. The last request wins. Supply a bare saved name and JSON-compatible data, default null. Invalid destinations report a console error. |
| `Parameters` | Incoming payload or null. Available during initialization. |
| `OnSceneSwitched<T>(callback)` | Register a destination callback receiving (params, name) after bootstrap. Returns an unsubscribe function. Register in OnInit for each scene. Initial Play does not emit a switch. |
| `Entities` | Read-only snapshot of current constructs, including disabled ones. |
| `UsedCamera` | Active camera or null for the editor view. |
| `RenderResolution.Width`, `RenderResolution.Height` | Read-only main 3D render size in pixels. Defaults to the physical viewport size. |
| `SetRenderResolution(width, height)` | Fix the main 3D render size during Play. Each dimension must be an integer from 1 to 4096 pixels. Invalid values throw `RangeError` and leave the size unchanged. |
| `ResetRenderResolution()` | Resume following the physical viewport. Stop and scene switches also clear the override. |
| `RaycastAny`, `OverlapsSphere`, `OverlapsBox` | Deprecated aliases for the Physics functions. See [spatial math and casts](#spatial-math-and-casts). |
| `AssetStreaming` | True keeps only used imported meshes GPU-resident and lazily decodes imported JS data. False loads all imported meshes. |
| `Uptime` | Elapsed simulation seconds since scene initialization. |
| `Memory` | Bytes in explicit scene allocations. |
| `AllocateMemory(bytes)`, `FreeMemory(buffer)` | Allocate a zeroed Uint8Array within a 256 MiB scene budget and release its accounting. Release your own references for collection. |

Call `Scene.SetRenderResolution(1280, 720)` in `OnInit` or from a settings button. The renderer scales the 3D image to fill the viewport and keeps the camera projection matched to the displayed aspect ratio. The override survives window resizes. The HUD, screen coordinates, `Camera.ScreenResolution` and camera texture sizes stay independent. Post-process shaders receive the 3D render size in their `size` argument. Use `OS.SetWindowSize` to resize the window itself.

```ts
@Script
@Global
class Travel extends Runtime {
  override OnInit() {
    Scene.OnSceneSwitched<{ score: number } | null>((data, name) => {
      if (name === "Results") Construct.Group("Score " + (data?.score ?? 0));
    });
    if (Scene.Name === "Lobby") Scene.Switch("Results", { score: 42 });
  }
}
```

Create and save both named scenes first. The script runs globally through its explicit @Global decorator. Save and Open are editor or agent operations. Stop restores the original editor snapshot. With no switch, Stop also keeps supported attached property values. After switching, the original editor values are preserved to prevent ID collisions.

### Events and search

Scene and each construct have independent event channels. `On<T>(channel, fn)` and `Once<T>(channel, fn)` return unsubscribe functions. `Emit(channel, payload?)` dispatches synchronously in descending priority, preserving registration order at equal priority. See [event routing](#event-routing) for filters, bubbling and broadcasts. A once listener detaches before its callback runs. `entity.Observe("Transform.WorldPosition", (value, previous) => ...)` samples a field or dotted path after each update. Several writes within the frame produce one callback. For mutable objects use a path to the specific value of interest.

| Scene or construct method | Result |
|---|---|
| `FindById(id)`, `FindByName(name)`, `FindByAnnotation(name, value?)`, `FindFirst(predicate)` | First match or null. |
| `FindAllByAnnotation(name, value?)`, `FindInRadius(position, radius)` | Annotation existence or strict value matches. Radius uses world origin and skips folders. |
| `Query({annotations, component, group, active, name, layer})` | All matches for the supplied fields. Use Component.Mesh, Component.AudioSource and other Component values. A group can be an ancestor, its ID or name, or a boolean IsGroup test. |
| `RaycastAny(o,d,options?)`, `OverlapsSphere(p,r,options?)`, `OverlapsBox(p,halfExtents,options?)` | Boolean physics tests. |

Construct searches use breadth-first descendants and exclude the receiver. Searches include disabled constructs unless filtered by active. Physics queries always require active targets. Set `entity.Annotations.team = "red"` then use `Scene.Query({annotations: {team: "red"}})`. The legacy Properties, FindByProperty, FindAllByProperty and properties query option remain aliases. Values are boolean, number or string. Use `Construct.Folder(name?)` for an organizational parent. Folder Transform is undefined and assignments throw. Spatial children inherit from the nearest spatial ancestor. An input binding such as `Construct.InputBinding("Jump", ["Key.Space"])` participates in Input polling, emits pressed and released locally and sends the scene an event named Jump with {phase,source}.

### Composition and Play services

Right-click the selected prefab root and choose Save as prefab. The default destination is scene/<name>.ahprefab in a saved scene. Use an unused name. A prefab uses the scene JSON schema with one root. Click its asset to insert a copy. Scene.Instantiate(path,options?) returns a fresh root, Scene.LoadAdditive(sceneName,options?) returns the added roots, and entity.Clone(options?) copies that subtree. Options are name, parent, position, rotation and scale. Folder roots ignore the three transform options. IDs and internal entity references are remapped. Geometry is shared for runtime clones. Use global assets for content shared across scenes. Additive loading uses the active asset scope and lighting. Persistent roots and descendants survive Scene.Switch, which rebuilds scripts and resets scene subscriptions.

### Project data and operating system

`Scene.Data` is available without imports during Play. Both stores support Get, Set and Remove. Calling the store directly also reads a key. Missing keys return null or the supplied fallback.

```ts
const data = Scene.Data;
data.FromGlobal.Set("coins", data.FromGlobal("coins", 0) + 1);
data.FromLocal.Set("checkpoint", { x: 4, y: 1, z: 2 });
const coins = data.FromGlobal.Get("coins", 0);
data.FromLocal.Remove("checkpoint");
```

The engine writes JSON to `out/.aghari-data.json` atomically, up to 8 MiB for the project. Set writes immediately, so Stop preserves progress. Reads return copies from a per-runtime cache. Writes refresh from disk before committing and replace the cache after success. The global bucket spans scenes. The local bucket follows the active scene name, including after Scene.Switch. Additive content shares the active scene. Save As uses the new name. Untitled scenes share the empty name. Use these stores for occasional saves. The earlier Storage module retains its existing file.

## @engine/animation

Key easing accepts presets or a cubic Bézier object such as `{Bezier:[0.22,0.1,0.3,1]}`. Handles are normalized time and progress pairs. The two time values must fall in [0,1] and progress in [-2,3]. Easing applies to the segment leaving a key. The rig and scalar editors share this format.

Use **IK** in the rig toolbar to set chain length, iterations and tolerance. Moving a bone with the translation gizmo bakes a pose on its ancestor chain. In Play, `Skeleton.TrackIK` installs a scene-local solver. It accepts a construct or a world-space point and returns a disconnect function. Set up tracking again when switching scenes.

Select a Skeleton or one of its Bones and press **Ctrl+4**. Each bone gets a pose row. Select a row and use the viewport move, rotate and scale gizmos to record transforms. Press **I** to key a pose, **M** to add an event or open **Events** to name and retime it. Drag the playhead to scrub, drag empty track space to box-select, then drag selected diamonds to retime. **Studio** isolates its subtree on a dark stage. **In scene** keeps surrounding objects visible. Press **F** to frame the selection. For a canvas layer, open its canvas and choose **Motion**.

For canvas layers and existing scalar clips, use the channel editor.

1. Choose a channel. Press **I** or click **Key** to record the editable value at the playhead.
2. Scrub the ruler, choose **Rest** to edit the source with the gizmo or Inspector, then key again. To leave the source unchanged, edit the selected diamond’s **Value** directly.
3. Drag diamonds to retime them. Frame snapping uses the displayed fps. The arrow buttons jump between keys. Ctrl+D places a duplicate after the selection. Ctrl+V pastes at the playhead. Tab opens the curve view. Undo and redo use scene history.
4. Choose interpolation and easing on the starting key of each segment. **Step** holds the value. **Linear** blends it. **Smooth** uses zero endpoint slopes. **Cubic** uses the first key’s outgoing and next key’s incoming slopes in units per second. Easing remaps time before interpolation.
5. Play or pause the preview. **Auto** starts playback in Play. **Loop** repeats. Save the scene to retain the clip. Under **File**, **Export** copies JSON and **Import** accepts pasted JSON. **Clips** loads or saves reusable `.ahmotion` files under the asset root or `scene/`. Saving requires an unused name. Use Ctrl+I to import external files.

Each target has one active clip. Use `player.Register(name, clip)` to keep additional clips on the player. `PlayClip(name, seconds?)` and `CrossFade(clip, seconds)` blend from the current pose into the new clip’s keyed channels. The bank lasts for the player’s lifetime. Save individual clips for reuse.

Clips accept up to 4,096 event records in `events`, each with a nonempty `name` and a `time` in seconds. Use M in Motion to add a marker. `OnEvent("Footstep", (time, player) => ...)` listens for a specific event. `OnEvent((name, time, player) => ...)`, `OnLoop(player => ...)` and `OnComplete(player => ...)` return unsubscribe functions. Playback fires crossed markers. Seeking samples silently. Loop callback processing is capped at 256 wraps per update. Scene tint channels are TintR, TintG and TintB. Canvas colorR, colorG and colorB use normalized values from 0 to 1.

See the [timeline shortcuts](README.md#timeline-shortcuts). Keys use seconds and unique channel/time pairs. Times run from zero to duration inclusive. Values hold before the first and after the last key. A clip defaults to a two-second editing range with autoplay and Loop off. Playback stops at `player.EndTime`, the last key time across the rig, or wraps there when looping. An event-only track uses its last marker. Keep events within the playback range. The editor accepts up to 16,384 keys and 24 hours. FPS only affects editing. Scene channels use world coordinates and Euler radians. Canvas positions and dimensions use design units. Opacity runs from zero to one.

```ts
import * as Motion from "@engine/animation";
import * as UI from "@engine/ui";

@Script
@Global
class Lift extends Runtime {
  override OnInit() {
    const prop = Construct.Mesh("Lift");
    const y = Motion.Channel.PositionY;
    const rig = new Motion.Skeleton("Platform");
    const joint = rig.AddBone("Lift joint");
    prop.Parent = joint;
    const player = new Motion.Animator(joint, {
      events: [{name:"Arrive", time:1}],
      duration: 1, looping: false,
      keys: [
        { channel: y, time: 0, value: 0, easing: Motion.Easing.Sine },
        { channel: y, time: 1, value: 2 }
      ]
    });
    player.OnEvent("Arrive", () => Console.Oneln("Arrived"));
    player.Pause().Seek(0.25).Play();
    const hud = UI.Create("HUD", [UI.TextSpace({ id: "hint", text: "Lift", opacity: 0 })]);
    UI.Tween(hud, "hint", Motion.UIChannel.opacity, 1, 0.4);
  }
}
```

Use `Motion.Get(target)` or `entity.Animator` to retrieve a player. `Load` and `Import` replace the clip. `Export` returns JSON. `Seek` samples immediately, `Pause` preserves time and `Stop` samples zero. `Speed` scales elapsed game time. `Motion.Tween` builds a two-key, non-looping clip with InOut easing by default. Use a single clip for simultaneous channels. Playback runs before physics. Prefer kinematic bodies for animated colliders.

### Skeletons and inverse kinematics

In Explorer, create a Skeleton, parent a chain of Bones, then parent rigid visuals under the bones. Position each joint at a different point. The solver uses FABRIK, fixes the root and preserves segment lengths. It aims local +Z along each segment. Targets beyond reach extend the chain. The return value is the remaining world-space distance. Use a contiguous chain in root-to-tip order. The default limit is 24 iterations at 0.001 tolerance.

```ts
const rig = Construct.Skeleton("Arm");
const shoulder = rig.AddBone("Shoulder");
const elbow = rig.AddBone("Elbow", shoulder, [1, 0, 0]);
const hand = rig.AddBone("Hand", elbow, [2, 0, 0]);
const error = rig.SolveIK([shoulder, elbow, hand], [1, 1, 0]);
// Follow a moving construct or a fixed target after sampling animation each frame.
const stopTracking = rig.TrackIK([shoulder, elbow, hand], [1, 1, 0], {
  iterations: 32, tolerance: 0.001
});
stopTracking(); // release the constraint
```

Create a spatial Animator on a Bone beneath a Skeleton. The editor’s Animator command opens the selected rig. Rigid children follow bones directly. For a weighted mesh, import a .blend file with Blender installed, then use **Insert animated rig** on its GLB. The importer samples the first glTF animation, reads JOINTS_0 and WEIGHTS_0, and applies CPU skinning during preview and Play. Use unique joint names. Physics and picking retain the original geometry.

## @engine/ui

Insert Canvas from **Add construct**, then double-click its Explorer name or right-click and choose **Edit canvas**. Drag controls onto the artboard or a parent. Clicking a palette entry adds it to the selected parent. Choose Canvas root for a new top-level element. Select a layer to edit its fields. Drag a selected shape's handle to resize, or drag individual vector points. Canvas changes enter scene history. Save the scene to keep them.

Open **Assets** and drag an image onto the artboard to insert it or onto an image layer to replace its source. Use the bottom grip to change artboard height. Choose **Motion** to animate the selection. Drag the divider to resize the timeline.

For a script-generated HUD use a `.tsx` entry, import UI as shown and keep the project's JSX factory setting. JSX runs through SWC and the built-in factory. The following example retains a typed canvas handle.

```tsx
import * as UI from "@engine/ui";

@Script
@Global
class HUD extends Runtime {
  override OnInit() {
    const hud = UI.Create("HUD", [
      <UI.UILayout x={24} y={24} gap={12}>
        <UI.VectorShape width={200} height={60} points={[[0,0],[1,0],[0.8,1],[0,1]]}>
          <UI.TextSpace text="Welcome" color={[255,255,255,255]} />
        </UI.VectorShape>
        <UI.Button id="play">Start</UI.Button>
      </UI.UILayout>
    ]);
    UI.OnClick(hud, "play", () => Debug.Log("Start clicked"));
  }
}
```

| Function or type | Behavior |
|---|---|
| `Create(name?, children?, width?, height?)` | Create a Construct with a CanvasData record. Defaults to Canvas, no children and 960 × 540 design units. |
| `Canvas` | TSX root factory. Accepts name, width, height and nested elements. Use create when you need the typed Construct handle. |
| `Jsx(kind, props, ...children)` | Build an element with the automatic TSX factory or directly from TypeScript. Text children become text. |
| `Find(canvas, id)` | Find the first matching Element recursively or return undefined. Direct edits appear on the next snapshot. Prefer UI.Set(canvas,id,props). |
| `OnClick(canvas, id, callback)` | Bind one button handler receiving the canvas. Returns a disposer. A registered handler overrides inline onClick. |
| `Kind`, `Component`, `Element`, `Props` | Element kind enum, callable factory, element record with kind and children, and optional properties below. `JSX.Element` and `JSX.ElementType` describe TSX expressions and valid component factories. |
| `CanvasData.width`, `height`, `children` | Logical dimensions and ordered element array. The canvas fits the viewport with preserved aspect ratio. |
| `OnChange(canvas, id, callback)` | Subscribe a control by ID. The callback receives the canvas and updated string or numeric value. Returns a cleanup function. |
| `Clear(canvas)`, `Move(canvas, id, parentId, index?)` | Remove all children or reparent a layer. Use null for root. The optional index is zero-based in the resulting list. |
| `Append(canvas, parentId, element)`, `Remove(canvas, id)`, `Set(canvas, id, patch)` | Insert under an ID or null root, remove a subtree or patch a live element. |
| `Animate(canvas, id, clip)`, `Tween(canvas, id, channel, to, seconds, easing?)` | Return an [Animator](#engineanimation). A new clip replaces the previous player for the layer. |

Each factory accepts Props. Plain TypeScript can use `UI.Create("HUD", [UI.Button({ id: "go", text: "Start" })])`. To script a saved canvas, attach a `Runtime<Construct>` with `@RequireComponent(Component.Canvas)` and use `UI.OnClick(this.Entity, "go", ...)`.

| Factory | Function |
|---|---|
| VectorShape | Register `UI.OnClick` to enable contour-based pointer input. Pass `preset` as Rectangle, Oval, Star or Ring, or supply normalized points with optional handles, one [incoming, outgoing] pair of relative XY vectors per point. Extra closed rings in contours use even-odd fill. |
| BooleanGroup | Combine visible shape children in order. Set operation to Union, Subtract or Intersect. Subtract removes subsequent shapes from the first. |
| VectorMask | Supports the same presets. Child paths that clip the parent fill. Use inverse to cut a hole. |
| SizeConstraint, AspectConstraint | Child modifiers for parent sizing. Use minSize and maxSize for limits, or width and height to specify an aspect ratio. |
| ImageMask | Standalone image at the artboard root or in a layout, or a child supplying the parent shape's UV-mapped fill. Use one per shape. |
| TextSpace | Aligned, styled text with optional runs. |
| Button | Clickable rectangle with label and optional callback. |
| UILayout | Arrange direct children in a vertical or horizontal flow with a gap. |
| ScrollableShape | Clip descendants to bounds and scroll vertically with the wheel. |
| Progress | Horizontal filled fraction over a track. |
| TextInput | Editable text and placeholder. |
| Slider | Numeric value between 0 and 1. Drag or use arrow keys. |
| Toggle, Checkbox | Numeric off (0) or on (1). |
| Dropdown | options is a list of strings. value selects the zero-based index. |
| HorizontalScroll | Clipped horizontal scrolling. |
| Divider | Horizontal line with thickness set by height. Rotate for other orientations. |

Prefer `UI.Set(canvas, id, props)` for patches. Factories and Set accept the same properties. Find returns the live record. Its mutations become visible in the next scene snapshot. Input controls dispatch `onChange(canvas, value)` after updating text or value.

- Use anchor [x,y] fractions to position a root in extra viewport space. Stretch [horizontal,vertical] consumes extra width or height. Omit both for the original centered design. Set pivot fractions, rotation in radians, scale factors, minSize, maxSize, clip, visible, locked, zIndex and opacity. UILayout uses horizontal, wrap, gap, padding [top,right,bottom,left], align, justify and child grow and shrink weights.
- Radius is clockwise from top left. Fills use byte RGBA color with optional end, angle in radians and radial. Strokes accept color, width, align, dash [length,gap], join and cap. Shadows accept offset, blur, color and inner. Blur softens the boundary. Transforms apply to the element artwork. Child clipping uses axis-aligned bounds.
- Text supports font, size, weight, textAlign, lineHeight, letterSpacing, textWrap and overflow (Visible, Clip or Ellipsis). Spans append runs of text with optional font, size and color. Choose imported TTF, OTF or WOFF2 assets via `UI.Font.Asset("Display.woff2")`. Heavy weights use a second draw. Use an imported weight-specific font for exact face selection.
- Buttons, sliders and binary controls use hoverColor, pressedColor, focusColor, disabledColor, cursor, disabled and tabIndex. A negative tabIndex skips traversal. Use Tab, Shift+Tab or the gamepad directional pad to change focus and Enter or the south button to activate.

| Property | Meaning |
|---|---|
| `id` | Unique element string within a canvas. Use stable IDs for events. |
| `x`, `y` | Top-left offsets from parent. UILayout supplies these for its direct children. |
| `width`, `height` | Design units, default 180 × 64. |
| `color` | Four RGBA **bytes**. Controls shape fill, button background, progress fill or TextSpace ink. |
| `stroke`, `strokeWidth`, `strokeAlign`, `miterLimit` | RGBA bytes, width in design units (zero disables), Inner / Center / Outer, and maximum miter ratio (default 4). Acute joins bevel past the limit. |
| `points` | Ordered normalized XY pairs. A polygon needs 3–256 points. |
| `text`, `font`, `size` | Label, UI.Font choice including Golos Text, Roboto, Google Sans, Arimo, Black Ops One and Oswald, and font size in design units. |
| `image` | Raster, .ahimage or runtime graph key. An ImageMask child takes precedence. |
| `horizontal`, `gap` | Row layout when true, column otherwise. Spacing defaults to 10. |
| `value` | Progress fraction clamped to 0–1. |
| `onClick` | Inline script handler called with the canvas. Functions stay in V8. Bind saved controls by ID. |
| `kind`, `children` | Element type and ordered descendants in a serialized record. |
| `animation` | Optional clip with UI channels. |
| `strokeMode` | Shape follows the outline. Pixels follows image alpha (threshold 128) or TextSpace glyphs. Text uses an outer stroke. Additional strokes follow the shape. |
| `blend`, `tint` | Normal and Add composite directly. Multiply, Screen, Overlay and Difference combine the artwork with a three-byte RGB tint. |
| `effect` | None, Grayscale, Sepia or Invert on the primary artwork. |
| `verticalAlign` | Top, Center or Bottom for rendered labels. Text inputs use the native single-line widget. |

Use `UI.Font` for Inter, IBM Plex Mono, Source Serif 4, Golos Text, Roboto, Google Sans, Arimo, Black Ops One, Oswald, Archivo Black, JetBrains Mono, Lora, Outfit, Merriweather, Geist and Fraunces. Keys omit spaces.

Choose `UI.Align`, `Justify`, `TextAlign`, `VerticalAlign`, `Overflow`, `Cursor`, `StrokeAlign`, `StrokeMode`, `Join`, `Cap`, `Blend` and `Effect` from the UI namespace.

## @engine/physics

### Body settings

Use **Add construct → Rigid Body** and parent visuals to the body. Old mesh bodies migrate automatically, retaining visual IDs and world transforms. **Dynamic** is a triangle surface built from active descendant meshes. It defaults to static motion. Select its primitive counterpart to inspect the collider or use `Viewport.ShowColliders = true`. The contact solver runs at 120 Hz with up to six steps per frame. Use `continuous: true` to sweep a fast body before solving. This uses a sphere, the three capsule samples or an inscribed sphere for a box against other bodies at their current poses. Corners, two crossing moving bodies, sensors and rotating geometry can still tunnel. See [angular response and joints](#angular-response-and-joints).

```ts
import * as Physics from "@engine/physics";

@Script
@Global
class Drop extends Runtime {
  override OnInit() {
    const ground = Construct.BoxCollider();
    ground.Transform = new Transform(new Vector3(0, -2, 0), undefined, new Vector3(20, 1, 20));
    const cube = Construct.Mesh("Box");
    Physics.Attach(cube, { size: [2,2,2], bounce: 0.4 });
    Physics.OnContact(cube, (other, phase) => {
      if (phase === "enter" && other === ground) cube.Name = "Landed";
    });
    Physics.Impulse(cube, [0, 3, 0]);
  }
}
```

| API or Body field | Meaning |
|---|---|
| `Triple`, `Gravity` | Numeric XYZ tuple and world acceleration, initially [0, −9.81, 0]. Use `Physics.SetGravity(v)` to validate and set all axes. Existing component edits to the live tuple remain supported. |
| `Attach(entity, options?)` | Create or configure a parent RigidBody and return the mutable body record. A mesh reads its parent's Body. Removing the last child of an automatically created body removes that body. |
| `Impulse(entity, triple)` | Instant velocity change by impulse divided by mass for dynamic bodies. |
| `OnContact(entity, callback)` | Receive (otherBody, phase, hit) on enter, stay and exit. hit.point is a world-space estimate, hit.normal faces the subscriber, hit.impulse is scalar. Exit uses the last contact. Returns a disposer. |
| `mode` | Dynamic integrates gravity and impulses. Static stays fixed. Kinematic integrates velocity without responding to forces. |
| `shape` | Box, Sphere or Capsule. Capsules use local Y and the larger horizontal diameter. |
| `layer`, `collidesWith` | Index 0–31 and unsigned bitmask. Both bodies must admit the other layer. |
| `AddForce(e,v)`, `SetVelocity(e,v)` | Sum forces for the next step or replace world velocity. Vector3 and XYZ tuples both work. |
| `size` | Full positive XYZ extents before transform scale. Sphere diameter uses the largest scaled extent. Default [1,1,1]. Built-in cube spans two units. |
| `velocity` | XYZ world units per second, initially zero. |
| `mass`, `gravity` | Positive mass and per-body gravity multiplier. Both default to 1. |
| `bounce`, `friction` | Restitution and tangential drag coefficients from 0 to 1, default 0.1 and 0.5. |
| `contour` | Compatibility option creating a Dynamic surface. Prefer Construct.Dynamic(name, options). |
| `sensor` | Trigger events without separation or velocity changes when true. |

### Angular response and joints

Set `angularVelocity` in radians per second. `lockPosition` and `lockRotation` are world X, Y, Z boolean triples. Locks filter solver velocities and impulses. The inspector exposes all three triples. A scripted transform edit can still teleport a locked body.

```ts
import * as Physics from "@engine/physics";

const axle = Construct.RigidBody("Axle", { mode: Physics.Mode.Static });
const wheel = Construct.RigidBody("Wheel", {
  shape: Physics.Shape.Sphere, lockRotation: [true, true, false],
});
const bearing = Physics.CreateJoint(axle, wheel, { type: Physics.JointType.Ball });
Physics.AddTorque(wheel, [0, 0, 2]);
Physics.ImpulseAt(wheel, [1, 0, 0], [0, 0.45, 0]);
// Call bearing.Remove() to release the wheel.
```

`Physics.SetAngularVelocity(body, vector)` changes spin immediately. Torque accumulates until the next fixed step. ImpulseAt takes a world point. Ball joints coincide two local anchors. Distance joints maintain their initial separation or a supplied nonnegative length. Both accept `anchorA`, `anchorB` and `collide` (default false). Joints belong to Play and are recreated by scripts on scene load.

Enable **Physical properties** in the Material Editor, or pass `physics: {enabled:true, friction:0.12, bounce:0.3}` to Material.Create. Values range from 0 to 1. The body material or first active visual with a material supplies this override. Primitive bodies use direct children. Dynamic surfaces also search nested visuals. Disabled materials keep body values. Contacts use geometric mean friction and maximum restitution. Terrain response uses the sampled triangle slope. Dynamic surfaces use transformed mesh triangles, including through groups, and stop at nested bodies. Surface pairs use discrete edge intersections and approximate inertia from the mesh bounds. Thin, fast-moving or already fully interpenetrating surfaces can still miss a contact. Use primitive continuous bodies for fast projectiles.

Use `Physics.Mode`, `Shape`, `JointType` and `Phase` for settings and contact comparisons.

### Casts and overlaps

Import `* as Physics` from `@engine/physics`. The old Scene.Raycast and Scene.Shapecast have been removed.

| Physics method | Contract |
|---|---|
| `Raycast(origin,direction,options?)` | Nearest PhysicsRaycastHit or null. |
| `RaycastAll(origin,direction,options?)` | Array of ray hits ordered by distance. |
| `Shapecast(origin,direction,shape,options?)` | PhysicsCastHit array ordered by distance. Supply a radius, {radius} or {halfExtents} for an axis-aligned box. |
| `OverlapSphere(position,radius,options?)`, `OverlapBox(center,halfExtents,options?)` | Array of overlapping constructs. Box half extents are a Vector3. |

Use Physics.RaycastAny, Physics.OverlapsSphere or Physics.OverlapsBox for booleans. Scene aliases remain for one release. `Queryable = false` excludes a construct from searches and casts. Scene.Entities and Children are snapshots of live references, safe to iterate during removal. Check IsAlive on retained references. Query accepts layer for the construct Layer. Physics accepts layer or layerMask for the body's collision layer (otherwise the construct Layer), and root for descendant scope. Casts return the body for parented visuals.

Hit fields are Entity, Position, Normal and Distance. Options include maxDistance in world units, ignore (one construct or an array), filter (predicate) and includeSensors. Direction is normalized. A body overrides the visual surface unless its contour flag is set. Contours test triangles against a sphere or box. With two contours one side uses its primitive collider. Terrain queries use the height grid. GPU vertex effects are visual.

## @engine/geometry

`Primitive.Cube`, `Torus`, `Cylinder`, `Sphere` and `Plane` map to lowercase built-in keys. Mesh attributes are read-only views. Use methods to keep dirty flags and native GPU transfers synchronized.

| Mesh member | Behavior |
|---|---|
| `Mesh.CreatePrimitive(primitive)` | New editable copy of built-in geometry. |
| `Mesh.LoadFromPath(path)` | New editable copy of a catalog OBJ, glTF or GLB. Use a relative key or scene/ prefix. |
| `Kind`, `Primitive` | Source key and built-in identity. Imported geometry has null Primitive. |
| `Vertices`, `Normals`, `Colors`, `UVs` | Positions, normals, RGB values and texture-coordinate pairs by vertex index. |
| `Indices`, `VertexCount`, `TriangleCount` | Indexed triangle list, vertex count and number of triangles. |
| `GetVertex(index)`, `SetVertex(index, vertex)` | Read or replace a position with a finite Vector3. |
| `SetVertexPosition(index, x, y, z)` | Update a position without constructing a new Vector3. |
| `AddVertex(vertex, normal?, color?)` | Append a vertex and return its index. |
| `RemoveVertex(index)` | Remove a vertex and affected triangles, renumber remaining indices. |
| `SetIndex(index, vertexIndex)` | Replace a reference in the index list. |
| `AddTriangle(a, b, c)` | Append three existing vertex indices. |
| `Clear()` | Empty vertex attributes and triangles before rebuilding. |
| `RecalculateNormals()` | Recompute smooth normals from the current triangles. |

For example, edit a plane inside OnInit before assigning the mesh.

```ts
import * as Geometry from "@engine/geometry";

const mesh = Geometry.Mesh.CreatePrimitive(Geometry.Primitive.Plane);
const p = mesh.GetVertex(0);
mesh.SetVertexPosition(0, p.X, p.Y + 0.1, p.Z);
mesh.RecalculateNormals();
Construct.Mesh("Slope", mesh);
```

Mesh.SetVertices takes a Float32Array with exactly three floats per existing vertex. Call RecalculateNormals after changing the surface. Bounds returns local min and max vectors or null for an empty mesh. Tangents computes UV-aligned local directions on demand. SetSubmeshes([{start,count,material}]) selects triangle-aligned index ranges with optional material overrides. Use [] for the whole mesh. Submeshes keep the original index layout and bypass displacement subdivision.

## @engine/nodeImage

Right-click Asset Manager and choose **New Node Image**. Right-click a PNG, JPEG or graph for **Open in node editor**. Raster sources open in a new graph and remain intact. Add nodes, drag or click between sockets, drag connected inputs to disconnect or rewire, hold P for per-node snapshots, and choose **Set output** on the desired result. Drag the grid to pan and wheel to zoom. Save the .ahimage, then drop it on a mesh to create a material. Use it in any material map or an ImageMask.

```ts
import { Graph, Kind } from "@engine/nodeImage";

@Script
@RequireComponent(Component.Mesh)
class Tide extends Runtime<MeshConstruct> {
  override OnInit() {
    const g = new Graph(128);
    const a = g.Noise({ scale: 7, speed: 0.3 });
    const b = g.Add(Kind.Wave, { scale: 5, speed: 0.2 });
    const blend = g.Add(Kind.Mix, { value: 0.35 });
    const ramp = g.Add(Kind.Ramp, { color: [0, 0.05, 0.2, 1], end: [0.2, 1, 0.8, 1] });
    g.Connect(a, blend, "A").Connect(b, blend, "B").Connect(blend, ramp);
    g.SetOutput(ramp);
    this.Entity.Texture = g.Publish("tide");
  }
}
```

| Member | Meaning |
|---|---|
| `new Graph(size?)`, `size` | Square output edge in pixels, default 256, range 1–2048. |
| `nodes`, `output` | Node list and selected output ID. Maximum 128 nodes. |
| `Add(kind, options?)` | Append a node and return its numeric ID. Helpers such as `g.Noise({scale:4})` cover every kind. Use `g.Sum()` for the Add node. |
| `SetOutput(id)` | Set the output explicitly and return this graph. The initial output is −1. Pass a node to Publish or call SetOutput first. |
| `Connect(from, to, port?)` | Connect by socket name (for example `g.Connect(source, mix, "B")`) or zero-based index, default 0. Rejects cycles and invalid sockets. Returns this graph. |
| `Publish(name, output?)` | Snapshot into a runtime key. Reuse the name to update that texture. Runtime graphs do not write files. |
| `Kind`, `Node.id`, `Node.kind`, `Node.inputs` | Kind enum, unique ID, operation and three source IDs or nulls. |
| `Options.position`, `value`, `scale`, `speed` | Editor XY position, numeric parameter (0.5), frequency or UV scale (6) and phase units per second (0). |
| `Options.color`, `end`, `image` | RGBA start or constant color, RGBA ramp endpoint and relative PNG/JPEG path. RGBA is four floats from 0 to 1. |

The editor and scripting API share the following node types. Every socket carries four channels. Unconnected first input defaults to normalized UV, second and third to value except Transform offsets, which default to zero. Scalar sockets use red. Outputs clamp to bytes at the end. Animated material maps use GPU evaluation and GPU mip generation at up to 30 Hz. A material shares one graph between matching slots. Updates rotate through visible maps with a limit of 16 graphs or 4,194,304 source pixels per tick. HUD images use CPU evaluation. After the initial frame a bounded worker updates animated graph images while the canvas displays the last complete frame. Start with 128 or 256 pixels for animated graphs.

| Kind | Inputs and operation |
|---|---|
| TileNoise | Seamless noise across UV boundaries. Scale rounds to a positive integer period. |
| HeightNormal | Wraparound central differences on the red channel. Value controls the tangent-space normal strength. |
| ErodeAlpha, DilateAlpha | Minimum or maximum neighborhood alpha, keeping center RGB. Value sets the sample spacing in pixels. |
| Over, Screen, Overlay | Straight-alpha A over B, screen or overlay. Screen and overlay retain A's alpha. |
| UV, Time | Source coordinates and elapsed animation time. Time uses speed or 1. |
| Color, Value | Constant RGBA and scalar plus animated phase. |
| Image | Sample a repeating raster at UV with horizontal phase. |
| Noise, Cells | Smoothed lattice noise and distance to nearest jittered cell center. |
| Checker, Rings, Gradient, Wave | Alternating tiles, radial repeat, horizontal ramp and sinusoidal bands. Wave value controls Y contribution. |
| Circle, Square | Centered binary masks. Value sets radius or half-width. |
| Transform | UV, X offset, Y offset. Scale and rotate around center by value radians, add phase on X. |
| Mix, Ramp | Interpolate A to B by Factor, or map input red between color and end. |
| Add, Subtract, Multiply, Divide | RGB arithmetic on A and B. Near-zero divisors yield zero. |
| Min, Max, Power | Channel minima, maxima and nonnegative A raised to B. |
| Sine, Abs, Invert | Scaled animated sine remapped to 0–1, absolute value and one minus RGB. |
| Contrast, Brightness | Multiply around mid-gray or add value. |
| Threshold, Grayscale | Binary luminance cutoff at value or luminance replicated to RGB. |
| Red, Green, Blue, Alpha | Extract a channel as gray. |
| Combine, Opacity, Clamp | Assemble three scalar RGB inputs, replace A's alpha with B's red, or limit all channels to 0–1. |
| Simplex, Perlin, Voronoi | 2D gradient noise on a simplex or square lattice. Voronoi matches Cells. |
| FBM, Turbulence, RidgedNoise, CurlNoise | Six octave fractal, absolute and ridged fields, or a two-channel velocity field centered on 0.5. Feed CurlNoise to Flow's Vector. |
| Polar, Twirl, Kaleidoscope | Centered angle/radius, rotation inside radius value by scale, or mirrored wedges with scale repetitions. |
| Mirror, Repeat | Tile UV by scale with alternating reflection or wrap. |
| Distort, Flow | UV plus (Vector.rg − 0.5) times Factor. Flow adds the animated phase to Factor. |
| Fraction, Floor, Ceil, Round, SquareRoot, Log, Exp | Per RGB channel. SquareRoot clamps negative input to zero. Log uses a positive floor of 0.000001. |
| Modulo, Compare | Positive remainder by absolute B, or 1 where A ≥ B, per RGB channel. |
| HSV, HueShift, Saturation | Interpret RGB as HSV and convert to RGB, rotate hue by value in turns plus phase, or scale chroma by value. |
| Levels, Remap | Low and High scalar inputs default to 0 and 1. Levels normalizes from that range and applies exponent value. Remap maps 0–1 to that range. |
| Curves, Posterize | Quadratic curve with endpoints 0 and 1 and midpoint control value, or scale discrete levels per channel. |
| Blur, GaussianBlur, Sharpen, EdgeDetect, Dilate, Erode | Box average, weighted average, unsharp mask, absolute high-pass, max or min over a wrapping 3×3 neighborhood. Value sets integer texel spacing, minimum 1. Up to three successive filters. |
| Bricks, Hexagon, Tiles, Stripes, Weave | Scale sets pattern frequency. Value sets gap width or stripe duty cycle. |
| Sample, Switch | Evaluate Input at wrapped UV or choose A/B using Factor ≥ 0.5 for B. |
| Swizzle | Set channels to four letters from rgba, for example gbra. Defaults to bgra. Red, Green, Blue and Alpha already provide split outputs. |

All nodes accept numeric `gain` and `bias`. Use `offset: [u,v]` on coordinate-based generators. FBM, Turbulence and RidgedNoise accept 1–10 `octaves` and `persistence`. Use `jitter` for Cells and Voronoi, `feather` for Circle and Square, and `stagger` for Bricks. Persistence, jitter and feather range from 0 to 1.

Use `NodeImage.Port` for named inputs. OffsetX and OffsetY map to the spaced socket names. The Add generator shortcut is `Graph.Sum()` because `Graph.Add(kind, options)` creates any node.

## @engine/material

### Project shader overrides

**File → Project shaders** opens the project-wide WGSL editor. Choose a part to inspect its built-in source or edit its override. Validate checks the assembled programs and required entry points. Save checks for conflicts with external edits and writes `out/assets/Core/<part>.wgsl`. Disable retains the source and marks it inactive with `<part>.disabled`. Load built-in replaces only the draft until you save. Restart after changing a shader. If an incompatible resource layout prevents startup, run `cargo run -- --builtin-shaders` and disable or correct the override. The Sky menu changes the static sky flag immediately.

The available parts are common, fullscreen, mesh, overlay, grass, water, particles, post, resolve, screen, graph and mip. Common and fullscreen are shared source fragments. Graph and mip apply to animated Node Images. Screen supplies the wrapper for script post effects.

In a material WGSL asset, add up to 16 unique declarations. Each line names one `mat.uniforms` slot in declaration order and gives one to four finite defaults. Omitted components start at zero. Place declarations after a required header such as `// @surface`. Change the values in Material Editor and save the material. For shaders without declarations, add slot names directly in the editor.

```wgsl
// @property Gain 1.0
// @property Tint 1 0.75 0.5 1
fn shade(color:vec3f, world:vec3f, normal:vec3f, uv:vec2f, time:f32)->vec3f {
    return color * mat.uniforms[0].x * mat.uniforms[1].rgb;
}
```

`Material.Load(path)` creates a runtime copy. Assign its key to a mesh. Read the X component with GetFloat or a four-number copy with GetVector. Both accept a name or index.

```ts
const glass = Material.Load("Daylight/Glass.mat");
const strength = Material.GetFloat(glass, "Reflection");
Material.SetFloat(glass, "Reflection", strength * 0.8);
Construct.Mesh("Lens").Material = glass;
```

### Material record

`surface` selects Standard, Grass, Water or Cloud. Grass and Water can also be painted on terrain. `shader` is a WGSL hook asset with `shade(color, world, normal, uv, time)` returning RGB. `roughness` and `metalness` control the base surface response, `displacement` scales vertex offsets, `tiling` repeats UVs and `motion` controls procedural movement. `maps` accepts the nine keys below.

| Map | Meaning |
|---|---|
| ColorMap, AlbedoMap | Two sRGB layers multiplied with vertex color and tint. |
| NormalMap | Tangent-space normal, neutral near [128,128,255]. |
| RoughnessMap, MetalnessMap | Red channel scales roughness or replaces metalness. |
| AOMap | Red channel attenuates ambient light. |
| OpacityMap | Red channel times `opacity` (0–1, default 1). Standard surfaces use dithered coverage in main, mirror and shadow passes. Projected decals use blending. |
| EmissiveMap | sRGB image times linear RGB `emissive` (default white) times `intensity` (default 0). Without an image the tint alone emits light. |
| DisplacementMap | Red channel offsets vertices. Static source meshes refine at UV midpoints until edges span at most two texels or another full subdivision would exceed 131,072 triangles. Dynamic vertex edits retain their topology. |

Use `Material.MapSlot`, `Material.Filter` and `Material.Surface`. The built-in displacement pass shares direction and sampled UV at coincident positions, retaining the original shading normals and UVs. Custom WGSL vertex deformation controls its own seams.

### Runtime materials

`Material.Create(options)` returns a unique key for `mesh.Material`. Options use the material asset fields above plus optional `name` and `names` (an ordered array of up to 16 unique uniform names). Maps can use runtime graph keys.

```ts
const key = Material.Create({
  names: ["tint", "gain"],
  source: `fn shade(color:vec3f, world:vec3f, normal:vec3f, uv:vec2f, time:f32)->vec3f {
    return color * mat.uniforms[0].rgb * mat.uniforms[1].x;
  }`
});
Material.SetColor(key, "tint", [0.8, 0.1, 0.2]);
Material.SetFloat(key, "gain", 1.5);
Construct.Mesh("Ruby").Material = key;
```

SetFloat, SetVector and SetColor take a runtime key, slot name or 0–15 index and value. Each aligned vec4f slot defaults to zero. RGB colors get alpha 1. Other shorter values are padded with zeros. SetTexture(key, mapSlot, pathOrNull) replaces or clears one of the nine maps. Numeric updates write the GPU parameter buffer. Map and shader changes rebuild bindings. The setters also work on Shader.Publish keys with numeric slots. Detach first, then call Material.Dispose(key).

## @engine/shader

Click a WGSL tile to open the file in VS Code. Drag it to a material to assign it.

### Shader authoring

Use a .wgsl file or inline source in a material. Open Material Editor with Ctrl+3. In the inline editor, Check reports WGSL diagnostics. Apply to preview validates the draft and selects it in place of a shader file. Save material commits it. Cancel leaves the currently applied source alone.

A first line of `// @surface` selects the extended mesh hook `fn material_surface(color:vec3f,v:Varyings,n:vec3f,eye:vec3f,t:f32)->vec3f`. The inputs include original local position (v.local), world position (v.world), UV (v.uv), instance index (v.object_id), mapped world normal, direction to the viewer and time. Read the instance through `instances[v.object_id]`. Return linear color before emission, fog and postprocessing.

The default contract uses the existing material pipeline. A first line of `// @deform` adds a world-position hook for the main, mirror and shadow passes.

```ts
import * as Shader from "@engine/shader";

@Script
@Global
class Ripple extends Runtime {
  override OnInit() {
    const surface = Construct.Mesh("Ripple");
    surface.Material = Shader.Publish("pulse", `// @deform
fn deform(p:vec3f,n:vec3f,uv:vec2f,t:f32)->vec3f {
    return p + n * (0.08 * sin(p.x * 6.0 + t));
}
fn shade(c:vec3f,p:vec3f,n:vec3f,uv:vec2f,t:f32)->vec3f {
    return c * vec3f(0.6,0.9,1.0);
}`);
  }
}
```

Publishing the same name replaces its source. Unassign the shader from all meshes and submeshes before calling Shader.Dispose(key). The renderer validates WGSL with Naga and checks pipeline creation with wgpu. Errors appear in Asset Manager. A Standard material can supply a complete WGSL render module with `// @module` on the first line. Provide vs_main and fs_main. Optional vs_shadow and a paired vs_mirror and fs_mirror override the built-in auxiliary passes. Use [the mesh contract](engine/shaders/mesh.wgsl) and [frame layout](engine/shaders/common.wgsl) for vertex locations, bind groups and instance storage. Output linear HDR RGBA with selection in alpha. The module runs in the engine's existing passes and cannot allocate custom bindings or schedule compute jobs.

### Scripted post-processing

One optional fullscreen shader runs after the 3D viewport has been composited, including materials, particles, sky, anti-aliasing, bloom and color grading. UI and the editor remain sharp. The game script owns the effect.

LoadSource reads a UTF-8 .wgsl file relative to assets (or scene/ for local assets) during Play. SetPostProcess also accepts inline WGSL. The optional four finite numbers default to zeros. Call it again with the same source to update parameters without recompiling. A new source replaces the current effect. Pass null to remove it. Stop or a scene switch clears the effect. A compilation failure is logged and leaves the previous successful shader active.

```wgsl
fn postProcess(uv: vec2f, size: vec2f, time: f32, params: vec4f) -> vec3f {
    return 1.0 - screenSample(uv);
}
```

UV coordinates run from 0 to 1 from the top left. Size is the viewport in physical pixels, time is renderer time in seconds and the output is linear RGB. Use screenSample(uv) for bilinear sampling or screenLoad(vec2i(x, y)) for exact texels. Both clamp at the edges.

## Terrain and rendering

Construct.Terrain(name?,size?,resolution?) defaults to a 32-unit square with 64 cells per side. Resolution accepts integers from 8 to 512. The editor can resample it later. The dyntopo flag simplifies planar patches on Standard terrain while keeping the heightfield for sculpting and physics. On its Terrain record, use local X and Z in the closed interval [−size/2, size/2]. HeightAt(x,z) interpolates the supporting triangle, SetHeight(x,z,height) updates the nearest vertex, and SetHeights(float32Array) replaces all (resolution + 1)² row-major heights. Physics.Raycast uses the same triangles in world space. PaintAt(x,z,slot) reads a normalized material weight. SetPaint(x,z,slot,strength=1) blends toward that slot at one of 256 × 256 samples. Slot zero is the residual base. Slots 1–32 address the materials array. The serialized weights array stores one run stream per layer, each integer equal to length × 256 + byte weight. Legacy 64 × 64 paint is resampled on load. The optional mixer record stores local material copies by zero-based materials index. Painted grass uses a continuous weight mask. Water covers cells with at least half the weight at the center. The legacy grass array (resolution²), water flag and local level still load for existing scenes. Use positive scale and yaw rotation. Physics samples the supporting triangle below the body's center. Legacy water volumes apply buoyancy and drag using estimated shape volume. Legacy grass flags slow bodies. Painted surface materials alone provide visual effects.

Scene lighting fields aa (Off, FXAA, SMAA, MSAA), occlusion and streaming control presentation. MSAA uses four samples and a depth resolve. SMAA uses a single-pass morphological edge search with analytical weights. The conservative occlusion test uses up to 32 solid default cubes in perspective views and only rejects unmaterialed objects fully behind them in the opaque pass. Streaming manages GPU residency for meshes and materials. Editor CPU mesh sources remain available for picking. A material's filter can be Nearest, Bilinear or Trilinear. Static maps and animated material graphs both use mip chains.

### Lighting record

| Keys | Meaning in listed order |
|---|---|
| sun, sunlight, sky, haze | Sun direction and three RGB colors for direct light, sky and haze. |
| intensity, indirect, shadow, shadow_range | Direct and indirect strength, shadow weight and coverage. |
| ao, bloom, threshold | Ambient occlusion, glow strength and glow cutoff. |
| fog, haze_height, haze_base, haze_start | Fog density, vertical falloff, base altitude and clear distance. |
| exposure, saturation, contrast, warmth | Exposure multiplier, color intensity, contrast and temperature bias. |
| stylize, clouds, wind | Shading stylization, sky cloud coverage and wind speed. |
| water_absorption, reflections, waves, caustics, foam | Water attenuation, reflection strength, waves, underwater light patterns and edge foam. |
| grass_render_distance, grass_blend, grass_variation | LOD multiplier (0.1–8), ground color strength (0–1) and brightness variation (0–1). |
| grass_density, grass_height, flowers | Scatter density, blade height and flower fraction. |

## Particle systems

Named choices live on `ParticleSystem.Preset`, `EmissionShape`, `EmissionMode` and `BlendMode`.

Add **ParticleSystem** from the Explorer or use the global factory below. Both paths use the same scene data and `Component.ParticleSystem` ("particles"). The editor inspector has a live clock above the modules. Drag Seek to pause at a time, double-click a curve to add a key, drag a key to edit it or right-click for a numeric value and removal. The heading context menu also applies presets.

```ts
const mist = Construct.ParticleSystem("Steam", {
  Preset: ParticleSystem.Preset.Smoke, Seed: 17, Rate: 120, Lifetime: [1.5, 3],
  SizeOverLifetime: {curve: [[0, 0.1], [0.6, 1], [1, 1.4]]},
  Bursts: [{time: 0.5, count: 32, cycles: 3, interval: 1}],
  ColorOverLifetime: [Color.FromHex("#93a8ce"), [0.5, 0.7, 1, 0]],
});
const off = mist.OnFinished(system => console.log(system.Name));
mist.Stop(false); // keep existing particles until their lifetime expires
```

`new ParticleSystem(name?, options?)` and the factory return a Construct. Options override Fire, Smoke, Sparks, Magic or Rain presets. Assign settings directly. Play resumes a pause or restarts a stopped emitter. Pause holds Time in seconds. Restart resets Time and the seed sequence. Stop() clears immediately. Stop(false) drains. IsPlaying reports active emission. OnFinished returns an unsubscribe function and fires once per finish, including an explicit clear. Drained emitters dispatch after all clocks advance. Scene.Switch clears callbacks even on persistent emitters. Duration zero emits continuously while Rate is positive. Finite duration stops emission and drains.

| Module | Settings |
|---|---|
| Emission | EmissionMode is FixedEmission (origin), VolumeEmission or SurfaceEmission. EmissionShape is Point, Sphere, Hemisphere, Box, Cone, Circle or Mesh. ShapeRadius, ShapeSize, ShapeAngle (degrees), EmissionMesh (primitive or imported asset), Rate per second, Duration, BurstCount at start, Bursts (up to 16 entries), Prewarm, MaxParticles (1–250000), Seed (u32), Randomness (0–1) |
| Initial | Lifetime (positive seconds up to 3600), ParticleSize (diameter), StartSpeed, StartRotation (radians), Spread (degrees), InheritVelocity, Opacity |
| Motion | Gravity, Acceleration, OrbitalVelocity (radians/s) accept Vec3. Drag, Turbulence and Swirling are numbers. Attractors and Repulsors together support 16 world-space fields with position, strength and falloff. |
| Appearance | Texture, BlendMode (Alpha, Add, Multiply), ColorOverLifetime (1–32 evenly spaced Color or normalized RGBA stops), SizeOverLifetime, SpeedOverLifetime and OpacityOverLifetime factors, RotationOverLifetime offset |
| Erosion | ErosionStrength, ErosionMap, ErosionEdgeWidth, ErosionEdgeColor, ErosionScroll XY, ErosionSoftness |
| Warp | WarpingAmount, WarpingScale, WarpingSpeed, WarpingMap, WarpingAxis XY |

Initial values and lifetime factors/offsets accept a number, [minimum, maximum] or {curve: [[t, value], ...]} with 2–64 strictly increasing t values in [0,1]. Start curves use normalized emission phase, repeating over the maximum lifetime for unbounded emitters. Lifetime curves use normalized age. Texture, ErosionMap and WarpingMap accept image paths, .ahimage paths or NodeImage graph keys from Publish. Null uses a soft disc or procedural noise.

## @engine/audio

Import WAV, MP3, Vorbis OGG or FLAC audio. Play accepts an AudioSource construct or an asset key and returns the emitter. Stop ends playback. SetVolume sets gain from 0 to 4, SetPitch sets playback rate from 0.05 to 4. Spatial mode attenuates relative to the active camera or the origin. Listen on the construct for play, pause, resume, stop and ended. Remove transient sources after use. Disabling a branch releases its voices and re-enabling restarts playing clips.

Use `Audio.Fade(emitter, volume, seconds)`, `SetPosition(emitter, xyz)`, `SetMasterVolume`, `SetBusVolume` and `GetBusVolume` to mix named buses.

## @engine/builtin/input

**Input.** Use a namespace import for live values such as Input.Pointer. Register `Input.OnEvent(event => …)` for ordered SDL events during Play. The return value unsubscribes. Input covers the whole window, including UI. Poll these values in OnUpdate.

| API | Meaning |
|---|---|
| `Bind(action, ...controls)` | Replace a group of alternative digital controls. Pass no controls to clear the group. |
| `IsDown`, `WasPressed`, `WasReleased` | Held state or per-frame edges for a control or action. Examples include Key.W, Key.Space and Mouse.Left. |
| `Pointer`, `Delta`, `Scroll`, `Text` | Window coordinates, accumulated relative motion, wheel movement and entered text. |
| `Gamepads`, `Axis(code, deadZone?)` | Connected prefixes such as Pad.7. Append .South for a button or .LeftX for a stick axis. Values range from −1 to 1 with a default dead zone of 0.12. |
| `Touches` | Active fingers with unique code, normalized x/y and pressure. Cancellation ends a touch. |

Focus loss releases held controls and clears axes and touches. Disconnecting a controller releases its controls. Use the Event union in the declarations for individual event fields.

Use `Input.EventKind` to narrow events. `Rebind(action, ...controls)` persists a replacement binding. `BindAxis(name, negative, positive)` combines buttons or actions. `SetCursor(locked, visible?)` sets cursor state. `Rumble(id, low, high, durationMs)` takes strengths from zero to one and up to 60 seconds.

## @engine/builtin/scheduler

**Scheduler.** Time is measured in scene seconds. `Defer(fn)` queues the next scheduler pass. `Delay(seconds, fn)` runs once and `Every(seconds, fn)` repeats at most once per update. Each returns a cancellation function. Use `await Schedule.Sleep(0.5)` inside an async function to resume after half a second, or `await Schedule.Await(() => Input.IsDown("jump"))` to wait for a predicate. Each operation accepts a final `{owner}` option. Removal or scene unload cancels work and rejects pending Sleep and Await promises. Hooks default to their attached entity.

### Scene services

```ts
import * as Schedule from "@engine/builtin/scheduler";
import * as Input from "@engine/builtin/input";
import * as Compression from "@engine/builtin/compression";

@Script
@Global
class Example extends Runtime {
  override OnInit() {
    Input.Bind("jump", "Key.Space", "Mouse.Left");
    const trigger = Construct.BoxCollider();
    trigger.Body!.sensor = true;
    const cancel = Schedule.Delay(10, () => trigger.Remove());
    trigger.OnRemoval(cancel);
    trigger.OnCollision((other, phase) => {
      if (phase === "enter") trigger.Remove();
    });
    const data = Compression.Compress(new Uint8Array(512));
    const restored = Compression.Decompress(data, 512);
  }
}
```

## @engine/builtin/compression

**Compression.** Compress and Decompress operate on Uint8Array. The engine uses run-length packets of 1–128 bytes. The header's high bit selects repeated versus literal bytes and the low seven bits encode the length minus one. Repeated data shrinks, while random data may expand. Decompress rejects truncated packets and checks the output byte limit before allocation. The default limit is 64 MiB.

## @engine/builtin/debug

Use the global `Debug` object for assignments such as `Debug.HookErrorPolicy = HookPolicy.Log`. TypeScript namespace imports are read-only. In Play the Console evaluates JavaScript. For example, `Scene.Entities.map(e => [e.Id, e.Name])` inspects the current hierarchy IDs.

| Export | Meaning |
|---|---|
| `Console.Oneln(...values)`, `console.log(...values)` | Write a timestamped message. Prefix with Warning: or Error: for severity. |
| `Console.Getln()` | Read the current or next submitted line, or an empty string. |
| `EnableRuntimeDebug` | Toggle availability of profiler and viewport debug tools. |
| `Viewport.ShowWireframe`, `Viewport.ShowNormals`, `Viewport.ShowColliders` | Toggle wire overlay, normal-color shading and collision bounds. |

Debug.Log, Debug.Warn and Debug.Error write entries with explicit severity. Debug.Now() returns monotonic milliseconds with sub-millisecond precision. Debug.BeginSpan(name) and EndSpan() use that clock. Counter sets a named value, Sample aggregates count, total, min, max and mean, Assert throws on failure, and Snapshot returns a copy of the statistics with uptime and entity count. The debug import retains Console and Viewport.

Debug.DrawLine(a,b,color?,seconds?), DrawRay(origin,delta,...) and DrawBox(center,fullSize,...) draw over the viewport.

Use `HookPolicy.Disable`, `HookPolicy.Log` or `HookPolicy.Pause` for the exception policy.

## @engine/storage

Use `Get(key, fallback?)`, `Set(key, value)` and `Remove(key)` for JSON values in the local user store (8 MiB). Automation uses a separate store. See [Scene.Data](#project-data-and-operating-system) for project and scene scope.

## @engine/os

### Window and time

`OS.GetWindowInfo()` reports logical width and height, pixelDensity, focused, minimized, maximized and fullscreen. `OS.SetWindowSize(width, height)` requests integer sizes from 720 × 480 to 7680 × 4320. `OS.SetFullscreen(boolean)` changes the SDL window. Requests apply after a frame and Stop restores the previous window settings. GetInfo also reports family, pointerBits, debug and engineVersion.

`OS.MonotonicTime()` measures elapsed seconds in this runtime. `OS.DateTime(unixSeconds?, utc = false)` returns year, month (1–12), day, weekday (Sunday is 0), hour, minute, second and offsetMinutes east of UTC.

```ts
import * as Fun from "@engine/ILoveFunStuff";
const position = Fun.Spirograph(0.25, 5, 0.4);
const offsets = Fun.Confetti(0.6, 32, 42);
const title = Fun.Scramble("Launch", 0.5, 7);
```

Spirograph takes turns, lobes and depth and returns a Vector3 in the XY plane. Confetti returns up to 4096 ballistic offsets at a given time in seconds. Use the same seed across frames. Scramble reveals text from left to right with progress from 0 to 1 and varies the remaining characters by frame.

`OS` is available globally and from `@engine/os`. `OS.GetInfo()` returns platform, architecture and available logical processor count. `OS.UnixTime()` returns seconds since the Unix epoch. `OS.SetWindowTitle(text)` and `OS.CopyText(text)` queue title and clipboard writes for the next host frame. The last request of each kind wins. Stop restores the editor title. The module has no shell, arbitrary file access or clipboard reader.

## Editor files and command records

Scene JSON lives at `out/scenes/Name/Name.ahscene` with siblings in `assets/`. Scene strings use letters, numbers, spaces, underscores or hyphens, up to 96 UTF-8 bytes. Global paths resolve under `out/assets`. Prefix local keys with `scene/`. Use the same keys in scripts, maps and agent operations. Save As copies scene-only files into a new scene folder.

| Scene field | Meaning |
|---|---|
| `entities`, `lighting` | Ordered construct records and scene lighting settings. |
| `id`, `name`, `enabled` | Identity, display label and own activation flag. |
| `mesh_kind`, `mesh_primitive` | Primitive key or asset-prefixed key and optional built-in primitive name. Runtime vertex edits are transient. |
| `transform.position`, `rotation`, `scale` | World triples. |
| `appearance.tint`, `material` | RGB and optional .mat key. |
| `is_camera`, `camera` | Camera marker plus fov, mode, active, frozen and sampled position and rotation. |
| `components.folder`, `components.properties` | Organizational folder and typed scalar annotations. Folder transforms are omitted on disk. Existing tag and tags values migrate to boolean properties of the same name. Explicit properties take precedence. |
| `components.input_binding`, `audio`, `terrain` | Action binding, audio source and terrain records. |
| `components.parent`, `group`, `body`, `canvas` | Parent ID or null, group flag, Body and CanvasData. |
| `components.layer`, `queryable`, `persistent` | Layer index, search and physics query participation, and retention on scene switch. |
| `components.particles`, `light`, `instances` | Particle system settings, a light record or an array of world transforms. |
| `components.decal`, `projection`, `curve`, `billboard` | Projector flag and box settings, cubic curve data and billboard canvas flag. |
| `scripts`, `properties` | Per-entity list of script name and properties. Each property has name, property_type and value. |
| `components.animation`, `skeleton`, `bone` | Optional clip and two boolean rig markers. Canvas elements carry their own animation. |

See the [command and field reference](AGENTS/engine/automation.md) for all operations and a runnable replay.

## @engine/web

Import the client from a Play script. The console name is `Web`. Use a WebSocket endpoint on your web server. A browser page can subscribe to that same endpoint and the server can relay messages between clients. A static page by itself cannot accept socket connections.

```ts
import * as Web from "@engine/web";

@Script @Global
class LivePanel extends Runtime {
  OnInit() {
    const link = new Web.Socket("wss://example.org/live");
    link.OnOpen(() => link.Send(JSON.stringify({scene: Scene.Name})));
    link.OnMessage(data => Scene.Emit("panel:message", data));
    link.OnError(error => Debug.Error(error.message));
    link.OnClose((code, reason) => Debug.Log(code, reason));
  }
}
```

Socket state progresses through Connecting, Open, Closing and Closed. Send accepts a string or Uint8Array while open. Each callback registration returns an unsubscribe function. Close accepts 1000 or a code from 3000 through 4999 and an optional UTF-8 reason up to 123 bytes.

`Web.Request(url, {method: Web.Method.GET, responseType: Web.ResponseType.Json})` returns a promise for an object with status, ok, headers and data. Text is the default. Bytes returns Uint8Array. Supply string headers and an optional string body. HTTP error statuses resolve with ok set to false. Transport or decoding errors reject with WebError. OpenURL opens an HTTP or HTTPS address in the system browser.

Network workers run outside V8. The runtime delivers results on updates. Each Play session supports 16 concurrent jobs and a 1 MiB body or message limit. The outgoing socket queue holds eight messages. Scene changes cancel jobs unless the initiating construct persists. Start network operations inside Play callbacks.

## Event routing

On and Once accept an optional third argument with a numeric priority and a filter. Higher priorities run first. A filtered Once listener waits for its first matching payload. Call the returned unsubscribe function to detach. Handlers receive the payload and original source.

```ts
Scene.Once<number>("score", (points, source) => Debug.Log(points), {
  priority: 5, filter: points => points >= 100
});
player.Bubble("score", 120);
Scene.Broadcast("reset", undefined, {layer: 2});
```

Emit stays local. Bubble visits the sender, its parent chain and Scene. Broadcast visits the sender then matching queryable descendants. ListenerCount returns the current subscription count on the receiver. Scene emits `scene:ready` with the scene name after initialization, `frame:begin` and `frame:end` with scaled delta seconds, and `construct:removed` with the detached construct. Physics bodies emit `contact` with other, phase and info.
