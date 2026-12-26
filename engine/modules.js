// Installed inside the script context. Coordinates and velocities are world space.
let sceneName = "",
  pendingSwitch = null,
  incoming = null;
const switches = new Set(),
  actions = new Map(),
  graphs = new Map();
const basis = [
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
];
function rotate([x, y, z], r) {
  const [a, b, c] = r.map(Math.cos),
    [d, e, f] = r.map(Math.sin);
  const u = x * b + z * e,
    v = z * b - x * e,
    w = y * a - v * d;
  return [u * c - w * f, u * f + w * c, y * d + v * a];
}
function moveChildren(root, old, next) {
  // A translation preserves every descendant's orientation and scale.
  if (old.Rotation === next.Rotation && old.Scale === next.Scale) {
    const dx = next.Position.X - old.Position.X;
    const dy = next.Position.Y - old.Position.Y;
    const dz = next.Position.Z - old.Position.Z;
    if (!dx && !dy && !dz) return;
    for (const child of childrenOf.get(root)) {
      if (child.IsFolder) { moveChildren(child,old,next); continue; }
      const t=child.Transform, p=t.Position;
      child.Transform=new Transform(new Vector3(p.X+dx,p.Y+dy,p.Z+dz),t.Rotation,t.Scale);
    }
    return;
  }
  const before = basis.map((v) => rotate(v, vectorArray(old.Rotation)));
  const ratio = vectorArray(next.Scale).map((v, i) => v / (vectorArray(old.Scale)[i] || 1));
  const map = (v, k) =>
    rotate(
      before.map((axis, i) => dot(v, axis) * k[i]),
      vectorArray(next.Rotation),
    );
  for (const child of root.Children) {
    if (child.IsFolder) {
      moveChildren(child, old, next);
      continue;
    }
    const t = child.Transform;
    const pos = advance(
      vectorArray(next.Position),
      map(sub(vectorArray(t.Position), vectorArray(old.Position)), ratio),
      1,
    );
    const [x, y, z] = basis.map((v) => map(rotate(v, vectorArray(t.Rotation)), [1, 1, 1]));
    const pitch = Math.asin(Math.max(-1, Math.min(1, y[2])));
    const r =
      Math.abs(Math.cos(pitch)) < 1e-5
        ? [pitch, 0, Math.atan2(x[1], x[0])]
        : [pitch, Math.atan2(-x[2], z[2]), Math.atan2(-y[0], y[1])];
    child.Transform = new Transform(
      new Vector3(...pos),
      new Vector3(...r),
      new Vector3(...vectorArray(t.Scale).map((v, i) => v * ratio[i])),
    );
  }
}

const nodeKinds =
  "UV Time Color Value Image Noise TileNoise HeightNormal Cells Checker Rings Gradient Wave Circle Square Transform Mix Add Subtract Multiply Divide Min Max Power Sine Abs Invert Contrast Brightness Threshold Grayscale Ramp Red Green Blue Alpha Combine Opacity Clamp Simplex Perlin Voronoi FBM Turbulence RidgedNoise CurlNoise Polar Twirl Mirror Repeat Kaleidoscope Distort Flow Fraction Floor Ceil Round Modulo SquareRoot Log Exp HSV HueShift Saturation Levels Curves Posterize Blur GaussianBlur Sharpen EdgeDetect Dilate Erode ErodeAlpha DilateAlpha Over Screen Overlay Bricks Hexagon Tiles Stripes Weave Sample Remap Switch Compare Swizzle".split(
    " ",
  );
class Graph {
  constructor(size = 256) {
    this.size = size;
    this.nodes = [];
    this.output = -1;
  }
  add(kind, options = {}) {
    if (this.nodes.length >= 128) throw Error("Graph limit is 128 nodes");
    if (!nodeKinds.includes(kind)) throw Error("Unknown image node " + kind);
    const id = this.nodes.length;
    this.nodes.push({
      ...options,
      kind,
      id,
      position: options.position ?? [32 + 205 * (id % 3), 40 + 180 * Math.floor(id / 3)],
    });
    return id;
  }
  SetOutput(id) {
    if (!Number.isInteger(id) || !this.nodes[id]) throw Error('Invalid output');
    this.output = id;
    return this;
  }
  connect(from, to, port = 0) {
    if (![from,to].every(id => Number.isInteger(id) && this.nodes[id])) throw Error('Invalid node');
    const kind = this.nodes[to].kind;
    const ports = nodePorts[kind] ?? ['Input'];
    if (typeof port === 'string') port = ports.indexOf(port);
    if (!Number.isInteger(port) || port < 0 || port >= ports.length) throw Error('No such input port');
    const seen = new Set();
    const reaches = (id) => {
      if (id === to) return true;
      if (id == null || seen.has(id)) return false;
      seen.add(id);
      return this.nodes[id].inputs?.some(reaches);
    };
    if (reaches(from)) throw Error("Image graph cycle");
    (this.nodes[to].inputs ??= [null, null, null])[port] = from;
    return this;
  }
  publish(name, output = this.output) {
    if (!Number.isInteger(output) || !this.nodes[output] || !Number.isInteger(this.size) || this.size < 1 || this.size > 2048)
      throw Error("Invalid output or texture size");
    const key = "runtime:" + name + ".ahimage";
    this.output = output;
    graphs.set(key, JSON.parse(JSON.stringify(this)));
    return key;
  }
}
const nodePorts = {
  Distort:["UV","Vector","Factor"], Flow:["UV","Vector","Factor"], Sample:["Input","UV"],
  Switch:["A","B","Factor"], Remap:["Input","Low","High"], Levels:["Input","Low","High"],
  Modulo:["A","B"],Compare:["A","B"],
  UV: [], Time: [], Color: [], Value: [],
  Transform: ["UV","Offset X","Offset Y"], Mix: ["A","B","Factor"], Combine:["Red","Green","Blue"],
};
for (const name of ["Simplex","Perlin","Voronoi","FBM","Turbulence","RidgedNoise","CurlNoise","Polar","Twirl","Mirror","Repeat","Kaleidoscope","Bricks","Hexagon","Tiles","Stripes","Weave","Image","Noise","TileNoise","Cells","Checker","Rings","Gradient","Wave","Circle","Square"]) nodePorts[name]=["UV"];
for (const name of ["Add","Subtract","Multiply","Divide","Power","Min","Max","Opacity","Over","Screen","Overlay"]) nodePorts[name]=["A","B"];
for (const name of nodeKinds) {
  Object.defineProperty(Graph.prototype, name === "Add" ? "Sum" : name, {
    value(options) { return this.add(name,options); }
  });
}
const NodeImage = Object.freeze({ Graph, Kind: enumOf(nodeKinds),Port:Object.freeze({...enumOf("UV Vector Factor Input Low High A B Red Green Blue".split(" ")),OffsetX:"Offset X",OffsetY:"Offset Y"}) });
let nextUIId = 0;
const tags = [
  "VectorShape","BooleanGroup","VectorMask","SizeConstraint","AspectConstraint",
  "ImageMask",
  "TextSpace",
  "Button",
  "UILayout",
  "ScrollableShape",
  "Progress",
  "TextInput","Slider","Toggle","Checkbox","Dropdown","HorizontalScroll","Divider",
];
function vectorPreset(preset){
  if(preset==="Oval"||preset==="Ring"){
    const k=0.2761424;
    const ring=Array.from({length:48},(_,i)=>[0.5+0.32*Math.cos(i*Math.PI/24),0.5+0.32*Math.sin(i*Math.PI/24)]);
    return {points:[[0.5,0],[1,0.5],[0.5,1],[0,0.5]],handles:[[[-k,0],[k,0]],[[0,-k],[0,k]],[[k,0],[-k,0]],[[0,k],[0,-k]]],contours:preset==="Ring"?[ring]:[]};
  }
  if(preset==="Star")return {points:Array.from({length:10},(_,i)=>{
    const a=2*Math.PI*(i/10-0.25),r=i%2?0.22:0.5;
    return [0.5+r*Math.cos(a),0.5+r*Math.sin(a)];
  })};
  if(preset!=="Rectangle") throw TypeError("Unknown vector preset");
  return {points:[[0,0],[1,0],[1,1],[0,1]]};
}
function uiStyle(props){
  if(!props)return props;
  const result={...props};
  for(const key of Object.keys(result)){
    const v=result[key];
    if(v instanceof Color)result[key]=v.ToBytes();
    if(Array.isArray(v)&&["fills","strokes","shadows","spans"].includes(key))result[key]=v.map(uiStyle);
  }
  return result;
}
function jsx(kind, props, ...children) {
  if (typeof kind === "function") return kind({ ...props, children });
  children = children.flat(Infinity).filter((c) => c != null && c !== false);
  if (kind === "Canvas") return UI.create(props?.name, children, props?.width, props?.height);
  if(props?.preset && (kind==="VectorShape"||kind==="VectorMask")){
    const {preset,...rest}=props;
    props={...vectorPreset(preset),...rest};
  }
  if (!tags.includes(kind)) throw Error("Unknown UI element " + kind);
  return {
    ...uiStyle(props),
    ...(kind==="Toggle"||kind==="Checkbox"||kind==="Dropdown"?{value:props?.value??0}:{}),
    id: props?.id ?? "element" + ++nextUIId,
    kind,
    text: props?.text ?? children.filter((c) => typeof c !== "object").join(""),
    children: children.filter((c) => typeof c === "object"),
  };
}
const uiMethods = {
  ...Object.fromEntries(
    tags.map((k) => [k, ({ children = [], ...props } = {}) => jsx(k, props, children)]),
  ),
  // Keep old scripts loadable while the creation palette and Kind use the new set.
  BoxShape: props=>uiMethods.VectorShape({preset:"Rectangle",...props}),
  Ellipse: props=>uiMethods.VectorShape({preset:"Oval",...props}),
  EllipseMask: props=>uiMethods.VectorMask({preset:"Oval",...props}),
  Star: props=>uiMethods.VectorShape({preset:"Star",...props}),
  Ring: props=>uiMethods.VectorShape({preset:"Ring",...props}),
  Image: props=>uiMethods.ImageMask(props),
  Canvas: ({ children = [], ...props } = {}) => jsx("Canvas", props, children),
  Jsx: jsx,
  jsx,
  create(name = "Canvas", children = [], width = 960, height = 540) {
    const e = new Construct(name);
    e.Canvas = { width, height, children };bindMotion(e);
    return e;
  },
  find(canvas, id) {
    function visit(n) {
      if (n.id === id) return n;
      for (const c of n.children ?? []) {
        const result = visit(c);
        if (result) return result;
      }
    }
    return visit(canvas.Canvas);
  },
  onClick(canvas, id, callback) {
    const key = canvas.Id + ":" + id;
    const node=uiMethods.find(canvas,id);
    if(node && ["VectorShape","BooleanGroup","ImageMask"].includes(node.kind)) node.hitTest=true;
    actions.set(key, callback);
    return trackCleanup(() => {
      if (actions.get(key) === callback) { actions.delete(key); if(node)node.hitTest=false; }
    });
  },
};
const changes=new WeakMap();
function releaseElement(canvas,node){
  players.get(node)?.Pause();
  actions.delete(canvas.Id+":"+node.id);
  changes.delete(node);
  elementOwners.delete(node);
  node.children?.forEach(child=>releaseElement(canvas,child));
}
function requiredElement(canvas,id){
  const node=uiMethods.find(canvas,id);
  if(!node)throw Error("Unknown UI element "+id);
  return node;
}
const UI = Object.freeze({
  ...uiMethods,
  OnChange(canvas,id,callback){
    const node=requiredElement(canvas,id);
    if(typeof callback!=="function") throw TypeError("Expected change handler");
    changes.set(node,callback);
    return trackCleanup(()=>{if(changes.get(node)===callback)changes.delete(node);});
  },
  Clear(canvas){
    for(const node of canvas.Canvas.children)releaseElement(canvas,node);
    canvas.Canvas.children.length=0;
  },
  Move(canvas,id,parent,index){
    const node=requiredElement(canvas,id), next=parent===null?canvas.Canvas:requiredElement(canvas,parent);
    const contains=n=>n===next||n.children?.some(contains);
    if(contains(node))throw Error("Circular UI parent");
    const find=n=>n.children?.includes(node)?n:n.children?.map(find).find(Boolean);
    const from=find(canvas.Canvas);
    const count=(next.children?.length??0)-(from===next?1:0);
    index??=count;
    if(!Number.isInteger(index)||index<0||index>count)throw RangeError("Invalid UI index");
    from.children.splice(from.children.indexOf(node),1);
    (next.children??=[]).splice(index,0,node);
  },
  Append(canvas, parent, element) {
    const p = parent === null ? canvas.Canvas : uiMethods.find(canvas, parent);
    if(!p)throw Error("Missing UI parent");
    const ids=new Set();
    function check(n){
      if(!n?.id||ids.has(n.id)||uiMethods.find(canvas,n.id))throw Error("Missing or duplicate UI id: "+n?.id);
      ids.add(n.id);
      n.children?.forEach(check);
    }
    check(element);
    (p.children ??= []).push(element);bindElementMotion(canvas,element);
    return element;
  },
  Remove(canvas, id) {
    function visit(node) {
      const list = node.children ?? [];
      const i = list.findIndex((e) => e.id === id);
      if (i === -1) return list.some(visit);
      releaseElement(canvas,list.splice(i,1)[0]);
      return true;
    }
    return visit(canvas.Canvas);
  },
  Set(canvas, id, props) {
    const e = uiMethods.find(canvas, id);
    if (!e) throw Error("Unknown UI element " + id);
    Object.assign(e,uiStyle(props));if(Object.hasOwn(props,"animation"))bindElementMotion(canvas,e);return e;
  },
  Kind: enumOf(tags),
Blend:enumOf(["Normal","Add","Multiply","Screen","Overlay","Difference"]),
StrokeMode:enumOf(["Shape","Pixels"]),
Effect:enumOf(["None","Grayscale","Sepia","Invert"]),
StrokeAlign:enumOf(["Inner","Center","Outer"]),
Join:enumOf(["Miter","Round","Bevel"]),
Cap:enumOf(["Butt","Round","Square"]),
TextAlign:enumOf(["Left","Center","Right"]),
VerticalAlign:enumOf(["Top","Center","Bottom"]),
Align:enumOf(["Start","Center","End","Stretch"]),
Justify:enumOf(["Start","Center","End","SpaceBetween","SpaceAround"]),
Overflow:enumOf(["Visible","Clip","Ellipsis"]),
Cursor:enumOf(["Pointer","Text","Grab","Crosshair","Default"]),
 Tween(canvas,id,channel,to,duration,easing){const a=tween(requiredElement(canvas,id),channel,to,duration,easing);a.owner=canvas;return a;},
 Animate(canvas,id,clip){const a=new Animator(requiredElement(canvas,id),clip);a.owner=canvas;return a;},
  Font: Object.freeze({
    Asset(path) { if(typeof path!=="string"||! /\.(ttf|otf|woff2)$/i.test(path)) throw Error("Expected font path"); return path; },
    Inter: "Inter",
    IBMPlexMono: "IBM Plex Mono",
    SourceSerif4: "Source Serif 4",
    GolosText: "Golos Text",
    Roboto: "Roboto",
    GoogleSans: "Google Sans",
    Arimo: "Arimo",
    BlackOpsOne: "Black Ops One",
    Oswald: "Oswald",ArchivoBlack:"Archivo Black",
JetBrainsMono:"JetBrains Mono",
Lora:"Lora",
Outfit:"Outfit",
Merriweather:"Merriweather",
Geist:"Geist",
Fraunces:"Fraunces",
  }),
  Create: uiMethods.create,
  Find: uiMethods.find,
  OnClick: uiMethods.onClick,
});
Object.assign(Graph.prototype, {
  Add: Graph.prototype.add,
  Connect: Graph.prototype.connect,
  Publish: Graph.prototype.publish,
});
function dispatch(fn, ...args) {
  if (fn)
    try {
      fn(...args);
    } catch (error) {
      reportScriptError("Scene", "event", error);
    }
}

let contacts = new Map(),
  elapsed = 0;
const listeners = new Map();
const Physics = {JointType:enumOf(["Distance","Ball"]),Phase:Object.freeze({Enter:"enter",Stay:"stay",Exit:"exit"}),
  Mode: enumOf(["Static", "Dynamic", "Kinematic"]),
  Shape: enumOf(["Box", "Sphere","Capsule"]),
  gravity: [0, -9.81, 0],
  attach(entity, options = {}) {
    if(!entity?.IsAlive || entity.IsFolder) throw TypeError("Expected a live spatial construct");
    let owner=entity.Mesh ? (entity.Parent?._body ? entity.Parent : null) : entity;
    const body = {
      mode: "Dynamic",
      shape: "Box",
      size: [1, 1, 1],
      velocity: [0, 0, 0],
      angularVelocity:[0,0,0],lockPosition:[false,false,false],lockRotation:[false,false,false],
      mass: 1,
      gravity: 1,
      bounce: 0.1,
      friction: 0.5,
      sensor: false, contour:false, layer:entity.Layer, collidesWith:0xffffffff, continuous:false,
      ...owner?._body, ...options,
      attached:owner?._body?.attached ?? !owner,
    };
    body.size=[...vectorArray(body.size)];
    body.velocity=[...vectorArray(body.velocity)];
    body.angularVelocity=[...finite3(body.angularVelocity)];
    for(const key of ["lockPosition","lockRotation"]){
      if(!Array.isArray(body[key])||body[key].length!==3||!body[key].every(x=>typeof x==="boolean"))throw TypeError("Expected three axis flags");
      body[key]=body[key].slice();
    }
    if (
      !["Dynamic", "Static", "Kinematic"].includes(body.mode) ||
      !["Box", "Sphere","Capsule"].includes(body.shape) ||
      !Number.isInteger(body.layer) || body.layer<0 || body.layer>31 ||
      !Number.isInteger(body.collidesWith) || body.collidesWith<0 || body.collidesWith>0xffffffff ||
      ![body.mass,body.gravity,body.bounce,body.friction].every(Number.isFinite) ||
      ![body.bounce,body.friction].every(x=>x>=0&&x<=1) ||
      !(body.mass > 0) ||
      ![body.size, body.velocity].every((v) => v.length === 3 && v.every(Number.isFinite)) ||
      body.size.some((x) => x <= 0)
    )
      throw Error("Invalid body");
    if(!owner){
      owner=new Construct(entity.Name+(body.contour?" Dynamic":" RigidBody"));
      owner.Parent=entity.Parent;
      owner.Transform=entity.Transform;
      owner.Layer=entity.Layer;
      owner.Queryable=entity.Queryable;
      entity.Parent=owner;
    }
    return (owner._body = body);
  },
  impulse(entity, v) {
    const obj=collider(bodyOwner(entity));
    applyImpulse(obj,[0,0,0],finite3(v));
  },
  AddForce(entity,v) {
    const b=bodyOwner(entity).Body;
    forces.set(b,advance(forces.get(b)??[0,0,0],unlocked(finite3(v),b.lockPosition),1));
  },
  SetVelocity(entity,v){
    const b=bodyOwner(entity).Body;
    b.velocity=unlocked(finite3(v),b.lockPosition);
  },
  onContact(entity, fn) {
    return subscribe(listeners, entity, fn);
  },
};
Object.assign(Physics, {
  Attach: Physics.attach,
  Impulse: Physics.impulse,
  OnContact: Physics.onContact,
});
Physics.SetGravity=v=>{Physics.gravity.splice(0,3,...finite3(v));};
Object.defineProperty(Physics,"Gravity",{get:()=>Physics.gravity,set:Physics.SetGravity});
const forces=new WeakMap();
function finite3(v){
  const a=vectorArray(v);
  if(a.length!==3||!a.every(Number.isFinite))throw RangeError("Expected a finite 3D vector");
  return a;
}
function collider(e) {
  const b = e.Body,
    t = e.Transform,
    s = vectorArray(t.Scale).map((x, i) => Math.abs(x * b.size[i]) * 0.5);
  const rotation=vectorArray(t.Rotation);
  const axes = rotation[0]===0 && rotation[1]===0 && rotation[2]===0 ? basis : basis.map(v=>rotate(v,rotation));
  return {
    e,
    b,
    p: vectorArray(t.Position),
    inv: b.mode === "Dynamic" ? 1 / b.mass : 0,
    h: s,
    bound:b.shape==="Sphere" ? Math.max(...s) : Math.hypot(s[0],s[1],s[2]),
    axes,
    r: b.shape === "Sphere" ? Math.max(...s) : b.shape==="Capsule"?Math.max(s[0],s[2]):0,
    half: b.shape==="Capsule"?Math.max(0,s[1]-Math.max(s[0],s[2])):0,
  };
}
function segmentEnd(c,sign){return advance(c.p,c.axes[1],sign*c.half)}
function projectSegment(p,a,b){
  const d=sub(b,a);
  return advance(a,d,Math.max(0,Math.min(1,dot(sub(p,a),d)/(dot(d,d)||1))));
}
function closestCore(p,b){
  if(b.half)return projectSegment(p,segmentEnd(b,-1),segmentEnd(b,1));
  if(b.r)return b.p;
  const d=sub(p,b.p);
  return b.axes.reduce((q,n,i)=>advance(q,n,Math.max(-b.h[i],Math.min(b.h[i],dot(n,d)))),b.p);
}
// Squared distance to a convex core is convex on the capsule segment.
function capsulePair(a,b){
  let low=-1,high=1;
  for(let i=0;i<30;i++){
    const t=(low+high)*.5,p=segmentEnd(a,t);
    if(dot(sub(p,closestCore(p,b)),a.axes[1])<0)low=t;
    else high=t;
  }
  const p=segmentEnd(a,(low+high)*.5);
  return [{...a,half:0,p},b.half?{...b,half:0,p:closestCore(p,b)}:b];
}
function overlap(a, b) {
  if(a.half)return overlap(...capsulePair(a,b));
  if(b.half)return overlap(...capsulePair(b,a).reverse());
  const d = sub(b.p, a.p);
  if (a.r && b.r) {
    const length = Math.hypot(...d);
    return length <= a.r + b.r ? [length ? unit(d) : basis[1], a.r + b.r - length] : null;
  }
  if (a.r || b.r) {
    if (a.r) {
      const pair = overlap(b, a);
      return pair && [pair[0].map((x) => -x), pair[1]];
    }
    // Slab rejection avoids constructing the closest point for distant spheres.
    const q = [dot(a.axes[0],d),dot(a.axes[1],d),dot(a.axes[2],d)];
    if(Math.abs(q[0])>a.h[0]+b.r || Math.abs(q[1])>a.h[1]+b.r || Math.abs(q[2])>a.h[2]+b.r)return null;
    const gaps = q.map((v, i) => a.h[i] - Math.abs(v));
    const i = gaps.indexOf(Math.min(...gaps));
    if (gaps[i] >= 0) return [a.axes[i].map((x) => x * (q[i] < 0 ? -1 : 1)), b.r + gaps[i]];
    const v = a.axes.reduce(
      (v, axis, i) => advance(v, axis, -Math.max(-a.h[i], Math.min(a.h[i], q[i]))),
      d,
    );
    const len = Math.hypot(...v);
    return len <= b.r ? [len ? unit(v) : basis[1], b.r - len] : null;
  }
  // Separating axes for two oriented boxes.
  const extent = (box, n) => box.axes.reduce((sum, v, i) => sum + Math.abs(dot(v, n)) * box.h[i], 0);
  let min = Infinity,
    normal;
  for (const axis of [...a.axes, ...b.axes, ...a.axes.flatMap((x) => b.axes.map((y) => cross(x, y)))]) {
    if (dot(axis, axis) < 1e-12) continue;
    const n = unit(axis),
      distance = dot(d, n),
      gap = extent(a, n) + extent(b, n) - Math.abs(distance);
    if (gap < 0) return null;
    if (gap < min) {
      min = gap;
      normal = distance < 0 ? n.map((x) => -x) : n;
    }
  }
  return [normal, min];
}
function collides(a,b){return (a.collidesWith&(1<<b.layer)) && (b.collidesWith&(1<<a.layer))}
function notifyContact(a,b,phase,hit){
  const send=(e,other,normal)=>{
    if(!e.Active)return;
    const info={...hit,normal};
    emit(listeners,e,other,phase,info);
    if (e.ListenerCount("contact")) e.Emit("contact",{other,phase,info});
    for(const c of e.IsDynamic?contourChildren(e,true):e.Children)if(c.Active && c.Mesh)emit(listeners,c,other,phase,info);
  };
  send(a,b,hit.normal.Scale(-1));
  if(phase==="exit"||a.Active)send(b,a,hit.normal);
}
// Sweep a conservative interval per body. Keep the original iteration order
// for sequential impulses, joint exclusions and deterministic callbacks.
function broadPairs(boxes) {
  const count = boxes.length;
  const order = Array.from({length:count}, (_,i)=>i);
  order.sort((i,j)=>(boxes[i].p[0]-boxes[i].bound)-(boxes[j].p[0]-boxes[j].bound));
  const rows = new Array(count);
  for(let i=0;i<count;i++){
    const u=order[i], a=boxes[u], end=a.p[0]+a.bound;
    for(let j=i+1;j<count;j++){
      const v=order[j], b=boxes[v], radius=a.bound+b.bound;
      if(b.p[0]-b.bound>end)break;
      if(Math.abs(a.p[1]-b.p[1])>radius||Math.abs(a.p[2]-b.p[2])>radius)continue;
      (rows[Math.min(u,v)]??=[]).push(Math.max(u,v));
    }
  }
  for(const row of rows)if(row?.length>1)row.sort((a,b)=>a-b);
  return rows;
}
function physicsStep(dt) {
  elapsed = Math.min(elapsed + dt, 6 / 120);
  const move = (e, p) => {
    e.Transform = new Transform(new Vector3(...p), e.Transform.Rotation, e.Transform.Scale);
  };
  while (elapsed >= 1 / 120) {
    const h = 1 / 120;
    elapsed -= h;
    runHook("OnFixedUpdate",h);
    const bodies = entities.filter((e) => e._body && e.Active && (!e._body.attached || e.Children.some(c=>c.Active))),
      next = new Map();
    for (const e of bodies) {
      const b = e.Body;
      if (b.mode === "Static") continue;
      if (b.mode === "Dynamic") b.velocity = advance(b.velocity, Physics.gravity, b.gravity * h);
      if(forces.has(b)){
        if(b.mode==="Dynamic") b.velocity=advance(b.velocity,forces.get(b),h/b.mass);
        forces.delete(b);
      }
      if(torques.has(b)){
        const obj=collider(e);
        if(b.contour)fitContour(obj);
        b.angularVelocity=advance(b.angularVelocity,inverseInertia(obj,torques.get(b)),h);
        torques.delete(b);
      }
      b.velocity=unlocked(b.velocity,b.lockPosition);
      b.angularVelocity=unlocked(b.angularVelocity,b.lockRotation);
      const spin=Math.hypot(...b.angularVelocity);
      if(spin>1e-8){
        const rotation=Quaternion.FromAxisAngle(b.angularVelocity,spin*h).Multiply(Quaternion.Euler(e.Transform.Rotation));
        e.Transform.WorldRotation=rotation.ToEuler();
      }
      let travel=h;
      const speed=Math.hypot(...b.velocity);
      if(b.continuous && !b.sensor && speed>0 && !b.contour){
        const c=collider(e), dir=new Vector3(...unit(b.velocity));
        const origins=c.half?[c.p,segmentEnd(c,1),segmentEnd(c,-1)]:[c.p];
        const radius=c.r||Math.min(...c.h);
        for(const target of bodies){
          if(e===target||target.Body.sensor||!collides(b,target.Body))continue;
          for(const origin of origins){
            const hit=sweepSphere(target,new Vector3(...origin),dir,radius,speed*travel,true);
            if(hit && hit.Distance>1e-6)travel=Math.min(travel,(hit.Distance+1e-6)/speed);
          }
        }
      }
      move(e, advance(vectorArray(e.Transform.Position), b.velocity, travel));
    }
    for (const ground of entities)
      if (ground.Terrain && ground.Active)
        for (const e of bodies) if (e !== ground && (e.Body.collidesWith & (1<<ground.Layer))) terrainStep(e, ground, h);
    const boxes = bodies.map(collider);
    for(const o of boxes)if(o.b.contour)fitContour(o);
    const {rows,excluded}=jointRows(boxes,h);
    const candidates = boxes.length>=48 ? broadPairs(boxes) : null;
    for (let i = 0; i < boxes.length; i++) {
      const row=candidates?.[i];
      if(candidates&&!row)continue;
      for(let index=0, len=row?row.length:boxes.length-i-1;index<len;index++){
        const j=row?row[index]:index+i+1;
        const a = boxes[i],
          b = boxes[j],
          sum = a.inv + b.inv;
        if(!collides(a.b,b.b)||(excluded.size&&excluded.has(a.e.Id+":"+b.e.Id)))continue;
        const contour = a.b.contour ? a : b.b.contour ? b : null;
        {
          const dx=a.p[0]-b.p[0],dy=a.p[1]-b.p[1],dz=a.p[2]-b.p[2],range=a.bound+b.bound;
          if(dx*dx+dy*dy+dz*dz>range*range||!a.bound||!b.bound)continue;
        }
        const pair = contour ? contourContact(a, b, contour) : overlap(a, b);
        if (!pair) continue;
        const [n, depth] = pair,
          key = a.e.Id + ":" + b.e.Id;
        const point=pair[2]??contactPoint(a,b,n);
        const hit={point:new Vector3(...point),normal:new Vector3(...n),impulse:0};
        next.set(key,[a.e,b.e,hit]);
        if (!sum || a.b.sensor || b.b.sensor) continue;
        resolveContact(a,b,n,depth,point,hit);
      }
    }
    for(let i=0;i<6;i++)for(const solve of rows)solve();
    // Publish each pair before enter, and detach it before exit. A handler
    // can remove a subtree recursively, which closes its live pairs once.
    for (const [key, [a, b, hit]] of contacts) {
      if (next.has(key)) continue;
      contacts.delete(key);
      notifyContact(a, b, "exit",hit);
    }
    for (const [key, pair] of next) {
      const [a, b] = pair;
      if (!a.Active || !b.Active) continue;
      const phase=contacts.has(key)?"stay":"enter";
      contacts.set(key, pair);
      notifyContact(a,b,phase,pair[2]);
    }
  }
}
