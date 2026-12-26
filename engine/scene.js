// Installed inside the runtime closure, once per V8 context.
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const advance = (p, d, t) => [p[0] + d[0] * t, p[1] + d[1] * t, p[2] + d[2] * t];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
function unit(v) {
  const length = Math.hypot(...v);
  if (!length || !Number.isFinite(length)) throw new RangeError("Expected a finite nonzero direction");
  return v.map((x) => x / length);
}
function worldVertices(entity) {
  const { Position: p, Rotation: r, Scale: s } = entity.Transform;
  const [sx, sy, sz] = vectorArray(r).map(Math.sin);
  const [cx, cy, cz] = vectorArray(r).map(Math.cos);
  return entity.Mesh.Vertices.map((v) => {
    const x = v.X * s.X,
      y = v.Y * s.Y,
      z = v.Z * s.Z;
    const a = x * cy + z * sy,
      b = z * cy - x * sy,
      c = y * cx - b * sx;
    return [p.X + a * cz - c * sz, p.Y + a * sz + c * cz, p.Z + y * sx + b * cx];
  });
}

// Sweep against face interiors, edge cylinders and vertex spheres in world space.
// Projecting out the edge direction reduces both curved tests to a quadratic.
function castMesh(origin, direction, radius, limit, entity, points, indices) {
  const o = vectorArray(origin),
    d = unit(vectorArray(direction));
  if (!o.every(Number.isFinite) || !(limit >= 0) || !Number.isFinite(radius) || radius < 0)
    throw new RangeError("Invalid cast origin, radius or distance");
  let hit = null;
  {
    function record(t, point, n) {
      if (!(t >= 0 && t <= limit)) return;
      limit = t;
      hit = {
        Entity: entity,
        Distance: t,
        Position: new Vector3(...point),
        Normal: new Vector3(...n),
      };
    }
    function curved(a, e) {
      const w = sub(o, a),
        len = dot(e, e);
      const u = len ? dot(w, e) / len : 0,
        v = len ? dot(d, e) / len : 0;
      const m = advance(w, e, -u),
        k = advance(d, e, -v);
      const A = dot(k, k),
        B = dot(k, m),
        C = dot(m, m) - radius * radius;
      const det = B * B - A * C;
      if (C > 0 && (det < 0 || A < 1e-14)) return;
      const t = C <= 0 ? 0 : (-B - Math.sqrt(det)) / A;
      const h = u + v * t;
      if (!(t >= 0 && t <= limit && h >= 0 && h <= 1)) return;
      const point = advance(a, e, h),
        n = sub(advance(o, d, t), point);
      record(t, point, dot(n, n) > 1e-16 ? unit(n) : d.map((x) => -x));
    }
    for (let i = 0; i < indices.length; i += 3) {
      const a = points[indices[i]],
        b = points[indices[i + 1]],
        c = points[indices[i + 2]];
      const edges = [
        [a, sub(b, a)],
        [b, sub(c, b)],
        [c, sub(a, c)],
      ];
      const raw = cross(edges[0][1], sub(c, a));
      if (dot(raw, raw) < 1e-20) continue;
      const n = unit(raw),
        dist = dot(sub(o, a), n),
        speed = dot(d, n);
      const side = dist < 0 ? -1 : 1;
      const overlap = radius > 0 && Math.abs(dist) <= radius;
      const t = overlap ? 0 : (side * radius - dist) / speed;
      if (t >= 0 && t <= limit && (overlap || Math.abs(speed) > 1e-10)) {
        const point = advance(advance(o, d, t), n, overlap ? -dist : -side * radius);
        if (edges.every(([p, e]) => dot(cross(e, sub(point, p)), n) >= -1e-8))
          record(
            t,
            point,
            n.map((x) => x * side),
          );
      }
      if (radius > 0)
        for (const [p, e] of edges) {
          curved(p, e);
          curved(p, [0, 0, 0]);
        }
    }
  }
  return hit;
}

const decodedAssets = new Map();
let usedCamera = null;
let resolution = Object.freeze({ Width: 1, Height: 1 });
let renderResolution = null;
let timeScale=1,paused=false;
let uptime = 0,
  streaming = true,
  allocated = 0;
const allocations = new Map();

// Read a fresh project record for writes, and publish only complete JSON.
let dataCache;
function dataStore(local) {
  function bucket(){return local ? "scene:"+sceneName : "global";}
  function read(){return JSON.parse(__projectIO("dataRead",""));}
  function change(key,value,remove){
    if(typeof key!=="string"||!key)throw TypeError("Expected a non-empty data key");
    const all=read(), name=bucket(), values={...all[name]};
    if(remove)delete values[key];
    else{
      const json=JSON.stringify(value,(_,v)=>{
        if(typeof v==="number"&&!Number.isFinite(v)||["undefined","function","symbol"].includes(typeof v))
          throw TypeError("Expected a JSON value");
        return v;
      });
      Object.defineProperty(values,key,{value:JSON.parse(json),enumerable:true});
    }
    const next={...all,[name]:values};
    __projectIO("dataWrite",JSON.stringify(next));
    dataCache=next;
  }
  function Get(key,fallback=null){
    const values=(dataCache??=read())[bucket()];
    if(!values||!Object.hasOwn(values,key))return fallback;
    const value=values[key];
    return value && typeof value==="object"?JSON.parse(JSON.stringify(value)):value;
  }
  return Object.freeze(Object.assign(Get,{Get,Set:(k,v)=>change(k,v,false),Remove:k=>change(k,null,true)}));
}
const projectData=Object.freeze({FromGlobal:dataStore(false),FromLocal:dataStore(true)});
let osCommands={};
const OS=Object.freeze({
  GetInfo(){return JSON.parse(__projectIO("os",""));},
  UnixTime(){return Date.now()/1000;},
  MonotonicTime(){return __now()/1000;},
  GetWindowInfo(){return JSON.parse(__projectIO("window",""));},
  DateTime(seconds=Date.now()/1000,utc=false){
    const d=new Date(seconds*1000);
    if(!Number.isFinite(seconds)||!Number.isFinite(d.getTime()))throw RangeError("Invalid date");
    const part=k=>d["get"+(utc?"UTC":"")+k]();
    return {year:part("FullYear"),month:part("Month")+1,day:part("Date"),weekday:part("Day"),
      hour:part("Hours"),minute:part("Minutes"),second:part("Seconds"),offsetMinutes:utc?0:-d.getTimezoneOffset()};
  },
  SetWindowSize(width,height){
    if(!Number.isInteger(width)||!Number.isInteger(height)||width<720||height<480||width>7680||height>4320)
      throw RangeError("Expected a window between 720x480 and 7680x4320");
    osCommands.size=[width,height];
  },
  SetFullscreen(enabled){
    if(typeof enabled!=="boolean") throw TypeError("Expected a boolean");
    osCommands.fullscreen=enabled;
  },
  SetWindowTitle(title){
    if(typeof title!=="string"||title.length>256||title.includes("\0"))throw TypeError("Invalid window title");
    osCommands.title=title;
  },
  CopyText(text){
    if(typeof text!=="string"||text.length>1048576||text.includes("\0"))throw TypeError("Invalid clipboard text");
    osCommands.clipboard=text;
  },
});
function takeCommands(){const result=osCommands;osCommands={};return result;}
const Scene = Object.freeze({
  Data: projectData,
  ...events,
  ...searches,
  get Name() {
    return sceneName;
  },
  get Parameters() {
    return incoming?.params ?? null;
  },
  Instantiate(path,options){
    return instantiate(JSON.parse(__projectIO("prefab",path)),options)[0];
  },
  LoadAdditive(name,options){
    return instantiate(JSON.parse(__projectIO("additive",name)),options);
  },
  Switch(name, params = null) {
    if (!name || typeof name !== "string") throw Error("Expected scene name");
    pendingSwitch = JSON.parse(JSON.stringify({ name, params, switched: true }));
  },
  OnSceneSwitched(callback) {
    switches.add(callback);
    return trackCleanup(() => switches.delete(callback));
  },
  get Entities() {
    return entities.slice();
  },
  get UsedCamera() {
    return usedCamera;
  },
  set UsedCamera(value) {
    if (value !== null && (!(value instanceof Camera) || !entities.includes(value)))
      throw new TypeError("UsedCamera expects a camera in this scene or null");
    usedCamera = value;
  },
  get RenderResolution() {
    return renderResolution ?? resolution;
  },
  SetRenderResolution(Width, Height) {
    if (![Width, Height].every(n => Number.isInteger(n) && n >= 1 && n <= 4096))
      throw new RangeError("Render width and height must be integers from 1 to 4096 pixels");
    renderResolution = Object.freeze({ Width, Height });
  },
  ResetRenderResolution() {
    renderResolution = null;
  },
  get TimeScale(){return timeScale},
  set TimeScale(v){if(!Number.isFinite(v)||v<0)throw RangeError("TimeScale must be finite and nonnegative");timeScale=v},
  get Paused(){return paused},
  set Paused(v){paused=!!v},
  get Uptime() {
    return uptime;
  },
  get AssetStreaming() {
    return streaming;
  },
  set AssetStreaming(enabled) {
    streaming = Boolean(enabled);
    if (!streaming) for (const key of assetMeshes.keys()) meshSource(key);
    else decodedAssets.clear();
  },
  get Memory() {
    return allocated;
  },
  AllocateMemory(bytes) {
    if (!Number.isSafeInteger(bytes) || bytes < 0 || allocated + bytes > 268435456)
      throw new RangeError("Scene memory budget is 256 MiB");
    const buffer = new Uint8Array(bytes);
    allocations.set(buffer, bytes);
    allocated += bytes;
    return buffer;
  },
  FreeMemory(buffer) {
    if (!allocations.has(buffer)) throw new Error("Unknown scene allocation");
    allocated -= allocations.get(buffer);
    allocations.delete(buffer);
  },
});

function meshSource(key) {
  const raw = assetMeshes.get(key);
  if (typeof raw !== "string") return raw;
  const cached = decodedAssets.get(key);
  const data = (cached instanceof WeakRef ? cached.deref() : cached) ?? JSON.parse(raw);
  decodedAssets.set(key, streaming ? new WeakRef(data) : data);
  return data;
}

class Camera extends Construct {
  TargetSize=null;
  RenderToTexture(width=512,height=width){
    if(![width,height].every(x=>Number.isInteger(x)&&x>=1&&x<=2048))throw RangeError("Invalid camera texture dimensions");
    if(!this.TargetSize && entities.filter(e=>e.IsCamera&&e.TargetSize).length>=4)throw Error('At most four camera textures');
    this.TargetSize=[width,height];
    return "runtime:camera:"+this.Id+".ahimage";
  }
  Near=0.1;
  Far=1000;
  OrthographicSize=0;
  #fov = 45;
  #mode = "Perspective";
  #frozen = null;
  constructor(name = "Camera", id = null) {
    super(name, null, true, id);
  }
  get Mesh() {
    return null;
  }
  set Mesh(_) {
    throw new TypeError("Cameras cannot hold geometry");
  }
  get FieldOfView() {
    return this.#fov;
  }
  set FieldOfView(degrees) {
    if (!Number.isFinite(degrees) || degrees < 1 || degrees > 179)
      throw new RangeError("FieldOfView must be 1 to 179 degrees");
    this.#fov = degrees;
  }
  get PerspectiveMode() {
    return this.#mode;
  }
  set PerspectiveMode(mode) {
    if (mode !== "Perspective" && mode !== "Orthographic")
      throw new RangeError("Unknown camera projection");
    this.#mode = mode;
  }
  get ScreenResolution() {
    return this.TargetSize?Object.freeze({Width:this.TargetSize[0],Height:this.TargetSize[1]}):resolution;
  }
  get Frozen() {
    return this.#frozen !== null;
  }
  set Frozen(value) {
    this.#frozen = value ? (this.#frozen ?? this.view()) : null;
  }
  restoreView(camera){
    this.#frozen=null;
    if(camera.frozen){
      this.#frozen=this.view();
      if(camera.position)this.#frozen.position=[...camera.position];
      if(camera.rotation)this.#frozen.rotation=[...camera.rotation];
    }
  }
  view() {
    return (
      this.#frozen ?? {
        fov: this.FieldOfView,near:this.Near,far:this.Far,orthographic_size:this.OrthographicSize,
        mode: this.PerspectiveMode,
        position: vectorArray(this.Transform.Position),
        rotation: vectorArray(this.Transform.Rotation),
      }
    );
  }
}

installCamera(Camera);
class MeshConstruct extends Construct {
  constructor(name, mesh, id = null) {
    super(name, mesh, false, id);
  }
  get Mesh() {
    return this._mesh;
  }
  set Mesh(mesh) {
    if (!(mesh instanceof GeometryMesh)) throw new TypeError("Expected Geometry.Mesh");
    this._mesh = mesh;
    this.Primitive = mesh.Primitive;
  }
}
function applyAppearance(entity, state) {
  const a=state.appearance;
  if(a.submeshes?.length&&entity.Mesh)entity.Mesh.SetSubmeshes(a.submeshes);
  entity.Visible=a.visible??true;if(!entity.IsParticleSystem)entity.Opacity=a.opacity??1;
  entity.RenderLayer=a.render_layer??0;entity.RenderOrder=a.render_order??0;
  entity.CastShadow=a.cast_shadow??true;entity.ReceiveShadow=a.receive_shadow??true;
  entity.ColorTint = new Color(...a.tint);
  if (state.appearance.material?.endsWith(".ahimage")) entity.Texture = state.appearance.material;
  else entity.Material = state.appearance.material;
  if (entity.IsCamera) {
    entity.TargetSize=state.camera.target??null;
    entity.Near=state.camera.near??0.1;entity.Far=state.camera.far??1000;
    entity.OrthographicSize=state.camera.orthographic_size??0;
    entity.FieldOfView = state.camera.fov;
    entity.PerspectiveMode = state.camera.mode;
    entity.restoreView(state.camera);
    if (state.camera.active) Scene.UsedCamera = entity;
  }
}
