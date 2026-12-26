// Context-local services. Scene transitions reuse the isolate.
const removals = new Map();
let activeOwner = null,
  ownedCleanups = new WeakMap();
// Network jobs and their listeners can outlive a scene with their owners.
const networkCleanups = new WeakMap();
function trackCleanup(cancel, registry = ownedCleanups) {
  const owner = activeOwner;
  if (!owner) return cancel;
  if (!owner.Active && entityById.get(owner.Id) !== owner) {
    cancel();
    return () => {};
  }
  if (!registry.has(owner)) registry.set(owner, new Set());
  const set = registry.get(owner);
  const off = () => {
    set.delete(off);
    cancel();
  };
  set.add(off);
  return off;
}
function releaseOwner(e) {
  for (const registry of [ownedCleanups, networkCleanups]) {
    const set = registry.get(e);
    if (set) for (const off of set) off();
    registry.delete(e);
  }
}

function subscribe(map, e, fn) {
  if (entityById.get(e.Id) !== e || typeof fn !== "function")
    throw TypeError("Expected live construct and callback");
  if (!map.has(e)) map.set(e, new Set());
  const set = map.get(e);
  set.add(fn);
  return trackCleanup(() => set.delete(fn));
}
function emit(map, e, ...args) {
  const handlers = map.get(e);
  if (handlers) for (const fn of [...handlers]) if (handlers.has(fn)) dispatch(fn, ...args);
}
function removeTree(root) {
  if (entityById.get(root.Id) !== root) return;
  const tree = [root];
  for (const e of tree) tree.push(...e.Children);
  const removed = new Set(tree);
  // Detach the entire subtree before calling user code, including recursive removals.
  for (const e of tree) {
    e.Parent = null;
    owners.delete(e.Transform);
    entityById.delete(e.Id);
    listeners.get(e)?.clear();
    listeners.delete(e);
    if (usedCamera === e) usedCamera = null;
  }
  let write = 0;
  for (const e of entities) if (!removed.has(e)) entities[write++] = e;
  entities.length = write;
  for (const key of actions.keys()) if (!entityById.has(Number(key.split(":")[0]))) actions.delete(key);
  for (const [key, [a, b, hit]] of contacts) {
    if (!removed.has(a) && !removed.has(b)) continue;
    contacts.delete(key);
    notifyContact(a,b,"exit",hit);
  }
  const detached = scriptInstances.filter((s) => removed.has(s.entity));
  scriptInstances = scriptInstances.filter((s) => !removed.has(s.entity));
  for (const { instance } of detached) callScriptHook(instance, "OnScriptRemove");
  for (const e of tree.reverse()) {
    Scene.Emit('construct:removed', e);
    emit(removals, e, e);
    removals.delete(e);
    observers.delete(e);
    releaseOwner(e);
    for (const set of channels.get(e)?.values() ?? []) set.clear();
    channels.delete(e);
    e._mesh = null;
    e._body = null;
    e.InputBinding = null;
    e.AudioSource = null;
    e.Canvas = null;
    e.Terrain = null;
    if(e instanceof ParticleSystem)e._callbacks.clear();
    e.Scripts = [];
  }
}

function applySpatialComponents(entity, components) {
  const { billboard, decal, curve } = components;
  if(entity.IsParticleSystem && components.particles)Object.assign(entity,components.particles);
  entity.Properties = Object.assign(Object.create(null), components.properties);
  entity.IsFolder = !!components.folder;
  entity.AudioSource = components.audio ?? null;
  entity.InputBinding = components.input_binding ?? null;
  entity.Terrain = terrainData(components.terrain);
  entity.IsBillboard = !!billboard;
  entity.IsDecal = !!decal;
  entity.Persistent=components.persistent??false;
  entity.Light=components.light?{...components.light,color:new Color(...components.light.color)}:null;
  entity.Instances=components.instances?.map(t=>new Transform(t.position,t.rotation,t.scale))??null;
  entity.Queryable=components.queryable ?? true;
  entity.Layer=components.layer ?? 0;
  Object.assign(entity.ProjectionBox,components.projection);
  entity.Curve = curve ? new BezierCurveData(curve.points, curve.range,curve.kind) : null;
}

class BezierCurveData {
  constructor(
    points = [
      [-2, 0, 0],
      [-1, 2, 0],
      [1, 2, 0],
      [2, 0, 0],
    ],
    range = [0, 1], kind="Bezier",
  ) {
    if(Array.isArray(points))points=points.map(vectorArray);
    if (
      !Array.isArray(points) ||
      points.length !== 4 ||
      !points.every((p) => Array.isArray(p) && p.length === 3 && p.every(Number.isFinite)) ||
      !Array.isArray(range) ||
      range.length !== 2 ||
      !range.every(Number.isFinite) ||
      range[0] >= range[1]
    )
      throw RangeError("Expected four XYZ points and increasing range");
    this.points = points.map((p) => [...p]);
    this.range = [...range];
    this.kind = kind;
  }
  parameterAt(progress,scale=[1,1,1]) {
    if(!Number.isFinite(progress)) throw RangeError("Expected finite progress");
    const [a,b]=this.range;
    if(progress<=0)return a;
    if(progress>=1)return b;
    // Recompute after direct edits to the points, range or world scale.
    const steps=this.kind==="Polyline"?3:192;
    const lengths=[0];
    let last=vectorArray(this.Sample(a));
    for(let i=1;i<=steps;i++){
      const next=vectorArray(this.Sample(a+(b-a)*i/steps));
      lengths.push(lengths[i-1]+Math.hypot(...next.map((x,j)=>(x-last[j])*scale[j])));
      last=next;
    }
    const target=progress*lengths[steps];
    if(target===0)return a;
    const i=lengths.findIndex(d=>d>=target);
    return a+(b-a)*(i-1+(target-lengths[i-1])/(lengths[i]-lengths[i-1]))/steps;
  }
  SampleProgress(progress){return this.Sample(this.parameterAt(progress));}
  Sample(value) {
    if (!Number.isFinite(value)) throw RangeError("Expected a finite curve parameter");
    const [a, b] = this.range;
    const t = Math.max(0, Math.min(1, (value - a) / (b - a))),
      s = 1 - t;
    const [p, q, r, u] = this.points;
    if(this.kind==="Circle") {
      const angle=t*2*Math.PI;
      return new Vector3(...p.map((x,i)=>x+(q[i]-x)*Math.cos(angle)+(r[i]-x)*Math.sin(angle)));
    }
    if(this.kind==="Polyline"){
      const k=Math.min(2,Math.floor(t*3));
      return new Vector3(...this.points[k].map((x,i)=>x+(this.points[k+1][i]-x)*(t*3-k)));
    }
    return new Vector3(
      ...p.map((x, i) => s ** 3 * x + 3 * s * s * t * q[i] + 3 * s * t * t * r[i] + t ** 3 * u[i]),
    );
  }
}

const tasks = new Set();
function schedule(seconds, fn, repeat = false, {owner=activeOwner}={}, aborted) {
  if (!Number.isFinite(seconds) || seconds < 0 || typeof fn !== "function")
    throw TypeError("Expected nonnegative seconds and a callback");
  const task = { due: uptime + seconds, fn, repeat, seconds };
  tasks.add(task);
  const previous=activeOwner;
  activeOwner=owner;
  try{
    task.cancel=trackCleanup(()=>{if(tasks.delete(task))aborted?.(new Error("Task owner removed or scene unloaded"))});
  }finally{activeOwner=previous}
  task.complete=()=>{ tasks.delete(task);task.cancel() };
  return task.cancel;
}
function runTasks() {
  for (const task of [...tasks]) {
    if (!tasks.has(task) || task.due > uptime) continue;
    if (task.repeat) task.due = uptime + task.seconds;
    else task.complete();
    dispatch(task.fn);
  }
}
const Schedule = Object.freeze({
  Defer: (fn,opts) => schedule(0,fn,false,opts),
  Delay: (seconds,fn,opts) => schedule(seconds,fn,false,opts),
  Every: (seconds,fn,opts) => schedule(seconds,fn,true,opts),
  Sleep: (seconds,opts) => new Promise((resolve,reject)=>schedule(seconds,resolve,false,opts,reject)),
  Await(predicate,opts) {
    return new Promise((resolve,reject)=>{
      const cancel=schedule(0,()=>{
        try{if(predicate()){resolve();cancel()}}
        catch(error){reject(error);cancel()}
      },true,opts,reject);
    });
  },
});

// PackBits-style byte packets. High bit marks a run, low seven bits encode length minus one.
const Compression = Object.freeze({
  Compress(bytes) {
    if (!(bytes instanceof Uint8Array)) throw TypeError("Expected Uint8Array");
    const out = [];
    let start = 0;
    function flush(end) {
      while (start < end) {
        const n = Math.min(128, end - start);
        out.push(n - 1, ...bytes.subarray(start, start + n));
        start += n;
      }
    }
    for (let i = 0; i < bytes.length;) {
      let n = 1;
      while (n < 128 && bytes[i + n] === bytes[i]) n++;
      if (n >= 3) {
        flush(i);
        out.push(127 + n, bytes[i]);
        start = i + n;
      }
      i += n;
    }
    flush(bytes.length);
    return Uint8Array.from(out);
  },
  Decompress(bytes, limit = 67108864) {
    if (!(bytes instanceof Uint8Array) || !Number.isSafeInteger(limit) || limit < 0)
      throw TypeError("Expected Uint8Array and nonnegative byte limit");
    function unpack(out) {
      let size = 0;
      for (let i = 0; i < bytes.length;) {
        const header = bytes[i++],
          n = 1 + (header & 127),
          run = header >= 128;
        if (i + (run ? 1 : n) > bytes.length || size + n > limit)
          throw RangeError("Truncated packet or decompression limit exceeded");
        if (out) {
          if (run) out.fill(bytes[i], size, size + n);
          else out.set(bytes.subarray(i, i + n), size);
        }
        size += n;
        i += run ? 1 : n;
      }
      return size;
    }
    const out = new Uint8Array(unpack(null));
    unpack(out);
    return out;
  },
});

const gamepads = new Set();
const held = new Set(),
  pressed = new Set(),
  released = new Set();
const axes = new Map(),
  touches = new Map(),
  bindings = new Map(),
  inputHandlers = new Set();
let pointer = [0, 0],
  delta = [0, 0],
  scroll = [0, 0],
  inputText = "";
const matches = (set, key) =>
  (bindings.get(key) ?? [key]).some((k) => set.has(k)) ||
  entities.some(
    (e) =>
      e.InputBinding?.action === key && e.Active && e.InputBinding.controls.some((k) => set.has(k)),
  );
const axisBindings=new Map();
let cursorLocked=false,cursorVisible=true;
const rumble=[];
const Input = Object.freeze({EventKind:enumOf(["TouchDown","TouchMove","TouchUp","Down","Up","Connected","Disconnected","Axis","Move","Wheel","Text","Blur"]),
  BindAxis(action,negative,positive){
    axisBindings.set(action,[negative,positive]);
  },
  Rebind(action,...controls){
    const data=storeData();
    writeSave({...data,bindings:{...data.bindings,[action]:controls}});
    bindings.set(action,controls);
  },
  SetCursor(locked,visible=!locked){cursorLocked=!!locked;cursorVisible=!!visible},
  get CursorLocked(){return cursorLocked},
  set CursorLocked(v){cursorLocked=!!v},
  get CursorVisible(){return cursorVisible},
  set CursorVisible(v){cursorVisible=!!v},
  Rumble(id,low,high,ms){
    if(!/^Pad\.\d+$/.test(id)||![low,high].every(x=>Number.isFinite(x)&&x>=0&&x<=1)||!Number.isInteger(ms)||ms<0||ms>60000)throw RangeError("Invalid rumble parameters");
    rumble.push([Number(id.slice(4)),Math.round(65535*low),Math.round(65535*high),ms]);
  },
  Bind(action, ...controls) {
    const saved=storeData().bindings;
    bindings.set(action,saved&&Object.hasOwn(saved,action)?saved[action]:controls);
  },
  IsDown: (key) => matches(held, key),
  WasPressed: (key) => matches(pressed, key),
  WasReleased: (key) => matches(released, key),
  Axis(key, deadZone = 0.12) {
    const composite=axisBindings.get(key);
    if(composite)return Number(matches(held,composite[1]))-Number(matches(held,composite[0]));
    const v = axes.get(key) ?? 0;
    return Math.abs(v) <= deadZone ? 0 : v;
  },
  get Gamepads() {
    return [...gamepads];
  },
  get Pointer() {
    return [...pointer];
  },
  get Delta() {
    return [...delta];
  },
  get Scroll() {
    return [...scroll];
  },
  get Text() {
    return inputText;
  },
  get Touches() {
    return [...touches.values()];
  },
  OnEvent(fn) {
    inputHandlers.add(fn);
    return trackCleanup(() => inputHandlers.delete(fn));
  },
});
function readInput(events) {
  pressed.clear();
  released.clear();
  delta = [0, 0];
  scroll = [0, 0];
  inputText = "";
  for (const event of events) {
    const { kind, code, x, y } = Object.freeze(event);
    if (kind === "Connected") gamepads.add(code);
    if (kind === "Disconnected") gamepads.delete(code);
    if (kind === "Down" && !held.has(code)) {
      pressed.add(code);
      held.add(code);
    }
    if (kind === "Up" && held.delete(code)) released.add(code);
    if (kind === "Axis") axes.set(code, event.value);
    if (kind === "Move") {
      pointer = [x, y];
      delta[0] += event.dx;
      delta[1] += event.dy;
    }
    if (kind === "Wheel") {
      scroll[0] += x;
      scroll[1] += y;
    }
    if (kind === "Text") inputText += event.text;
    if (kind === "TouchDown" || kind === "TouchMove") touches.set(code, event);
    if (kind === "TouchUp") touches.delete(code);
    if (kind === "Blur" || kind === "Disconnected") {
      const affected = (key) => kind === "Blur" || key.startsWith(code + ".");
      for (const key of held)
        if (affected(key)) {
          held.delete(key);
          released.add(key);
        }
      for (const key of axes.keys()) if (affected(key)) axes.delete(key);
      if (kind === "Blur") touches.clear();
    }
    for (const fn of [...inputHandlers]) dispatch(fn, event);
  }
}
function resetServices() {
  for(const task of tasks)task.cancel();
  // Connected devices belong to the Play session. Disconnect events remove them.
  for (const collection of [removals, tasks, held, axes, touches, bindings, inputHandlers])
    collection.clear();
  pointer = [0, 0];axisBindings.clear();cursorLocked=false;cursorVisible=true;rumble.length=0;
  for(const [name,keys] of Object.entries(storeData().bindings??{}))bindings.set(name,keys);
  readInput([]);
}
