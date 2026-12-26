const enumOf = (keys) => Object.freeze(Object.fromEntries(keys.map((k) => [k, k])));
const Component = Object.freeze({
  Bone:"bone",Skeleton:"skeleton",Animator:"animator",Mesh: "mesh",
  Transform: "transform",
  Camera: "camera",
  ParticleSystem:"particles",Light:"light",Body: "body", RigidBody:"rigidBody", Dynamic:"dynamic",
  Canvas: "canvas",
  Group: "group",
  Folder: "folder",
  InputBinding: "inputBinding",
  AudioSource: "audio",
  Terrain: "terrain",
  Curve: "curve",
  Decal: "decal",
  Billboard: "billboard",
});
const Projection = enumOf(["Perspective", "Orthographic"]);
function hasComponent(e, type) {
  const key = Object.keys(Component).find((k) => Component[k] === type);
  return !!key && !!(e["Is" + key] ?? e[key]);
}
function scopeOf(owner) {
  if (owner === Scene) return entities.filter(e=>e.Queryable);
  const all = owner.Children;
  for (const e of all) all.push(...e.Children);
  return all.filter(e=>e.Queryable);
}
function matchesProperty(e, name, value) {
  return Object.hasOwn(e.Properties, name) &&
    (value === undefined || e.Properties[name] === value);
}
const observers = new Map();
let channels = new WeakMap();
function listen(owner, key, fn, once, {priority=0,filter}={}) {
  if (!Number.isFinite(priority) || (filter!==undefined && typeof filter!=="function"))
    throw TypeError("Expected finite priority and optional event predicate");
  if (typeof key !== "string" || !key || typeof fn !== "function")
    throw TypeError("Expected event name and handler");
  if (!channels.has(owner)) channels.set(owner, new Map());
  const map = channels.get(owner);
  if (!map.has(key)) map.set(key, new Set());
  const set = map.get(key);
  const cancel = () => {
    set.delete(handler);
    if (!set.size && map.get(key) === set) map.delete(key);
  };
  const subscriber = activeOwner;
  const handler = (payload,source) => {
    const previous = activeOwner;
    activeOwner = subscriber;
    try {
      if (filter && !filter(payload,source)) return;
      if (once) off();
      fn(payload,source);
    } finally { activeOwner = previous; }
  };
  handler.priority = priority;
  set.add(handler);
  const off = trackCleanup(cancel);
  return off;
}
const events = {
  On(key, fn, options) { return listen(this,key,fn,false,options); },
  Once(key, fn, options) { return listen(this,key,fn,true,options); },
  ListenerCount(key) { return channels.get(this)?.get(key)?.size ?? 0; },
  Emit(key,payload) { deliver(this,key,payload,this); },
  Bubble(key,payload) {
    const path = [];
    for (let e=this; e && e!==Scene; e=e.Parent) path.push(e);
    path.push(Scene);
    for (const owner of path) deliver(owner,key,payload,this);
  },
  Broadcast(key,payload,query={}) {
    const recipients = this.Query(query);
    deliver(this,key,payload,this);
    for (const e of recipients) if (e.IsAlive) deliver(e,key,payload,this);
  },
};
function deliver(owner,key,payload,source) {
  const set = channels.get(owner)?.get(key);
  if (!set) return;
  for (const handler of [...set].sort((a,b)=>b.priority-a.priority))
    if (set.has(handler)) dispatch(handler,payload,source);
}
const searches = {
  FindById(id) {
    if(this!==Scene)return this.FindFirst(e=>e.Id===id);
    const e=entityById.get(id); return e?.Queryable?e:null;
  },
  FindFirst(predicate) {
    return scopeOf(this).find(predicate) ?? null;
  },
  FindByName(name) {
    return this.FindFirst((e) => e.Name === name);
  },
  FindByAnnotation(name,value) { return this.FindByProperty(name,value); },
  FindAllByAnnotation(name,value) { return this.FindAllByProperty(name,value); },
  FindByProperty(name, value) {
    return this.FindFirst((e) => matchesProperty(e, name, value));
  },
  FindAllByProperty(name, value) {
    return scopeOf(this).filter((e) => matchesProperty(e, name, value));
  },
  Query({ annotations = {}, properties = annotations, layer, component, group, active, name } = {}) {
    const criteria = Object.entries(properties);
    return scopeOf(this).filter(
      (e) =>
        (layer===undefined || layer===e.Layer) && criteria.every(([key, value]) => matchesProperty(e, key, value)) &&
        (component === undefined || hasComponent(e, component)) &&
        (active === undefined || e.Active === active) &&
        (name === undefined || e.Name === name) &&
        (group === undefined || (typeof group === "boolean" ? e.IsGroup === group : inGroup(e, group))),
    );
  },
  FindInRadius(p, r) {
    if (!(r >= 0)) throw RangeError("Invalid radius");
    return scopeOf(this).filter((e) => !e.IsFolder && e.Transform.Position.DistanceSquared(p) <= r * r);
  },
  RaycastAny(o, d, options) {
    return Physics.Raycast(o, d, { ...options, root: this }) !== null;
  },
  OverlapsSphere(p, r, options) {
    return Physics.OverlapSphere(p, r, { ...options, root: this }).length > 0;
  },
  OverlapsBox(p, h, options) {
    return Physics.OverlapBox(p, h, { ...options, root: this }).length > 0;
  },
};
function inGroup(e, group) {
  for (let p = e.Parent; p; p = p.Parent)
    if (p === group || p.Id === group || p.Name === group) return true;
  return false;
}
Object.assign(Construct.prototype, events, searches, {
  Observe(property, fn) {
    if (typeof fn !== "function" || typeof property !== "string" || !entityById.has(this.Id))
      throw TypeError("Expected property and callback");
    const read = () => property.split(".").reduce((o, k) => o?.[k], this);
    const initial = read();
    const entry = { fn, read, value: initial, key: observationKey(initial) };
    if (!observers.has(this)) observers.set(this, new Set());
    const set = observers.get(this);
    set.add(entry);
    return trackCleanup(() => {
      set.delete(entry);
      if (!set.size) observers.delete(this);
    });
  },
});
function observationKey(v) {
  if (v instanceof Construct || v instanceof GeometryMesh) return v;
  if (Array.isArray(v) && v.every((item) => item instanceof Construct))
    return v.map((e) => e.Id).join(",");
  return v && typeof v === "object" ? JSON.stringify(v) : v;
}
function pollObservers() {
  for (const [owner, set] of observers)
    for (const entry of [...set]) {
      if (!observers.has(owner) || !set.has(entry)) continue;
      const v = entry.read(),
        key = observationKey(v);
      if (key !== entry.key) {
        const old = entry.value;
        entry.key = key;
        entry.value = v;
        dispatch(entry.fn, v, old);
      }
    }
}
class Random {
  constructor(seed = 0) {
    this.SetSeed(seed);
  }
  SetSeed(seed) {
    if (!Number.isFinite(seed)) throw RangeError("Invalid seed");
    this.state = seed >>> 0;
  }
  Next() {
    let t = (this.state = (this.state + 0x6d2b79f5) >>> 0);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }
  Range(min, max) {
    if (!(Number.isFinite(min) && Number.isFinite(max) && max >= min))
      throw RangeError("Invalid range");
    return min + (max - min) * this.Next();
  }
  NextInt(min, max) {
    if (!Number.isSafeInteger(min) || !Number.isSafeInteger(max) || min >= max)
      throw RangeError("Expected increasing integer bounds");
    return Math.floor(this.Range(min, max));
  }
}
const spans = [],
  samples = new Map(),
  counters = new Map();
function sample(name, value) {
  if (!Number.isFinite(value)) throw RangeError("Invalid sample");
  const s = samples.get(name) ?? { count: 0, total: 0, min: value, max: value };
  s.count++;
  s.total += value;
  s.min = Math.min(value, s.min);
  s.max = Math.max(value, s.max);
  samples.set(name, s);
}
Object.assign(Out, {
  Now:__now,
  Log:(...v)=>appendConsoleEntry(v.map(String).join(" "),undefined,"info"),
  Warn:(...v)=>appendConsoleEntry(v.map(String).join(" "),undefined,"warning"),
  Error:(...v)=>appendConsoleEntry(v.map(String).join(" "),undefined,"error"),
  BeginSpan(name) {
    spans.push([name, __now()]);
  },
  EndSpan() {
    if (!spans.length) throw Error("No open span");
    const [name, start] = spans.pop();
    const ms = __now() - start;
    sample(name, ms);
    return ms;
  },
  Counter(name, value) {
    if (!Number.isFinite(value)) throw RangeError("Invalid counter");
    counters.set(name, value);
  },
  Sample: sample,
  Assert(condition, message = "Assertion failed") {
    if (!condition) throw Error(message);
  },
  Snapshot() {
    return {
      uptime,
      entities: entities.length,
      counters: Object.fromEntries(counters),
      samples: Object.fromEntries([...samples].map(([k, v]) => [k, { ...v, mean: v.total / v.count }])),
    };
  },
});
