type EnumValues<T extends string> = { readonly [K in T]: K };
declare const LightKind: EnumValues<LightSettings["kind"]>;
declare const HookPolicy: {
  readonly Log: "log";
  readonly Disable: "disable";
  readonly Pause: "pause";
};
type Vec3 = Vector3 | [number, number, number];
type ContactPhase = "enter" | "stay" | "exit";
interface ContactHit {
  point: Vector3;
  normal: Vector3;
  impulse: number;
}
type ContactCallback = (
  other: Construct,
  phase: ContactPhase,
  hit: ContactHit,
) => void;
declare const Viewport: typeof Debug.Viewport;
interface EventChannels {
  "frame:begin":number;
  "frame:end":number;
  "scene:ready":string;
  "construct:removed":Construct;
  contact:{other:Construct;phase:ContactPhase;info:ContactHit};
}
declare const Component: {
  readonly Skeleton: "skeleton";
  readonly Animator: "animator";
  readonly Bone: "bone";
  readonly ParticleSystem: "particles";
  readonly Light: "light";
  readonly RigidBody: "rigidBody";
  readonly Dynamic: "dynamic";
  readonly Mesh: "mesh";
  readonly Transform: "transform";
  readonly Camera: "camera";
  readonly Body: "body";
  readonly Canvas: "canvas";
  readonly Group: "group";
  readonly Folder: "folder";
  readonly InputBinding: "inputBinding";
  readonly AudioSource: "audio";
  readonly Terrain: "terrain";
  readonly Curve: "curve";
  readonly Decal: "decal";
  readonly Billboard: "billboard";
};
type Component =
  | "animator"
  | "skeleton"
  | "bone"
  | "particles"
  | "light"
  | "rigidBody"
  | "dynamic"
  | "mesh"
  | "transform"
  | "camera"
  | "body"
  | "canvas"
  | "group"
  | "folder"
  | "inputBinding"
  | "audio"
  | "terrain"
  | "curve"
  | "decal"
  | "billboard";
declare namespace Component {
  type Skeleton = "skeleton";
  type Bone = "bone";
  type Animator = "animator";
  type ParticleSystem = "particles";
  type Light = "light";
  type RigidBody = "rigidBody";
  type Dynamic = "dynamic";
  type Mesh = "mesh";
  type Transform = "transform";
  type Camera = "camera";
  type Body = "body";
  type Canvas = "canvas";
  type Group = "group";
  type Folder = "folder";
  type InputBinding = "inputBinding";
  type AudioSource = "audio";
  type Terrain = "terrain";
  type Curve = "curve";
  type Decal = "decal";
  type Billboard = "billboard";
}
declare const Projection: {
  readonly Perspective: "Perspective";
  readonly Orthographic: "Orthographic";
};
type Projection = "Perspective" | "Orthographic";
declare namespace Projection {
  type Perspective = "Perspective";
  type Orthographic = "Orthographic";
}
type ComponentType = `${Component}`;
declare class Color extends Vector3 {
  constructor(r?: number, g?: number, b?: number, a?: number);
  readonly R: number;
  readonly G: number;
  readonly B: number;
  readonly A: number;
  static FromBytes(r: number, g: number, b: number, a?: number): Color;
  static FromHex(hex: string): Color;
  Add(b: Vec3): Color;
  Subtract(b: Vec3): Color;
  Scale(k: number): Color;
  Lerp(b: Vec3, t: number): Color;
  ToLinear(): Color;
  ToSRGB(): Color;
  ToBytes(): [number, number, number, number];
}
declare class Quaternion {
  constructor(X?: number, Y?: number, Z?: number, W?: number);
  readonly X: number;
  readonly Y: number;
  readonly Z: number;
  readonly W: number;
  static readonly Identity: Quaternion;
  Normalized(): Quaternion;
  Conjugate(): Quaternion;
  Inverse(): Quaternion;
  static Angle(a: Quaternion, b: Quaternion): number;
  static FromAxisAngle(axis: Vec3, radians: number): Quaternion;
  static Slerp(a: Quaternion, b: Quaternion, t: number): Quaternion;
  static LookRotation(forward: Vec3, up?: Vec3): Quaternion;
  static Euler(v: Vec3): Quaternion;
  static Euler(x: number, y: number, z: number): Quaternion;
  ToEuler(): Vector3;
  Rotate(v: Vec3): Vector3;
  Multiply(b: Quaternion): Quaternion;
}
declare const Mathf: {
  readonly Deg2Rad: number;
  readonly Rad2Deg: number;
  Sign(x: number): number;
  MoveTowards(x: number, target: number, step: number): number;
  InverseLerp(a: number, b: number, x: number): number;
  SmoothStep(a: number, b: number, t: number): number;
  DeltaAngle(a: number, b: number): number;
  Clamp(x: number, lo: number, hi: number): number;
  Lerp(a: number, b: number, t: number): number;
  Remap(x: number, a: number, b: number, c: number, d: number): number;
  SmoothDamp(
    value: number,
    target: number,
    state: { velocity?: number },
    time: number,
    dt: number,
  ): number;
};
declare class Vector2 {
  Add(b: Vector2): Vector2;
  Subtract(b: Vector2): Vector2;
  Scale(k: number): Vector2;
  Length(): number;
  Normalized(): Vector2;
  Dot(b: Vector2): number;
  Distance(b: Vector2): number;
  Lerp(b: Vector2, t: number): Vector2;
  constructor(X?: number, Y?: number);
  readonly X: number;
  readonly Y: number;
}
interface Ray {
  readonly Origin: Vector3;
  readonly Direction: Vector3;
}
declare class Random {
  constructor(seed?: number);
  SetSeed(seed: number): void;
  Next(): number;
  Range(min: number, max: number): number;
  NextInt(min: number, max: number): number;
}
interface EventOptions<T> {
  priority?: number;
  filter?: (payload:T, source:Construct | typeof Scene)=>boolean;
}
interface EventSourceAPI {
  ListenerCount(channel:string):number;
  Bubble<T=unknown>(channel:string,payload?:T):void;
  Broadcast<T=unknown>(channel:string,payload?:T,query?:QueryOptions):void;
  On<K extends keyof EventChannels>(
    channel: K,
    callback: (payload: EventChannels[K], source:Construct | typeof Scene) => void, options?:EventOptions<EventChannels[K]>,
  ): () => void;
  Once<K extends keyof EventChannels>(
    channel: K,
    callback: (payload: EventChannels[K], source:Construct | typeof Scene) => void, options?:EventOptions<EventChannels[K]>,
  ): () => void;
  Emit<K extends keyof EventChannels>(
    channel: K,
    payload: EventChannels[K],
  ): void;
  On<T = unknown>(channel: string, callback: (payload: T, source:Construct | typeof Scene) => void, options?:EventOptions<T>): () => void;
  Once<T = unknown>(
    channel: string,
    callback: (payload: T, source:Construct | typeof Scene) => void, options?:EventOptions<T>,
  ): () => void;
  Emit<T = unknown>(channel: string, payload?: T): void;
}
interface QueryOptions {
  layer?: number;
  annotations?: Record<string, ConstructProperty>;
  properties?: Record<string, ConstructProperty>;
  component?: ComponentType;
  group?: Construct | string | number | boolean;
  active?: boolean;
  name?: string;
}
interface CastOptions {
  layer?: number;
  layerMask?: number;
  root?: Construct | typeof Scene;
  maxDistance?: number;
  ignore?: Construct | Construct[];
  filter?: (e: Construct) => boolean;
  includeSensors?: boolean;
}
interface Searches {
  FindById(id: number): Construct | null;
  FindByName(name: string): Construct | null;
  FindByAnnotation(name: string,value?: ConstructProperty): Construct | null;
  FindAllByAnnotation(name: string,value?: ConstructProperty): Construct[];
  FindByProperty(name: string, value?: ConstructProperty): Construct | null;
  FindAllByProperty(name: string, value?: ConstructProperty): Construct[];
  FindFirst(predicate: (entity: Construct) => boolean): Construct | null;
  Query(options?: QueryOptions): Construct[];
  FindInRadius(position: Vec3, radius: number): Construct[];
  /** @deprecated Use Physics.RaycastAny. */
  RaycastAny(origin: Vec3, direction: Vec3, options?: CastOptions): boolean;
  /** @deprecated Use Physics.OverlapsSphere. */
  OverlapsSphere(
    position: Vec3,
    radius: number,
    options?: CastOptions,
  ): boolean;
  /** @deprecated Use Physics.OverlapsBox. */
  OverlapsBox(center: Vec3, halfExtents: Vec3, options?: CastOptions): boolean;
}
interface TerrainData {
  readonly resolution: number;
  dyntopo: boolean;
  /** Scene-local material definitions keyed by zero-based materials index. */
  mixer?: Record<number, Omit<import("@engine/material").MaterialOptions, "name" | "names" | "emissive"> & {
    emissive?: [number, number, number];
  }>;
  size: number;
  heights: number[];
  HeightAt(x: number, z: number): number;
  SetHeight(x: number, z: number, height: number): void;
  SetHeights(data: Float32Array): void;
  PaintAt(x: number, z: number, slot: number): number;
  SetPaint(x: number, z: number, slot: number, strength?: number): void;
  materials: string[];
  grass: boolean[];
  water: boolean;
  level: number;
}
interface BindingData {
  action: string;
  controls: string[];
}
interface Construct extends EventSourceAPI, Searches {}
declare const Debug: typeof import("@engine/builtin/debug");
type PropertyValue =
  | number
  | string
  | boolean
  | Vector3
  | Color
  | Construct
  | null
  | ConstructProperty[];
type RuntimeScriptConstructor = new () => Runtime;
type EngineClassDecorator<T extends Function = Function> = (
  target: T,
) => T | void;
type EnginePropertyDecorator = (
  target: object,
  propertyName: string | symbol,
) => void;

declare class Vector3 {
  static Add(a: Vec3, b: Vec3): Vector3;
  Add(b: Vec3): Vector3;
  static Subtract(a: Vec3, b: Vec3): Vector3;
  Subtract(b: Vec3): Vector3;
  static Multiply(a: Vec3, b: Vec3): Vector3;
  Multiply(b: Vec3): Vector3;
  static Divide(a: Vec3, b: Vec3): Vector3;
  Divide(b: Vec3): Vector3;
  static Scale(a: Vec3, scale: number): Vector3;
  Scale(scale: number): Vector3;
  static Dot(a: Vec3, b: Vec3): number;
  Dot(b: Vec3): number;
  static Cross(a: Vec3, b: Vec3): Vector3;
  Cross(b: Vec3): Vector3;
  static Distance(a: Vec3, b: Vec3): number;
  Distance(b: Vec3): number;
  static DistanceSquared(a: Vec3, b: Vec3): number;
  DistanceSquared(b: Vec3): number;
  static Normalized(a: Vec3): Vector3;
  Normalized(): Vector3;
  static Length(a: Vec3): number;
  Length(): number;
  static LengthSquared(a: Vec3): number;
  LengthSquared(): number;
  static Lerp(a: Vec3, b: Vec3, t: number): Vector3;
  Lerp(b: Vec3, t: number): Vector3;
  static Reflect(a: Vec3, b: Vec3): Vector3;
  Reflect(b: Vec3): Vector3;
  static Angle(a: Vec3, b: Vec3): number;
  Angle(b: Vec3): number;
  static Project(a: Vec3, b: Vec3): Vector3;
  Project(b: Vec3): Vector3;
  static Unproject(a: Vec3, b: Vec3): Vector3;
  Unproject(b: Vec3): Vector3;
  static EpsilonEquals(a: Vec3, b: Vec3, epsilon?: number): boolean;
  EpsilonEquals(b: Vec3, epsilon?: number): boolean;
  constructor(X?: number, Y?: number, Z?: number);
  readonly X: number;
  readonly Y: number;
  readonly Z: number;
}

declare class Transform {
  LocalPosition: Vector3;
  LocalRotation: Vector3;
  LocalScale: Vector3;
  WorldPosition: Vector3;
  WorldRotation: Vector3;
  WorldScale: Vector3;
  LookAt(target: Vec3, up?: Vec3): this;
  Translate(delta: Vec3): this;
  Rotate(delta: Vec3): this;
  constructor(Position?: Vec3, Rotation?: Vec3, Scale?: Vec3);
  readonly Position: Vector3;
  readonly Rotation: Vector3;
  readonly Scale: Vector3;
}

type CurvePoint = [number, number, number];
type CurvePoints = [CurvePoint, CurvePoint, CurvePoint, CurvePoint];
interface BezierCurveData {
  readonly kind: "Bezier" | "Circle" | "Polyline";
  points: CurvePoints;
  range: [number, number];
  SampleProgress(progress: number): Vector3;
  Sample(value: number): Vector3;
}

type ConstructProperty = string | boolean | number;
interface InstantiateOptions {
  name?: string;
  parent?: Construct | null;
  position?: Vec3;
  rotation?: Vec3;
  scale?: Vec3;
}
interface LightSettings {
  kind: "Point" | "Spot" | "Directional";
  color: Color | Vec3;
  intensity: number;
  range: number;
  angle: number;
  shadows: boolean;
}
type ParticleValue = number | [number, number] | { curve: [number, number][] };
type ParticleColor = Color | [number, number, number, number];
type ParticleBurst = {
  time?: number;
  count?: number;
  cycles?: number;
  interval?: number;
};
type ParticleField = { position: Vec3; strength?: number; falloff?: number };
interface ParticleSettings {
  EmissionMode: "FixedEmission" | "VolumeEmission" | "SurfaceEmission";
  EmissionShape:
    "Point" | "Sphere" | "Hemisphere" | "Box" | "Cone" | "Circle" | "Mesh";
  ShapeRadius: number;
  ShapeSize: Vec3;
  ShapeAngle: number;
  EmissionMesh: string;
  Rate: number;
  Duration: number;
  BurstCount: number;
  Bursts: ParticleBurst[];
  Prewarm: boolean;
  MaxParticles: number;
  Seed: number;
  Randomness: number;
  Lifetime: ParticleValue;
  ParticleSize: ParticleValue;
  StartSpeed: ParticleValue;
  StartRotation: ParticleValue;
  Spread: ParticleValue;
  InheritVelocity: ParticleValue;
  Opacity: ParticleValue;
  Gravity: Vec3;
  Acceleration: Vec3;
  Drag: number;
  Turbulence: number;
  Swirling: number;
  OrbitalVelocity: Vec3;
  Attractors: ParticleField[];
  Repulsors: ParticleField[];
  Texture: string | null;
  ColorOverLifetime: ParticleColor[];
  SizeOverLifetime: ParticleValue;
  SpeedOverLifetime: ParticleValue;
  OpacityOverLifetime: ParticleValue;
  RotationOverLifetime: ParticleValue;
  BlendMode: "Alpha" | "Add" | "Multiply";
  ErosionStrength: number;
  ErosionMap: string | null;
  ErosionEdgeWidth: number;
  ErosionEdgeColor: ParticleColor;
  ErosionScroll: [number, number];
  ErosionSoftness: number;
  WarpingAmount: number;
  WarpingScale: number;
  WarpingSpeed: number;
  WarpingMap: string | null;
  WarpingAxis: [number, number];
  Time: number;
}
type ParticleOptions = Partial<ParticleSettings> & {
  Preset?: "Fire" | "Smoke" | "Sparks" | "Magic" | "Rain";
};
interface ParticleSystem extends ParticleSettings {}
declare class ParticleSystem extends Construct {
  static readonly Preset: EnumValues<NonNullable<ParticleOptions["Preset"]>>;
  static readonly EmissionMode: EnumValues<
    NonNullable<ParticleOptions["EmissionMode"]>
  >;
  static readonly EmissionShape: EnumValues<
    NonNullable<ParticleOptions["EmissionShape"]>
  >;
  static readonly BlendMode: EnumValues<
    NonNullable<ParticleOptions["BlendMode"]>
  >;
  constructor(name?: string, options?: ParticleOptions);
  readonly IsParticleSystem: true;
  readonly IsPlaying: boolean;
  Play(): void;
  Pause(): void;
  Stop(clear?: boolean): void;
  Restart(): void;
  OnFinished(callback: (system: ParticleSystem) => void): () => void;
}
declare class Construct {
  static Skeleton(name?: string): Skeleton;
  static Bone(name?: string, parent?: Construct | null): Bone;
  static Animator(
    target: Bone | import("@engine/ui").Element,
    clip?: import("@engine/animation").Clip,
  ): Animator;
  readonly Animator: Animator | null;
  readonly IsBone?: boolean;
  readonly IsSkeleton?: boolean;
  static ParticleSystem(
    name?: string,
    options?: ParticleOptions,
  ): ParticleSystem;
  readonly IsParticleSystem?: boolean;
  static Light(
    name?: string,
    options?: Partial<LightSettings>,
  ): Construct & { Light: LightSettings };
  Light: LightSettings | null;
  static Instances(
    name: string,
    source:
      | `${import("@engine/geometry").Primitive}`
      | import("@engine/geometry").Mesh,
    transforms?: Transform[],
  ): MeshConstruct & { Instances: Transform[] };
  Instances: Transform[] | null;
  readonly Annotations: Record<string, ConstructProperty>;
  Properties: Record<string, ConstructProperty>;
  readonly IsFolder: boolean;
  AudioSource: import("@engine/audio").Source | null;
  InputBinding: BindingData | null;
  Terrain: TerrainData | null;
  static Folder(
    name?: string,
  ): Construct & { readonly IsFolder: true; readonly Transform: never };
  static InputBinding(
    action: string,
    controls?: string[],
  ): Construct & { InputBinding: BindingData };
  static AudioSource(
    name?: string,
    clip?: string | null,
  ): import("@engine/audio").Emitter;
  static Terrain(
    name?: string,
    size?: number,
    resolution?: number,
  ): Construct & { Terrain: TerrainData };
  Observe<K extends keyof this>(
    property: K,
    handler: (value: this[K], old: this[K]) => void,
  ): () => void;
  Observe(
    property: string,
    handler: (value: unknown, old: unknown) => void,
  ): () => void;
  LocalToWorldPoint(point: Vec3): Vector3;
  WorldToLocalPoint(point: Vec3): Vector3;
  readonly Forward: Vector3;
  readonly Right: Vector3;
  readonly Up: Vector3;
  SetWorldTransform(transform: Transform): void;
  SetWorldTransform(position: Vec3, rotation?: Vec3, scale?: Vec3): void;
  Remove(): void;
  OnRemoval(callback: (removed: this) => void): () => void;
  OnCollision(callback: ContactCallback): () => void;
  readonly IsBillboard: boolean;
  Layer: number;
  ProjectionBox: {
    depth: number;
    distance: number;
    angle_fade: number;
    opacity: number;
    mask: number;
  };
  readonly IsDecal: boolean;
  readonly Curve: BezierCurveData | null;
  static BillboardCanvas(
    name?: string,
    children?: import("@engine/ui").Element[],
    width?: number,
    height?: number,
  ): Construct & { Canvas: import("@engine/ui").CanvasData };
  static Decal(name?: string, material?: string | null): MeshConstruct;
  static CircularCurve(name?:string,radius?:number,range?:[number,number]): ReturnType<typeof Construct.BezierCurve>;
  static PolylineCurve(name?:string,points?:[Vec3,Vec3,Vec3,Vec3],range?:[number,number]): ReturnType<typeof Construct.BezierCurve>;
  static BezierCurve(
    name?: string,
    points?: [Vec3, Vec3, Vec3, Vec3],
    range?: [number, number],
  ): Construct & {
    readonly Curve: BezierCurveData;
    SampleProgress(progress: number): Vector3;
  Sample(value: number): Vector3;
  };
  constructor(Name: string);
  readonly Id: number;
  Name: string;
  Parent: Construct | null;
  readonly Active: boolean;
  readonly Children: readonly Construct[];
  readonly IsGroup: boolean;
  readonly Body: import("@engine/physics").Body | null;
  Canvas: import("@engine/ui").CanvasData | null;
  static Group(name?: string): Construct;
  static RigidBody(
    name?: string,
    options?: import("@engine/physics").BodyOptions,
  ): Construct;
  static Dynamic(
    name?: string,
    options?: import("@engine/physics").BodyOptions,
  ): Construct;
  readonly IsRigidBody: boolean;
  readonly IsDynamic: boolean;
  readonly IsAlive: boolean;
  Queryable: boolean;
  Persistent: boolean;
  Clone(options?: InstantiateOptions): this;
  get Position(): Vector3;
  set Position(v: Vec3);
  get Rotation(): Vector3;
  set Rotation(v: Vec3);
  get Scale(): Vector3;
  set Scale(v: Vec3);
  static BoxCollider(name?: string): Construct;
  static SphereCollider(name?: string): Construct;
  Mesh: import("@engine/geometry").Mesh | null;
  readonly Primitive: import("@engine/geometry").Primitive | null;
  readonly IsCamera: boolean;
  Transform: Transform;
  Enabled: boolean;

  static Mesh(
    name?: string,
    source?:
      | `${import("@engine/geometry").Primitive}`
      | import("@engine/geometry").Mesh,
  ): MeshConstruct;
  /** @deprecated Pass a single primitive or mesh source. */
  static Mesh(
    Name?: string,
    primitive?:
      import("@engine/geometry").Primitive | import("@engine/geometry").Mesh,
    mesh?: import("@engine/geometry").Mesh | null,
  ): MeshConstruct;
  static Camera(Name?: string): Camera;
}

declare class MeshConstruct extends Construct {
  private constructor();
  readonly IsCamera: false;
  Mesh: import("@engine/geometry").Mesh;
  ColorTint: Vector3 | Color;
  Opacity: number;
  Visible: boolean;
  CastShadow: boolean;
  ReceiveShadow: boolean;
  RenderLayer: number;
  RenderOrder: number;
  Material: string | null;
  Texture: string | null;
}

declare class Camera extends Construct {
  Near: number;
  Far: number;
  OrthographicSize: number;
  RenderToTexture(width?: number, height?: number): string;
  TargetSize: [number, number] | null;
  constructor(name?: string);
  readonly IsCamera: true;
  readonly Mesh: null;
  readonly Primitive: null;
  WorldToScreenPoint(point: Vec3): Vector2;
  WorldToViewportPoint(point: Vec3): Vector2;
  ScreenPointToRay(point: Vector2): Ray;
  ScreenToWorldPoint(point: Vector2, depth: number): Vector3;
  FieldOfView: number;
  PerspectiveMode: "Perspective" | "Orthographic";
  readonly ScreenResolution: Readonly<{ Width: number; Height: number }>;
  Frozen: boolean;
}

type PhysicsRaycastHit = PhysicsCastHit;
interface PhysicsCastHit {
  readonly Entity: Construct;
  readonly Position: Vector3;
  readonly Normal: Vector3;
  readonly Distance: number;
}

interface SceneStore {
  <T = unknown>(key: string): T | null;
  <T>(key: string, fallback: T): T;
  Get<T = unknown>(key: string): T | null;
  Get<T>(key: string, fallback: T): T;
  Set(key: string, value: unknown): void;
  Remove(key: string): void;
}
declare module "@engine/ILoveFunStuff" {
  export function Spirograph(turns:number,lobes?:number,depth?:number):Vector3;
  export function Confetti(seconds:number,count?:number,seed?:number):Vector3[];
  export function Scramble(text:string,progress:number,frame?:number):string;
}
declare const ILoveFunStuff: typeof import("@engine/ILoveFunStuff");
declare module "@engine/os" {
  export function SetWindowSize(width:number,height:number):void;
  export function SetFullscreen(enabled:boolean):void;
  export function MonotonicTime():number;
  export function GetWindowInfo():{width:number;height:number;pixelDensity:number;focused:boolean;fullscreen:boolean;minimized:boolean;maximized:boolean};
  export function DateTime(seconds?:number,utc?:boolean):{year:number;month:number;day:number;weekday:number;hour:number;minute:number;second:number;offsetMinutes:number};
  export function GetInfo(): {
    platform: string;
    architecture: string;
    processors: number;
    family:string; pointerBits:number; debug:boolean; engineVersion:string;
  };
  export function UnixTime(): number;
  export function SetWindowTitle(title: string): void;
  export function CopyText(text: string): void;
}
declare const OS: typeof import("@engine/os");
declare const Scene: Searches &
  EventSourceAPI & {
    readonly Name: string;
    readonly Parameters: unknown;
    readonly Data: {
      readonly FromGlobal: SceneStore;
      readonly FromLocal: SceneStore;
    };
    Instantiate(path: string, options?: InstantiateOptions): Construct;
    LoadAdditive(name: string, options?: InstantiateOptions): Construct[];
    Switch(name: string, params?: unknown): void;
    OnSceneSwitched<T = unknown>(
      callback: (params: T, name: string) => void,
    ): () => void;
    readonly Entities: readonly Construct[];
    UsedCamera: Camera | null;
    /** Main 3D render target in pixels. Screen coordinates still use Camera.ScreenResolution. */
    readonly RenderResolution: Readonly<{ Width: number; Height: number }>;
    /** Fix the 3D resolution until reset, scene switch or Stop. Each dimension must be an integer from 1 to 4096. */
    SetRenderResolution(width: number, height: number): void;
    /** Follow the physical viewport size again. */
    ResetRenderResolution(): void;
    AssetStreaming: boolean;
    TimeScale: number;
    Paused: boolean;
    readonly Uptime: number;
    readonly Memory: number;
    AllocateMemory(bytes: number): Uint8Array;
    FreeMemory(buffer: Uint8Array): void;
  };

declare module "@engine/storage" {
  export function Get<T = unknown>(key: string): T | null;
  export function Get<T>(key: string, fallback: T): T;
  export function Set(key: string, value: unknown): void;
  export function Remove(key: string): void;
}
declare module "@engine/audio" {
  export function SetMasterVolume(volume: number): void;
  export let MasterVolume: number;
  export function SetBusVolume(name: string, v: number): void;
  export function GetBusVolume(name: string): number;
  export function SetPosition(entity: Construct, position: Vec3): void;
  export function Fade(
    entity: Construct,
    volume: number,
    seconds: number,
  ): void;
  export interface Source {
    bus: string;
    clip: string | null;
    volume: number;
    pitch: number;
    looping: boolean;
    playing: boolean;
    paused: boolean;
    spatial: boolean;
    range: number;
  }
  export type Emitter = Construct & { AudioSource: Source };
  export function Play(
    target: Construct | string,
    options?: Partial<Source>,
  ): Emitter;
  export function Stop(entity: Construct): void;
  export function Pause(entity: Construct): void;
  export function Resume(entity: Construct): void;
  export function SetPitch(entity: Construct, pitch: number): void;
  export function SetVolume(entity: Construct, volume: number): void;
}
declare module "@engine/material" {
  export type MapSlot =
    | "ColorMap"
    | "AlbedoMap"
    | "NormalMap"
    | "MetalnessMap"
    | "RoughnessMap"
    | "AOMap"
    | "DisplacementMap"
    | "OpacityMap"
    | "EmissiveMap";
  export const MapSlot: EnumValues<MapSlot>;
  export type Filter = "Nearest" | "Bilinear" | "Trilinear";
  export const Filter: EnumValues<Filter>;
  export type Surface = "Standard" | "Cloud" | "Water" | "Grass";
  export const Surface: EnumValues<Surface>;
  export interface MaterialOptions {
    name?: string;
    names?: string[];
    filter?: Filter;
    surface?: Surface;
    source?: string;
    shader?: string;
    maps?: Partial<Record<MapSlot, string>>;
    opacity?: number;
    emissive?: Color | [number, number, number];
    intensity?: number;
    roughness?: number;
    physics?: { enabled?: boolean; friction?: number; bounce?: number };
    metalness?: number;
    motion?: number;
    tiling?: number;
    displacement?: number;
  }
  export function Load(path:string):string;
  export function GetVector(key:string,slot:string|number):[number,number,number,number];
  export function GetFloat(key:string,slot:string|number):number;
  export function Create(options?: MaterialOptions): string;
  export function SetFloat(
    key: string,
    slot: string | number,
    value: number,
  ): void;
  export function SetVector(
    key: string,
    slot: string | number,
    value:
      | Vector3
      | [number, number]
      | [number, number, number]
      | [number, number, number, number],
  ): void;
  export function SetColor(
    key: string,
    slot: string | number,
    value: Color | [number, number, number] | [number, number, number, number],
  ): void;
  export function SetTexture(
    key: string,
    slot: MapSlot,
    path: string | null,
  ): void;
  export function Dispose(key: string): void;
}
declare const Material: typeof import("@engine/material");
declare module "@engine/shader" {
  /** Read an assets-relative WGSL file during Play. */
  export function LoadSource(path: string): string;
  /** Install a fullscreen WGSL function after scene composition. Pass null to clear. */
  export function SetPostProcess(
    source: string | null,
    params?: readonly [number, number, number, number],
  ): void;
  export { SetFloat, SetVector, SetColor, SetTexture } from "@engine/material";
  export function Publish(name: string, source: string): string;
  export function Dispose(key: string): void;
}
declare module "@engine/geometry" {
  export const Primitive: {
    readonly Cube: "cube";
    readonly Torus: "torus";
    readonly Cylinder: "cylinder";
    readonly Sphere: "sphere";
    readonly Plane: "plane";
  };
  export type Primitive = "cube" | "torus" | "cylinder" | "sphere" | "plane";
  export namespace Primitive {
    type Cube = "cube";
    type Torus = "torus";
    type Cylinder = "cylinder";
    type Sphere = "sphere";
    type Plane = "plane";
  }

  export interface Submesh {
    start: number;
    count: number;
    material?: string | null;
  }
  export class Mesh {
    private constructor();
    readonly Kind: string;
    readonly Primitive: Primitive | null;
    readonly Vertices: readonly Vector3[];
    readonly Normals: readonly Vector3[];
    readonly Colors: readonly Vector3[];
    readonly Indices: readonly number[];
    readonly UVs: readonly (readonly [number, number])[];
    SetVertices(data: Float32Array): void;
    readonly Bounds: { min: Vector3; max: Vector3 } | null;
    readonly Tangents: readonly Vector3[];
    readonly Submeshes: readonly Submesh[];
    SetSubmeshes(parts: Submesh[]): void;
    readonly VertexCount: number;
    readonly TriangleCount: number;

    static CreatePrimitive(primitive: Primitive): Mesh;
    static LoadFromPath(path: string): Mesh;
    GetVertex(index: number): Vector3;
    SetVertex(index: number, vertex: Vector3): void;
    SetVertexPosition(index: number, x: number, y: number, z: number): void;
    AddVertex(vertex: Vector3, normal?: Vec3, color?: Vector3): number;
    RemoveVertex(index: number): void;
    SetIndex(index: number, vertexIndex: number): void;
    AddTriangle(a: number, b: number, c: number): void;
    Clear(): void;
    RecalculateNormals(): void;
  }
}

declare abstract class Runtime<T extends Construct | null = Construct | null> {
  static readonly Context: {
    readonly name: string;
    readonly settings: Record<string, unknown>;
  };
  Enabled: boolean;
  readonly Entity: T;
  readonly entity: T;

  PreInit(): void;
  OnInit(): void;
  OnFixedUpdate(deltaSeconds: number): void;
  OnLateUpdate(deltaSeconds: number): void;
  OnUpdate(deltaSeconds: number): void;
  OnReload(): void;
  OnScriptRemove(): void;
  OnDisable(): void;
  OnEnable(): void;
}

declare function Script<T extends RuntimeScriptConstructor>(
  target: T,
): T | void;
declare function DisallowMultiple<T extends Function>(target: T): T | void;
declare function RunOnContext(
  name: string,
): <T extends RuntimeScriptConstructor>(target: T) => T | void;
declare function OptionalAttachment<T extends RuntimeScriptConstructor>(target: T): T;
declare function Global<T extends RuntimeScriptConstructor>(
  target: T,
): T | void;
/** @deprecated Use OnFixedUpdate at 120 Hz. */
declare function FixUpdate<T extends Function>(target: T): T | void;
declare function RequireComponent(
  component: ComponentType,
): <T extends Function>(target: T) => T | void;
interface PropertyOptions {
  type?:
    | "number"
    | "boolean"
    | "string"
    | "Vector3"
    | "Color"
    | "entity"
    | "asset"
    | "array"
    | "enum";
  min?: number;
  max?: number;
  step?: number;
  tooltip?: string;
  group?: string;
  choices?: string[];
}
declare function Property<_T extends PropertyValue>(
  options?: PropertyOptions,
): EnginePropertyDecorator;
declare function Property(target: object, key: string | symbol): void;
declare function Serialize<T extends Function>(target: T): T | void;
/** @deprecated Use @Property. */
declare function Expose(target: object, propertyName: string | symbol): void;
declare function RunInEditor<T extends Function>(target: T): T | void;
declare function Priority(
  priority: number,
): <T extends Function>(target: T) => T | void;

declare module "@engine/builtin/debug" {
  const Out: {
    DrawLine(a: Vec3, b: Vec3, color?: Color, duration?: number): void;
    DrawRay(origin: Vec3, delta: Vec3, color?: Color, duration?: number): void;
    DrawBox(center: Vec3, size: Vec3, color?: Color, duration?: number): void;
    Now(): number;
    Log(...values: unknown[]): void;
    Warn(...values: unknown[]): void;
    Error(...values: unknown[]): void;
    BeginSpan(name: string): void;
    EndSpan(): number;
    Counter(name: string, value: number): void;
    Sample(name: string, value: number): void;
    Assert(condition: unknown, message?: string): void;
    Snapshot(): {
      uptime: number;
      entities: number;
      counters: Record<string, number>;
      samples: Record<
        string,
        { count: number; total: number; mean: number; min: number; max: number }
      >;
    };
    Console: {
      Oneln(...values: unknown[]): void;
      Getln(): string;
    };
    HookErrorPolicy: "log" | "disable" | "pause";
    EnableRuntimeDebug: boolean;
    Viewport: {
      ShowWireframe: boolean;
      ShowNormals: boolean;
      ShowColliders: boolean;
    };
  };
  export = Out;
}

declare module "@engine/physics" {
  export type Triple = [number, number, number];
  export const Mode: {
    readonly Static: "Static";
    readonly Dynamic: "Dynamic";
    readonly Kinematic: "Kinematic";
  };
  export type Mode = "Static" | "Dynamic" | "Kinematic";
  export namespace Mode {
    type Static = "Static";
    type Dynamic = "Dynamic";
    type Kinematic = "Kinematic";
  }
  export const Shape: {
    readonly Capsule: "Capsule";
    readonly Box: "Box";
    readonly Sphere: "Sphere";
  };
  export type Shape = "Capsule" | "Box" | "Sphere";
  export namespace Shape {
    type Capsule = "Capsule";
    type Box = "Box";
    type Sphere = "Sphere";
  }
  export function AddForce(entity: Construct, force: Vec3): void;
  export function SetVelocity(entity: Construct, v: Vec3): void;
  export function RaycastAny(
    origin: Vec3,
    direction: Vec3,
    options?: CastOptions,
  ): boolean;
  export function OverlapsSphere(
    p: Vec3,
    r: number,
    options?: CastOptions,
  ): boolean;
  export function OverlapsBox(p: Vec3, h: Vec3, options?: CastOptions): boolean;
  export function Raycast(
    origin: Vec3,
    direction: Vec3,
    options?: CastOptions,
  ): PhysicsRaycastHit | null;
  export function OverlapSphere(
    position: Vec3,
    radius: number,
    options?: CastOptions,
  ): Construct[];
  export function OverlapBox(
    center: Vec3,
    halfExtents: Vec3,
    options?: CastOptions,
  ): Construct[];
  export function Shapecast(
    origin: Vec3,
    direction: Vec3,
    shape: number | { radius: number } | { halfExtents: Vec3 },
    options?: CastOptions,
  ): PhysicsCastHit[];
  export type BodyOptions = Partial<
    Omit<Body, "size" | "velocity" | "angularVelocity">
  > & { size?: Vec3; velocity?: Vec3; angularVelocity?: Vec3 };
  export interface Body {
    layer: number;
    collidesWith: number;
    continuous: boolean;
    contour?: boolean;
    mode: Mode;
    shape: Shape;
    size: Triple;
    velocity: Triple;
    angularVelocity: Triple;
    lockPosition: [boolean, boolean, boolean];
    lockRotation: [boolean, boolean, boolean];
    mass: number;
    gravity: number;
    friction: number;
    bounce: number;
    sensor: boolean;
  }
  export const Gravity: Triple;
  export function SetGravity(v: Vec3): void;
  export function RaycastAll(
    origin: Vec3,
    direction: Vec3,
    options?: CastOptions,
  ): PhysicsRaycastHit[];
  export const Attach: typeof attach,
    Impulse: typeof impulse,
    OnContact: typeof onContact;
  export const gravity: Triple;
  export function attach(entity: Construct, options?: BodyOptions): Body;
  export function SetAngularVelocity(entity: Construct, velocity: Vec3): void;
  export function AddTorque(entity: Construct, torque: Vec3): void;
  export function ImpulseAt(
    entity: Construct,
    impulse: Vec3,
    worldPoint: Vec3,
  ): void;
  export const Phase: {
    readonly Enter: "enter";
    readonly Stay: "stay";
    readonly Exit: "exit";
  };
  export type JointType = "Distance" | "Ball";
  export const JointType: EnumValues<JointType>;
  export interface JointOptions {
    type?: JointType;
    anchorA?: Vec3;
    anchorB?: Vec3;
    length?: number;
    collide?: boolean;
  }
  export function CreateJoint(
    a: Construct,
    b: Construct,
    options?: JointOptions,
  ): { Remove(): void };
  export function impulse(entity: Construct, impulse: Vec3): void;
  export function onContact(
    entity: Construct,
    callback: ContactCallback,
  ): () => void;
}

declare module "@engine/nodeImage" {
  export const Kind: {
    readonly UV: "UV";
    readonly Time: "Time";
    readonly Color: "Color";
    readonly Value: "Value";
    readonly Image: "Image";
    readonly Noise: "Noise";
    readonly Cells: "Cells";
    readonly Checker: "Checker";
    readonly Rings: "Rings";
    readonly Gradient: "Gradient";
    readonly Wave: "Wave";
    readonly Circle: "Circle";
    readonly Square: "Square";
    readonly Transform: "Transform";
    readonly Mix: "Mix";
    readonly Add: "Add";
    readonly Subtract: "Subtract";
    readonly Multiply: "Multiply";
    readonly Divide: "Divide";
    readonly Min: "Min";
    readonly Max: "Max";
    readonly Power: "Power";
    readonly Sine: "Sine";
    readonly Abs: "Abs";
    readonly Invert: "Invert";
    readonly Contrast: "Contrast";
    readonly Brightness: "Brightness";
    readonly Threshold: "Threshold";
    readonly Grayscale: "Grayscale";
    readonly Ramp: "Ramp";
    readonly Red: "Red";
    readonly Green: "Green";
    readonly Blue: "Blue";
    readonly Alpha: "Alpha";
    readonly Combine: "Combine";
    readonly Opacity: "Opacity";
    readonly Clamp: "Clamp";
    readonly Simplex: "Simplex";
    readonly Perlin: "Perlin";
    readonly Voronoi: "Voronoi";
    readonly FBM: "FBM";
    readonly Turbulence: "Turbulence";
    readonly RidgedNoise: "RidgedNoise";
    readonly CurlNoise: "CurlNoise";
    readonly Polar: "Polar";
    readonly Twirl: "Twirl";
    readonly Mirror: "Mirror";
    readonly Repeat: "Repeat";
    readonly Kaleidoscope: "Kaleidoscope";
    readonly Distort: "Distort";
    readonly Flow: "Flow";
    readonly Fraction: "Fraction";
    readonly Floor: "Floor";
    readonly Ceil: "Ceil";
    readonly Round: "Round";
    readonly Modulo: "Modulo";
    readonly SquareRoot: "SquareRoot";
    readonly Log: "Log";
    readonly Exp: "Exp";
    readonly HSV: "HSV";
    readonly HueShift: "HueShift";
    readonly Saturation: "Saturation";
    readonly Levels: "Levels";
    readonly Curves: "Curves";
    readonly Posterize: "Posterize";
    readonly Blur: "Blur";
    readonly GaussianBlur: "GaussianBlur";
    readonly Sharpen: "Sharpen";
    readonly EdgeDetect: "EdgeDetect";
    readonly Dilate: "Dilate";
    readonly Erode: "Erode";
    readonly TileNoise: "TileNoise";
    readonly HeightNormal: "HeightNormal";
    readonly ErodeAlpha: "ErodeAlpha";
    readonly DilateAlpha: "DilateAlpha";
    readonly Over: "Over";
    readonly Screen: "Screen";
    readonly Overlay: "Overlay";
    readonly Bricks: "Bricks";
    readonly Hexagon: "Hexagon";
    readonly Tiles: "Tiles";
    readonly Stripes: "Stripes";
    readonly Weave: "Weave";
    readonly Sample: "Sample";
    readonly Remap: "Remap";
    readonly Switch: "Switch";
    readonly Compare: "Compare";
    readonly Swizzle: "Swizzle";
  };
  export type Kind =
    | "UV"
    | "Time"
    | "Color"
    | "Value"
    | "Image"
    | "Noise"
    | "Cells"
    | "Checker"
    | "Rings"
    | "Gradient"
    | "Wave"
    | "Circle"
    | "Square"
    | "Transform"
    | "Mix"
    | "Add"
    | "Subtract"
    | "Multiply"
    | "Divide"
    | "Min"
    | "Max"
    | "Power"
    | "Sine"
    | "Abs"
    | "Invert"
    | "Contrast"
    | "Brightness"
    | "Threshold"
    | "Grayscale"
    | "Ramp"
    | "Red"
    | "Green"
    | "Blue"
    | "Alpha"
    | "Combine"
    | "Opacity"
    | "Clamp"
    | "Simplex"
    | "Perlin"
    | "Voronoi"
    | "FBM"
    | "Turbulence"
    | "RidgedNoise"
    | "CurlNoise"
    | "Polar"
    | "Twirl"
    | "Mirror"
    | "Repeat"
    | "Kaleidoscope"
    | "Distort"
    | "Flow"
    | "Fraction"
    | "Floor"
    | "Ceil"
    | "Round"
    | "Modulo"
    | "SquareRoot"
    | "Log"
    | "Exp"
    | "HSV"
    | "HueShift"
    | "Saturation"
    | "Levels"
    | "Curves"
    | "Posterize"
    | "Blur"
    | "GaussianBlur"
    | "Sharpen"
    | "EdgeDetect"
    | "Dilate"
    | "Erode"
    | "TileNoise"
    | "HeightNormal"
    | "ErodeAlpha"
    | "DilateAlpha"
    | "Over"
    | "Screen"
    | "Overlay"
    | "Bricks"
    | "Hexagon"
    | "Tiles"
    | "Stripes"
    | "Weave"
    | "Sample"
    | "Remap"
    | "Switch"
    | "Compare"
    | "Swizzle";
  export namespace Kind {
    type UV = "UV";
    type Time = "Time";
    type Color = "Color";
    type Value = "Value";
    type Image = "Image";
    type Noise = "Noise";
    type Cells = "Cells";
    type Checker = "Checker";
    type Rings = "Rings";
    type Gradient = "Gradient";
    type Wave = "Wave";
    type Circle = "Circle";
    type Square = "Square";
    type Transform = "Transform";
    type Mix = "Mix";
    type Add = "Add";
    type Subtract = "Subtract";
    type Multiply = "Multiply";
    type Divide = "Divide";
    type Min = "Min";
    type Max = "Max";
    type Power = "Power";
    type Sine = "Sine";
    type Abs = "Abs";
    type Invert = "Invert";
    type Contrast = "Contrast";
    type Brightness = "Brightness";
    type Threshold = "Threshold";
    type Grayscale = "Grayscale";
    type Ramp = "Ramp";
    type Red = "Red";
    type Green = "Green";
    type Blue = "Blue";
    type Alpha = "Alpha";
    type Combine = "Combine";
    type Opacity = "Opacity";
    type Clamp = "Clamp";
    type Simplex = "Simplex";
    type Perlin = "Perlin";
    type Voronoi = "Voronoi";
    type FBM = "FBM";
    type Turbulence = "Turbulence";
    type RidgedNoise = "RidgedNoise";
    type CurlNoise = "CurlNoise";
    type Polar = "Polar";
    type Twirl = "Twirl";
    type Mirror = "Mirror";
    type Repeat = "Repeat";
    type Kaleidoscope = "Kaleidoscope";
    type Distort = "Distort";
    type Flow = "Flow";
    type Fraction = "Fraction";
    type Floor = "Floor";
    type Ceil = "Ceil";
    type Round = "Round";
    type Modulo = "Modulo";
    type SquareRoot = "SquareRoot";
    type Log = "Log";
    type Exp = "Exp";
    type HSV = "HSV";
    type HueShift = "HueShift";
    type Saturation = "Saturation";
    type Levels = "Levels";
    type Curves = "Curves";
    type Posterize = "Posterize";
    type Blur = "Blur";
    type GaussianBlur = "GaussianBlur";
    type Sharpen = "Sharpen";
    type EdgeDetect = "EdgeDetect";
    type Dilate = "Dilate";
    type Erode = "Erode";
    type TileNoise = "TileNoise";
    type HeightNormal = "HeightNormal";
    type ErodeAlpha = "ErodeAlpha";
    type DilateAlpha = "DilateAlpha";
    type Over = "Over";
    type Screen = "Screen";
    type Overlay = "Overlay";
    type Bricks = "Bricks";
    type Hexagon = "Hexagon";
    type Tiles = "Tiles";
    type Stripes = "Stripes";
    type Weave = "Weave";
    type Sample = "Sample";
    type Remap = "Remap";
    type Switch = "Switch";
    type Compare = "Compare";
    type Swizzle = "Swizzle";
  }
  export type RGBA = Color | [number, number, number, number];
  export interface Options {
    channels?: string;
    gain?: number;
    bias?: number;
    jitter?: number;
    feather?: number;
    octaves?: number;
    persistence?: number;
    stagger?: number;
    offset?: [number, number];
    value?: number;
    scale?: number;
    speed?: number;
    color?: RGBA;
    end?: RGBA;
    image?: string;
    position?: [number, number];
  }
  export interface Node extends Options {
    readonly id: number;
    readonly kind: Kind;
    readonly inputs?: readonly (number | null)[];
  }
  export type Port =
    | "Vector"
    | "Low"
    | "High"
    | "UV"
    | "Offset X"
    | "Offset Y"
    | "A"
    | "B"
    | "Factor"
    | "Red"
    | "Green"
    | "Blue"
    | "Input";
  export const Port: EnumValues<Exclude<Port, "Offset X" | "Offset Y">> & {
    readonly OffsetX: "Offset X";
    readonly OffsetY: "Offset Y";
  };
  type NodeHelpers = {
    [K in Exclude<keyof typeof Kind, "Add"> | "Sum"]: (
      options?: Options,
    ) => number;
  };
  export interface Graph extends NodeHelpers {}
  export class Graph {
    SetOutput(id: number): this;
    constructor(size?: number);
    size: number;
    readonly nodes: readonly Node[];
    output: number;
    Add(kind: Kind, options?: Options): number;
    Connect(from: number, to: number, port?: Port | 0 | 1 | 2): this;
    Publish(name: string, output?: number): string;
    add(kind: Kind, options?: Options): number;
    connect(from: number, to: number, port?: Port | 0 | 1 | 2): this;
    publish(name: string, output?: number): string;
  }
}

declare namespace JSX {
  type Element = import("@engine/ui").Element;
  type ElementType = (props: any) => Element | Construct;
}
declare module "@engine/ui" {
  export type Blend =
    "Normal" | "Add" | "Multiply" | "Screen" | "Overlay" | "Difference";
  export const Blend: EnumValues<Blend>;
  export type StrokeMode = "Shape" | "Pixels";
  export const StrokeMode: EnumValues<StrokeMode>;
  export type Effect = "None" | "Grayscale" | "Sepia" | "Invert";
  export const Effect: EnumValues<Effect>;
  export type StrokeAlign = "Inner" | "Center" | "Outer";
  export const StrokeAlign: EnumValues<StrokeAlign>;
  export type Join = "Miter" | "Round" | "Bevel";
  export const Join: EnumValues<Join>;
  export type Cap = "Butt" | "Round" | "Square";
  export const Cap: EnumValues<Cap>;
  export type TextAlign = "Left" | "Center" | "Right";
  export const TextAlign: EnumValues<TextAlign>;
  export type VerticalAlign = "Top" | "Center" | "Bottom";
  export const VerticalAlign: EnumValues<VerticalAlign>;
  export type Align = "Start" | "Center" | "End" | "Stretch";
  export const Align: EnumValues<Align>;
  export type Justify =
    "Start" | "Center" | "End" | "SpaceBetween" | "SpaceAround";
  export const Justify: EnumValues<Justify>;
  export type Overflow = "Visible" | "Clip" | "Ellipsis";
  export const Overflow: EnumValues<Overflow>;
  export type Cursor = "Pointer" | "Text" | "Grab" | "Crosshair" | "Default";
  export const Cursor: EnumValues<Cursor>;
  export const Kind: {
    readonly Divider: "Divider";
    readonly VectorShape: "VectorShape";
    readonly AspectConstraint: "AspectConstraint";
    readonly SizeConstraint: "SizeConstraint";
    readonly VectorMask: "VectorMask";
    readonly BooleanGroup: "BooleanGroup";
    readonly ImageMask: "ImageMask";
    readonly TextSpace: "TextSpace";
    readonly Button: "Button";
    readonly UILayout: "UILayout";
    readonly ScrollableShape: "ScrollableShape";
    readonly Progress: "Progress";
    readonly TextInput: "TextInput";
    readonly Slider: "Slider";
    readonly Toggle: "Toggle";
    readonly Checkbox: "Checkbox";
    readonly Dropdown: "Dropdown";
    readonly HorizontalScroll: "HorizontalScroll";
  };
  export type Kind =
    | "Divider"
    | "VectorShape"
    | "AspectConstraint"
    | "SizeConstraint"
    | "VectorMask"
    | "BooleanGroup"
    | "ImageMask"
    | "TextSpace"
    | "Button"
    | "UILayout"
    | "ScrollableShape"
    | "Progress"
    | "TextInput"
    | "Slider"
    | "Toggle"
    | "Checkbox"
    | "Dropdown"
    | "HorizontalScroll";
  export namespace Kind {
    type Divider = "Divider";
    type VectorShape = "VectorShape";
    type AspectConstraint = "AspectConstraint";
    type SizeConstraint = "SizeConstraint";
    type VectorMask = "VectorMask";
    type BooleanGroup = "BooleanGroup";
    type ImageMask = "ImageMask";
    type TextSpace = "TextSpace";
    type Button = "Button";
    type UILayout = "UILayout";
    type ScrollableShape = "ScrollableShape";
    type Progress = "Progress";
    type TextInput = "TextInput";
    type Slider = "Slider";
    type Toggle = "Toggle";
    type Checkbox = "Checkbox";
    type Dropdown = "Dropdown";
    type HorizontalScroll = "HorizontalScroll";
  }
  export const Font: {
    readonly Inter: "Inter";
    readonly IBMPlexMono: "IBM Plex Mono";
    readonly SourceSerif4: "Source Serif 4";
    readonly GolosText: "Golos Text";
    readonly Roboto: "Roboto";
    readonly GoogleSans: "Google Sans";
    readonly Arimo: "Arimo";
    readonly BlackOpsOne: "Black Ops One";
    readonly ArchivoBlack: "Archivo Black";
    readonly JetBrainsMono: "JetBrains Mono";
    readonly Lora: "Lora";
    readonly Outfit: "Outfit";
    readonly Merriweather: "Merriweather";
    readonly Geist: "Geist";
    readonly Fraunces: "Fraunces";
    readonly Oswald: "Oswald";
    Asset(path: string): string;
  };
  export type Font =
    | "Archivo Black"
    | "JetBrains Mono"
    | "Lora"
    | "Outfit"
    | "Merriweather"
    | "Geist"
    | "Fraunces"
    | "Inter"
    | "IBM Plex Mono"
    | "Source Serif 4"
    | "Golos Text"
    | "Roboto"
    | "Google Sans"
    | "Arimo"
    | "Black Ops One"
    | "Oswald";
  export namespace Font {
    type Inter = "Inter";
    type IBMPlexMono = "IBM Plex Mono";
    type SourceSerif4 = "Source Serif 4";
    type GolosText = "Golos Text";
    type Roboto = "Roboto";
    type GoogleSans = "Google Sans";
    type Arimo = "Arimo";
    type BlackOpsOne = "Black Ops One";
    type ArchivoBlack = "Archivo Black";
    type JetBrainsMono = "JetBrains Mono";
    type Lora = "Lora";
    type Outfit = "Outfit";
    type Merriweather = "Merriweather";
    type Geist = "Geist";
    type Fraunces = "Fraunces";
    type Oswald = "Oswald";
  }
  export type Pair = [number, number];
  export type RGBA = Color | [number, number, number, number];
  export interface Fill {
    color: RGBA;
    end?: RGBA;
    radial?: boolean;
    angle?: number;
  }
  export interface Stroke {
    color: RGBA;
    width: number;
    align?: StrokeAlign;
    dash?: Pair;
    join?: Join;
    cap?: Cap;
  }
  export interface Shadow {
    color: RGBA;
    offset?: Pair;
    blur?: number;
    inner?: boolean;
  }
  export interface Span {
    text: string;
    color?: RGBA;
    size?: number;
    font?: string;
    weight?: number;
  }
  export function Append(
    canvas: Construct,
    parentId: string | null,
    element: Element,
  ): Element;
  export function OnChange(
    canvas: Construct,
    id: string,
    callback: (canvas: Construct, value: string | number) => void,
  ): () => void;
  export function Clear(canvas: Construct): void;
  export function Move(
    canvas: Construct,
    id: string,
    parentId: string | null,
    index?: number,
  ): void;
  export function Remove(canvas: Construct, id: string): boolean;
  export function Set(
    canvas: Construct,
    id: string,
    props: Omit<Props, "id">,
  ): Element;
  export function Animate(
    canvas: Construct,
    id: string,
    clip: import("@engine/animation").Clip<
      import("@engine/animation").UIChannel
    >,
  ): Animator;
  export function Tween(
    canvas: Construct,
    id: string,
    channel: import("@engine/animation").UIChannel,
    to: number,
    duration: number,
    easing?: import("@engine/animation").Easing,
  ): Animator;
  export interface Props {
    animation?: import("@engine/animation").Clip<
      import("@engine/animation").UIChannel
    >;
    strokeMode?: StrokeMode;
    verticalAlign?: VerticalAlign;
    tint?: [number, number, number];
    effect?: Effect;
    id?: string;
    x?: number;
    y?: number;
    width?: number;
    height?: number;
    color?: RGBA;
    stroke?: RGBA;
    strokeWidth?: number;
    strokeAlign?: StrokeAlign;
    miterLimit?: number;
    preset?: "Rectangle" | "Oval" | "Star" | "Ring";
    points?: [number, number][];
    handles?: [[number, number], [number, number]][];
    contours?: [number, number][][];
    inverse?: boolean;
    operation?: "Union" | "Subtract" | "Intersect";
    text?: string;
    font?: Font | string;
    visible?: boolean;
    locked?: boolean;
    disabled?: boolean;
    hitTest?: boolean;
    clip?: boolean;
    zIndex?: number;
    tabIndex?: number;
    anchor?: Pair;
    stretch?: [boolean, boolean];
    pivot?: Pair;
    rotation?: number;
    scale?: Pair;
    wrap?: boolean;
    padding?: [number, number, number, number];
    align?: Align;
    justify?: Justify;
    grow?: number;
    shrink?: number;
    minSize?: Pair;
    maxSize?: Pair;
    radius?: [number, number, number, number];
    opacity?: number;
    blend?: Blend;
    fills?: Fill[];
    strokes?: Stroke[];
    shadows?: Shadow[];
    blur?: number;
    weight?: number;
    lineHeight?: number;
    letterSpacing?: number;
    textAlign?: TextAlign;
    textWrap?: boolean;
    overflow?: Overflow;
    spans?: Span[];
    cursor?: Cursor;
    hoverColor?: RGBA;
    pressedColor?: RGBA;
    focusColor?: RGBA;
    disabledColor?: RGBA;
    options?: string[];
    placeholder?: string;
    onChange?: (canvas: Construct, value: string | number) => void;
    size?: number;
    image?: string;
    horizontal?: boolean;
    gap?: number;
    value?: number;
    onClick?: (canvas: Construct) => void;
  }
  export interface Element extends Props {
    kind: Kind;
    children?: Element[];
  }
  export interface CanvasData {
    width: number;
    height: number;
    children: Element[];
  }
  export type Component = (
    props?: Props & { children?: (Element | string | number)[] },
  ) => Element;
  export const Star: Component, Divider: Component, Ring: Component;
  export const BoxShape: Component,
    VectorShape: Component,
    AspectConstraint: Component,
    SizeConstraint: Component,
    VectorMask: Component,
    EllipseMask: Component,
    BooleanGroup: Component,
    ImageMask: Component,
    TextSpace: Component,
    Button: Component,
    UILayout: Component,
    ScrollableShape: Component,
    Ellipse: Component,
    Progress: Component,
    TextInput: Component,
    Slider: Component,
    Toggle: Component,
    Checkbox: Component,
    Dropdown: Component,
    HorizontalScroll: Component,
    Image: Component;
  export function Canvas(props: {
    name?: string;
    width?: number;
    height?: number;
    children?: Element[];
  }): Construct;
  export const Create: typeof create,
    Find: typeof find,
    OnClick: typeof onClick,
    Jsx: typeof jsx;
  export function jsx(
    kind: Component | Kind,
    props: Props | null,
    ...children: (Element | string | number)[]
  ): Element;
  export function create(
    name?: string,
    children?: Element[],
    width?: number,
    height?: number,
  ): Construct;
  export function find(canvas: Construct, id: string): Element | undefined;
  export function onClick(
    canvas: Construct,
    id: string,
    callback: (canvas: Construct) => void,
  ): () => void;
}

declare module "@engine/builtin/scheduler" {
  export type Cancel = () => void;
  export interface TaskOptions {
    owner?: Construct;
  }
  export function Defer(callback: () => void, options?: TaskOptions): Cancel;
  export function Delay(
    seconds: number,
    callback: () => void,
    options?: TaskOptions,
  ): Cancel;
  export function Every(
    seconds: number,
    callback: () => void,
    options?: TaskOptions,
  ): Cancel;
  export function Sleep(seconds: number, options?: TaskOptions): Promise<void>;
  export function Await(
    predicate: () => boolean,
    options?: TaskOptions,
  ): Promise<void>;
}

declare module "@engine/builtin/compression" {
  export function Compress(bytes: Uint8Array): Uint8Array;
  export function Decompress(bytes: Uint8Array, limit?: number): Uint8Array;
}

declare module "@engine/builtin/input" {
  export type EventKind =
    | "TouchDown"
    | "TouchMove"
    | "TouchUp"
    | "Down"
    | "Up"
    | "Connected"
    | "Disconnected"
    | "Axis"
    | "Move"
    | "Wheel"
    | "Text"
    | "Blur";
  export const EventKind: EnumValues<EventKind>;
  export type Touch = Readonly<{
    kind: "TouchDown" | "TouchMove" | "TouchUp";
    code: string;
    x: number;
    y: number;
    pressure: number;
  }>;
  export type Event =
    | Touch
    | Readonly<
        | { kind: "Down" | "Up" | "Connected" | "Disconnected"; code: string }
        | { kind: "Axis"; code: string; value: number }
        | { kind: "Move"; x: number; y: number; dx: number; dy: number }
        | { kind: "Wheel"; x: number; y: number }
        | { kind: "Text"; text: string }
        | { kind: "Blur" }
      >;
  export function BindAxis(
    name: string,
    negative: string,
    positive: string,
  ): void;
  export function Rebind(name: string, ...controls: string[]): void;
  export function SetCursor(locked: boolean, visible?: boolean): void;
  export let CursorLocked: boolean;
  export let CursorVisible: boolean;
  export function Rumble(
    id: string,
    low: number,
    high: number,
    durationMs: number,
  ): void;
  export function Bind(action: string, ...controls: string[]): void;
  export function IsDown(code: string): boolean;
  export function WasPressed(code: string): boolean;
  export function WasReleased(code: string): boolean;
  export function Axis(code: string, deadZone?: number): number;
  export function OnEvent(handler: (event: Event) => void): () => void;
  export const Gamepads: readonly string[];
  export const Pointer: readonly [number, number];
  export const Delta: readonly [number, number];
  export const Scroll: readonly [number, number];
  export const Text: string;
  export const Touches: readonly Touch[];
}

declare module "@engine/animation" {
  export type Channel =
    | "PositionX"
    | "PositionY"
    | "PositionZ"
    | "RotationX"
    | "RotationY"
    | "RotationZ"
    | "ScaleX"
    | "ScaleY"
    | "ScaleZ"
    | "TintR"
    | "TintG"
    | "TintB"
    | "Opacity";
  export const Channel: EnumValues<Channel>;
  export type UIChannel =
    | "x"
    | "y"
    | "width"
    | "height"
    | "rotation"
    | "opacity"
    | "value"
    | "size"
    | "scaleX"
    | "colorR"
    | "colorG"
    | "colorB"
    | "scaleY";
  export const UIChannel: EnumValues<UIChannel>;
  export type Interpolation = "Step" | "Linear" | "Smooth" | "Cubic";
  export const Interpolation: EnumValues<Interpolation>;
  export type Easing = "Linear" | "In" | "Out" | "InOut" | "Sine" | "Back";
  export const Easing: EnumValues<Easing>;
  export interface Key<C extends Channel | UIChannel = Channel | UIChannel> {
    channel: C;
    time: number;
    value: number;
    interpolation?: Interpolation;
    easing?: Easing | {Bezier:[number,number,number,number]};
    incoming?: number;
    outgoing?: number;
  }
  export interface Clip<C extends Channel | UIChannel = Channel | UIChannel> {
    name?: string;
    duration?: number;
    looping?: boolean;
    autoplay?: boolean;
    keys: readonly Key<C>[];
    events?: readonly { name: string; time: number }[];
  }
  export class Animator {
    constructor(target: Bone, clip?: Clip<Channel>);
    readonly EndTime: number;
    constructor(target: import("@engine/ui").Element, clip?: Clip<UIChannel>);
    readonly Target: Construct | import("@engine/ui").Element;
    readonly Time: number;
    readonly Clip: Readonly<Required<Clip>>;
    readonly Playing: boolean;
    Speed: number;
    Play(): this;
    Pause(): this;
    Stop(): this;
    Seek(seconds: number): this;
    Load(clip: Clip): this;
    Register(name: string, clip: Clip): this;
    PlayClip(name: string, seconds?: number): this;
    CrossFade(clip: Clip, seconds: number): this;
    OnLoop(fn: (player: Animator) => void): () => void;
    OnComplete(fn: (player: Animator) => void): () => void;
    OnEvent(name: string, fn: (time: number, player: Animator) => void): () => void;
    OnEvent(
      fn: (name: string, time: number, player: Animator) => void,
    ): () => void;
    Export(): string;
    Import(json: string): this;
  }
  export class Bone extends Construct {
    constructor(name?: string, parent?: Construct | null);
    readonly IsBone: true;
  }
  export class Skeleton extends Construct {
    constructor(name?: string);
    readonly IsSkeleton: true;
    readonly Bones: Bone[];
    AddBone(name: string, parent?: Construct, position?: Vec3): Bone;
    TrackIK(chain:Bone[], target:Vec3 | Construct, options?:{iterations?:number;tolerance?:number}):()=>void;
    SolveIK(
      chain: Bone[],
      target: Vec3,
      iterations?: number,
      tolerance?: number,
    ): number;
  }
  export function Get(
    target: Construct | import("@engine/ui").Element,
  ): Animator | undefined;
  export function Tween(
    target: Construct,
    channel: Channel,
    to: number,
    duration: number,
    easing?: Easing,
  ): Animator;
  export function Tween(
    target: import("@engine/ui").Element,
    channel: UIChannel,
    to: number,
    duration: number,
    easing?: Easing,
  ): Animator;
}
type Animator = import("@engine/animation").Animator;
type Bone = import("@engine/animation").Bone;
type Skeleton = import("@engine/animation").Skeleton;
declare const Animator: typeof import("@engine/animation").Animator;
declare const Bone: typeof import("@engine/animation").Bone;
declare const Skeleton: typeof import("@engine/animation").Skeleton;

declare module "@engine/web" {
  export const Method: {readonly [K in "GET"|"HEAD"|"POST"|"PUT"|"PATCH"|"DELETE"]:K};
  export const ResponseType: {readonly [K in "Text"|"Json"|"Bytes"]:K};
  export const SocketState: {readonly [K in "Connecting"|"Open"|"Closing"|"Closed"]:K};
  export const ErrorKind: {readonly [K in "Network"|"Cancelled"|"State"]:K};
  export class WebError extends Error { readonly kind:keyof typeof ErrorKind; }
  export interface RequestOptions {
    method?:keyof typeof Method;
    responseType?:keyof typeof ResponseType;
    headers?:Record<string,string>;
    body?:string;
  }
  export interface Response<T=unknown> {status:number;ok:boolean;headers:Record<string,string>;data:T}
  export function Request(url:string, options:RequestOptions & {responseType:"Bytes"}):Promise<Response<Uint8Array>>;
  export function Request<T=unknown>(url:string, options:RequestOptions & {responseType:"Json"}):Promise<Response<T>>;
  export function Request(url:string, options?:RequestOptions & {responseType?:"Text"}):Promise<Response<string>>;
  export function Request(url:string, options:RequestOptions):Promise<Response>;
  export class Socket {
    readonly State:keyof typeof SocketState;
    constructor(url:string);
    OnOpen(callback:()=>void):()=>void;
    OnMessage(callback:(data:string|Uint8Array)=>void):()=>void;
    OnClose(callback:(code:number,reason:string)=>void):()=>void;
    OnError(callback:(error:WebError)=>void):()=>void;
    Send(data:string|Uint8Array):void;
    Close(code?:number,reason?:string):void;
  }
  export function OpenURL(url:string):void;
}
declare const Web:typeof import("@engine/web");
