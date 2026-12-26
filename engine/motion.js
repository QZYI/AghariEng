// Per-runtime players for scene transforms and UI elements.
const Easing = enumOf(["Linear", "In", "Out", "InOut", "Sine", "Back"]);
const Interpolation = enumOf(["Step", "Linear", "Smooth", "Cubic"]);
const Channel = enumOf([
  "PositionX",
  "PositionY",
  "PositionZ",
  "RotationX",
  "RotationY",
  "RotationZ",
  "ScaleX",
  "ScaleY",
  "ScaleZ",
  "Opacity",
  "TintR",
  "TintG",
  "TintB",
]);
const UIChannel = enumOf([
  "x",
  "y",
  "width",
  "height",
  "rotation",
  "opacity",
  "value",
  "size",
  "scaleX",
  "scaleY",
  "colorR",
  "colorG",
  "colorB",
]);
function ease(x, kind) {
  if (kind?.Bezier) {
    if (x<=0 || x>=1) return x;
    const [x1,y1,x2,y2]=kind.Bezier;
    const cubic=(t,a,b)=>3*(1-t)*t*((1-t)*a+t*b)+t*t*t;
    let lo=0,hi=1;
    for(let i=0;i<18;i++) {
      const t=(lo+hi)/2;
      if(cubic(t,x1,x2)<x)lo=t; else hi=t;
    }
    return cubic((lo+hi)/2,y1,y2);
  }
  switch (kind) {
    case "In":
      return x * x;
    case "Out":
      return x * (2 - x);
    case "InOut":
      return x < 0.5 ? 2 * x * x : 1 - 2 * (1 - x) ** 2;
    case "Sine":
      return 0.5 - 0.5 * Math.cos(Math.PI * x);
    case "Back":
      return 1 + (x - 1) ** 2 * (2.70158 * (x - 1) + 1.70158);
    default:
      return x;
  }
}
function sampleCurve(keys, time) {
  let l = 0,
    h = keys.length;
  while (l < h) {
    const mid = (l + h) >> 1;
    if (keys[mid].time <= time) l = mid + 1;
    else h = mid;
  }
  const a = keys[l - 1],
    b = keys[l];
  if (!a) return b.value;
  if (!b || a.interpolation === "Step") return a.value;
  const dt = b.time - a.time,
    t = ease((time - a.time) / dt, a.easing);
  const diff = b.value - a.value;
  if (a.interpolation === "Linear") return a.value + diff * t;
  return (
    a.value +
    diff * t * t * (3 - 2 * t) +
    (a.interpolation === "Cubic"
      ? dt * t * (1 - t) * ((1 - t) * a.outgoing - t * b.incoming)
      : 0)
  );
}
function prepareClip(input, ui) {
  const {
    name = "Take 1",
    duration = 2,
    looping = false,
    autoplay = true,
    keys = [],
    events = [],
  } = input;
  if (
    typeof name !== "string" ||
    !Number.isFinite(duration) ||
    duration < 0.001 ||
    duration > 86400 ||
    typeof looping !== "boolean" ||
    typeof autoplay !== "boolean" ||
    !Array.isArray(keys) ||
    keys.length > 16384
  )
    throw RangeError("Invalid animation clip");
  if (!Array.isArray(events) || events.length > 4096)
    throw RangeError("Invalid animation events");
  const markers = events
    .map(({ time, name }) => {
      if (
        !Number.isFinite(time) ||
        time < 0 ||
        time > duration ||
        typeof name !== "string" ||
        !name.trim()
      )
        throw RangeError("Invalid animation marker");
      return Object.freeze({ time, name });
    })
    .sort((a, b) => a.time - b.time);
  const tracks = new Map(),
    normalized = [];
  for (const raw of keys) {
    const {
      channel,
      value,
      easing = "Linear",
      interpolation = "Linear",
      incoming = 0,
      outgoing = 0,
    } = raw;
    const time = Math.fround(raw.time);
    if (
      !Object.hasOwn(ui ? UIChannel : Channel, channel) ||
      !(typeof easing==="string" && Object.hasOwn(Easing,easing) ||
        Array.isArray(easing?.Bezier) && easing.Bezier.length===4 &&
        easing.Bezier.every((v,i)=>Number.isFinite(v) && (i%2 ? v>=-2 && v<=3 : v>=0 && v<=1))) ||
      !Object.hasOwn(Interpolation, interpolation) ||
      ![raw.time, value, incoming, outgoing].every(
        (x) => Number.isFinite(x) && Math.abs(x) <= 1e9,
      ) ||
      time < 0 ||
      time > Math.fround(duration)
    )
      throw RangeError("Invalid animation key on " + channel);
    const k = Object.freeze({
      channel,
      time,
      value,
      easing: typeof easing==='string' ? easing : Object.freeze({Bezier:Object.freeze([...easing.Bezier])}),
      interpolation,
      incoming,
      outgoing,
    });
    if (!tracks.has(channel)) tracks.set(channel, []);
    tracks.get(channel).push(k);
    normalized.push(k);
  }
  for (const list of tracks.values()) {
    list.sort((a, b) => a.time - b.time);
    if (list.some((k, i) => i && list[i - 1].time === k.time))
      throw Error("Duplicate key on " + list[0].channel);
  }
  return [
    Object.freeze({
      name,
      duration,
      looping,
      autoplay,
      keys: Object.freeze(normalized),
      events: Object.freeze(markers),
    }),
    tracks,
  ];
}
const elementOwners = new WeakMap(),
  players = new WeakMap(),
  running = new Set();
function applyChannel(target, key, x) {
  if (key === "Opacity" || key === "opacity") x = Math.min(1, Math.max(0, x));
  if (target instanceof Construct) {
    if (key.startsWith("Tint")) {
      const rgb = vectorArray(target.ColorTint);
      rgb["RGB".indexOf(key.at(-1))] = x;
      target.ColorTint = new Vector3(...rgb);
    } else if (key === "Opacity") target.Opacity = x;
    else {
      const part = key.slice(0, -1),
        v = target[part];
      const next = new Vector3(v.X, v.Y, v.Z);
      next[key.at(-1)] = x;
      target[part] = next;
    }
  } else if (key.startsWith("color")) {
    (target.color ??= [47, 117, 220, 255])["RGB".indexOf(key.at(-1))] =
      Math.round(255 * Math.max(0, Math.min(1, x)));
  } else if (key === "scaleX" || key === "scaleY") {
    (target.scale ??= [1, 1])[key === "scaleX" ? 0 : 1] = Math.min(
      100,
      Math.max(0.001, x),
    );
  } else
    target[key] = ["width", "height", "size"].includes(key)
      ? Math.max(0.001, Math.min(x, 32768))
      : x;
}
function rigRoot(target) {
  let root = target;
  while (root?.IsBone) root = root.Parent;
  return root?.IsSkeleton ? root : null;
}
// Prepared clips and their key arrays are immutable. Reuse the endpoint when
// sampling multiple bones in the same rig, even on densely baked imports.
const clipEnds = new WeakMap();
function clipEnd(clip) {
  if (clipEnds.has(clip)) return clipEnds.get(clip);
  const keys = clip.keys ?? [];
  const end = (clip.events ?? []).reduce((latest,m)=>Math.max(latest,m.time),keys.reduce((latest,key)=>Math.max(latest,key.time),0));
  if (Object.isFrozen(clip) && Object.isFrozen(keys)) clipEnds.set(clip, end);
  return end;
}
const legacyTrack = Symbol("track");
class Animator {
  constructor(target, clip, mode) {
    if(target instanceof Construct && mode!==legacyTrack && (!target.IsBone || !rigRoot(target)))
      throw TypeError("Animator requires a bone under a skeleton");
    if (
      !target ||
      target.IsFolder ||
      (!(target instanceof Construct) && !tags.includes(target.kind))
    )
      throw TypeError("Expected a transform or UI element");
    this.Target = target;
    this.owner = elementOwners.get(target);
    this._listeners = new Map();
    this._clips = new Map();
    this.Time = 0;
    this.Speed = 1;
    this.Load(clip ?? target.animation ?? {});
  }
  Load(clip) {
    const [data, tracks] = prepareClip(
      clip,
      !(this.Target instanceof Construct),
    );
    players.get(this.Target)?.Pause();
    this._fade = null;
    this._atStart = true;
    this.Clip = data;
    this._tracks = tracks;
    this.Time = 0;
    this.Target.animation = data;
    players.set(this.Target, this);
    if (data.autoplay) this.Play();
    return this;
  }
  Register(name, clip) {
    if (typeof name !== "string" || !name.trim())
      throw TypeError("Expected clip name");
    this._clips.set(
      name,
      prepareClip(clip, !(this.Target instanceof Construct))[0],
    );
    return this;
  }
  PlayClip(name, seconds = 0) {
    const clip = this._clips.get(name);
    if (!clip) throw Error("Unknown clip " + name);
    return this.CrossFade(clip, seconds);
  }
  CrossFade(clip, seconds) {
    if (!Number.isFinite(seconds) || seconds < 0)
      throw RangeError("Invalid fade duration");
    this.Load(clip);
    if (seconds > 0) {
      const pose = new Map();
      for (const key of this._tracks.keys())
        pose.set(key, channelValue(this.Target, key));
      this._fade = { pose, seconds, elapsed: 0 };
    }
    return this.Play().Seek(0);
  }
  _on(kind, fn) {
    if (typeof fn !== "function") throw TypeError("Expected a callback");
    const list = this._listeners.get(kind) ?? new Set();
    list.add(fn);
    this._listeners.set(kind, list);
    return trackCleanup(() => list.delete(fn));
  }
  OnComplete(fn) {
    return this._on("complete", fn);
  }
  OnLoop(fn) {
    return this._on("loop", fn);
  }
  OnEvent(name,fn) {
    if(typeof name==="function")return this._on("event",name);
    if(typeof name!=="string"||!name.trim()||typeof fn!=="function")throw TypeError("Expected event name and handler");
    return this._on("event",(label,time,player)=>{if(label===name)fn(time,player);});
  }
  get EndTime() {
    const skeleton=this.Target.IsBone && rigRoot(this.Target);
    const own = clipEnd(this.Clip);
    if (!skeleton) return own;
    return skeleton.Bones.reduce((end, b) =>
      b.animation && rigRoot(b) === skeleton ? Math.max(end, clipEnd(b.animation)) : end, own);
  }
  get Playing() {
    return running.has(this);
  }
  Play() {
    if (players.get(this.Target) !== this)
      throw Error("Animation was replaced");
    if (this.Time >= this.EndTime) this.Seek(0);
    running.add(this);
    return this;
  }
  Pause() {
    running.delete(this);
    return this;
  }
  Stop() {
    this._fade = null;
    return this.Pause().Seek(0);
  }
  Seek(time) {
    if (!Number.isFinite(time)) throw RangeError("Expected time in seconds");
    this.Time = Math.max(0, Math.min(time, this.EndTime));
    this._atStart = this.Time === 0;
    for (const [key, curve] of this._tracks) {
      const v = sampleCurve(curve, this.Time),
        f = this._fade;
      applyChannel(
        this.Target,
        key,
        f ? Mathf.Lerp(f.pose.get(key), v, f.elapsed / f.seconds) : v,
      );
    }
    return this;
  }
  Export() {
    return JSON.stringify(this.Clip);
  }
  Import(text) {
    return this.Load(JSON.parse(text));
  }
}
function bindElementMotion(owner, node) {
  elementOwners.set(node, owner);
  players.get(node)?.Pause();
  if (node.animation) {
    const a = new Animator(node, node.animation);
    a.owner = owner;
  }
  for (const child of node.children ?? []) bindElementMotion(owner, child);
}
function bindMotion(e) {
  if (e.animation) new Animator(e,e.animation,legacyTrack);
  for (const node of e.Canvas?.children ?? []) bindElementMotion(e, node);
}
const ikPasses = new Set();
function advanceMotion(dt) {
  for (const a of [...running]) {
    if (!a.Playing) continue;
    const e = a.owner ?? a.Target;
    if (e instanceof Construct) {
      if (!e.IsAlive) {
        a.Pause();
        continue;
      }
      if (!e.Active) continue;
    }
    const duration=a.EndTime, looping=a.Clip.looping && duration>0;
    const t = a.Time + dt * a.Speed;
    if (!Number.isFinite(t)) {
      a.Pause();
      Console.Oneln("Error: Invalid animation speed");
      continue;
    }
    const old = a.Time,
      clip = a.Clip,
      forward = t >= old;
    const complete = !looping && (t >= duration || t < 0);
    if (complete) a.Pause();
    if (a._fade && (complete || (a._fade.elapsed += dt) >= a._fade.seconds))
      a._fade = null;
    const start = a._atStart && t > old;
    a.Seek(looping ? ((t % duration) + duration) % duration : t);
    if (t !== old) a._atStart = false;
    if (!a._listeners.size) continue;
    const fire = (kind, ...args) => {
      for (const fn of [...(a._listeners.get(kind) ?? [])])
        dispatch(fn, ...args, a);
    };
    const wraps = looping ? Math.abs(Math.floor(t / duration)) : 0;
    const markers = forward ? clip.events : [...clip.events].reverse();
    // Bound callback work even for a very high playback rate.
    const count = Math.min(wraps, 256);
    for (let i = 0; i <= count && a.Clip === clip; i++) {
      const lo = i || start ? (forward ? -Infinity : Infinity) : old;
      const hi = i === count ? a.Time : forward ? duration : 0;
      for (const m of markers) {
        if (a.Clip !== clip) break;
        if (forward ? m.time > lo && m.time <= hi : m.time < lo && m.time >= hi)
          fire("event", m.name, m.time);
      }
      if (i < count && a.Clip === clip) fire("loop");
    }
    if (complete && a.Clip === clip) fire("complete");
  }
  for(const solve of [...ikPasses]) {
    try { solve(); }
    catch (error) { ikPasses.delete(solve); reportScriptError("Animation","IK",error); }
  }
}
function channelValue(target, channel) {
  const ui = !(target instanceof Construct);
  if (channel.startsWith("Tint"))
    return vectorArray(target.ColorTint)["RGB".indexOf(channel.at(-1))];
  if (channel.startsWith("color"))
    return (
      (target.color ?? [47, 117, 220, 255])["RGB".indexOf(channel.at(-1))] / 255
    );
  return ui
    ? channel.startsWith("scale")
      ? (target.scale?.[channel === "scaleX" ? 0 : 1] ?? 1)
      : (target[channel] ??
        { width: 180, height: 64, size: 22, opacity: 1 }[channel] ??
        0)
    : channel === "Opacity"
      ? target.Opacity
      : target[channel.slice(0, -1)]?.[channel.at(-1)];
}
function tween(target, channel, to, duration, easing = "InOut") {
  const from = channelValue(target, channel);
  return new Animator(target, {
    duration,
    looping: false,
    keys: [
      { channel, time: 0, value: from, easing },
      { channel, time: duration, value: to },
    ],
  },legacyTrack);
}
class Bone extends Construct {
  constructor(name = "Bone", parent = null, id = null) {
    super(name, null, false, id);
    this.IsBone = true;
    this.Parent = parent;
  }
}
class Skeleton extends Construct {
  constructor(name = "Skeleton", id = null) {
    super(name, null, false, id);
    this.IsSkeleton = true;
  }
  get Bones() {
    return scopeOf(this).filter((b) => b.IsBone);
  }
  AddBone(name, parent = this, position = new Vector3()) {
    const b = new Bone(name, parent);
    b.Position = position;
    return b;
  }
  TrackIK(chain,target,{iterations=24,tolerance=0.001}={}) {
    const bones=[...chain];
    const solve=()=>{
      if (!this.IsAlive || bones.some(b=>!b.IsAlive) || (target instanceof Construct && !target.IsAlive)) {
        ikPasses.delete(solve);
        return;
      }
      if (this.Active) this.SolveIK(bones,target instanceof Construct ? target.Position : target,iterations,tolerance);
    };
    solve();
    ikPasses.add(solve);
    return trackCleanup(()=>ikPasses.delete(solve));
  }
  SolveIK(chain, target, iterations = 24, tolerance = 0.001) {
    if (
      !Array.isArray(chain) ||
      chain.length < 2 ||
      !chain.every(
        (b, i) =>
          b.IsBone &&
          this.Bones.includes(b) &&
          (!i || b.Parent === chain[i - 1]),
      ) ||
      !Number.isInteger(iterations) ||
      iterations < 1 ||
      iterations > 256 ||
      !(tolerance > 0 && Number.isFinite(tolerance))
    )
      throw Error(
        "Expected an ordered chain in this skeleton, positive tolerance and 1–256 iterations",
      );
    const goal = new Vector3(...finite3(target)),
      p = chain.map((b) => b.Position),
      root = p[0],
      last = p.length - 1;
    const lengths = p.slice(1).map((v, i) => v.Distance(p[i]));
    if (lengths.some((d) => d < 1e-8)) throw Error("A bone has zero length");
    const place = (a, b, d) => {
      const dir = b.Subtract(a);
      return a.Add(
        (dir.Length() < 1e-8 ? new Vector3(1, 0, 0) : dir.Normalized()).Scale(
          d,
        ),
      );
    };
    if (goal.Distance(root) >= lengths.reduce((x, y) => x + y, 0)) {
      for (let i = 1; i <= last; i++)
        p[i] = place(p[i - 1], goal, lengths[i - 1]);
    } else {
      // Break straight-line symmetry when the target lies on the current axis.
      const axis = p[1].Subtract(root).Normalized();
      if (
        last > 1 &&
        axis.Cross(goal.Subtract(root)).Length() < 1e-7 &&
        p[last].Distance(goal) > tolerance
      )
        p[1] = p[1].Add(
          axis
            .Cross(Math.abs(axis.Y) < 0.9 ? [0, 1, 0] : [1, 0, 0])
            .Scale(0.01),
        );
      for (
        let iter = 0;
        iter < iterations && goal.Distance(p[last]) > tolerance;
        iter++
      ) {
        p[last] = goal;
        for (let i = last - 1; i >= 0; i--)
          p[i] = place(p[i + 1], p[i], lengths[i]);
        p[0] = root;
        for (let i = 1; i <= last; i++)
          p[i] = place(p[i - 1], p[i], lengths[i - 1]);
      }
    }
    for (let i = 0; i < last; i++) {
      chain[i].Position = p[i];
      chain[i].Transform.LookAt(p[i + 1]);
    }
    chain[last].Position = p[last];
    return goal.Distance(p[last]);
  }
}
Construct.Bone = (name, parent) => new Bone(name, parent);
Construct.Skeleton = (name) => new Skeleton(name);
Construct.Animator = (target, clip) => new Animator(target, clip);
const Animation = Object.freeze({
  Animator,
  Skeleton,
  Bone,
  Channel,
  UIChannel,
  Easing,
  Interpolation,
  Tween: tween,
  Get: (target) => players.get(target),
});
