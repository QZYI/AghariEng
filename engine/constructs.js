function terrainData(record) {
  if (!record) return null;
  const cells=record.resolution??64, side=cells+1;
  const edge = 256;
  const maps = (record.weights ?? []).map((runs) => {
    const data = new Uint8Array(edge * edge);
    let at = 0;
    for (const run of runs) {
      data.fill(run & 255, at, at + (run >>> 8));
      at += run >>> 8;
    }
    return data;
  });
  const pack = (data) => {
    const runs = [];
    for (let i=0, start=0; i<data.length; ++i) {
      if (data[i] !== data[i+1]) {
        runs.push(((i+1-start)<<8) | data[i]);
        start = i+1;
      }
    }
    return runs;
  };
  let dirty = false;
  const coords = (x,z) => {
    if (![x,z].every(v => Number.isFinite(v) && Math.abs(v)<=record.size/2))
      throw RangeError("Coordinates outside terrain");
    return [x/record.size+0.5,z/record.size+0.5];
  };
  const cell = (x,z) => {
    const [u,v] = coords(x,z).map(f=>Math.min(edge-1,Math.floor(f*edge)));
    return v*edge+u;
  };
  const checkSlot = (slot) => {
    if (!Number.isInteger(slot) || slot<0 || slot>record.materials.length || slot>32)
      throw RangeError("Invalid terrain material slot");
  };
  return Object.assign(record, {
    HeightAt(x,z) {
      const [u,v] = coords(x,z).map(f=>f*cells);
      const i=Math.min(cells-1,Math.floor(u)), j=Math.min(cells-1,Math.floor(v));
      const k=j*side+i, a=u-i, b=v-j, h=this.heights;
      return a+b<=1 ? h[k]*(1-a-b)+h[k+1]*a+h[k+side]*b :
        h[k+(side+1)]*(a+b-1)+h[k+1]*(1-b)+h[k+side]*(1-a);
    },
    SetHeight(x,z,height) {
      if (!Number.isFinite(Math.fround(height))) throw RangeError("Invalid height");
      const [i,j]=coords(x,z).map(f=>Math.round(f*cells));
      this.heights[j*side+i]=Math.fround(height);
    },
    SetHeights(data) {
      if (!(data instanceof Float32Array) || data.length!==side*side || !data.every(Number.isFinite))
        throw TypeError("Expected (resolution + 1) squared finite Float32 heights");
      this.heights=Array.from(data);
    },
    PaintAt(x,z,slot) {
      checkSlot(slot);
      const k=cell(x,z);
      return (slot===0 ? 255-maps.reduce((sum,m)=>sum+m[k],0) : maps[slot-1]?.[k] ?? 0)/255;
    },
    SetPaint(x,z,slot,strength=1) {
      checkSlot(slot);
      if (!Number.isFinite(strength) || strength<0 || strength>1) throw RangeError("Invalid paint strength");
      const k=cell(x,z);
      while (maps.length<slot) maps.push(new Uint8Array(edge*edge));
      let sum=0;
      maps.forEach((m,i)=>{
        const prev=Math.round(sum);
        sum+=m[k]*(1-strength)+(i+1===slot?255*strength:0);
        m[k]=Math.round(sum)-prev;
      });
      dirty=true;
    },
    toJSON() {
      if (dirty) {
        this.weights=maps.map(pack);
        dirty=false;
      }
      return {...this,toJSON:undefined};
    }
  });
}
Object.assign(Construct, {
  Folder(name = "Folder") {
    const e = new Construct(name);
    e.IsFolder = true;
    return e;
  },
  InputBinding(action, controls = []) {
    const e = new Construct(action);
    e.InputBinding = { action, controls: [...controls] };
    return e;
  },
  AudioSource(name = "AudioSource", clip = null) {
    const e = new Construct(name);
    e.AudioSource = {
      clip,
      volume: 1,bus:'Master',
      pitch: 1,
      looping: false,
      playing: false,
      paused: false,
      generation: 0,
      spatial: false,
      range: 20,
    };
    return e;
  },
  Terrain(name = "Terrain", size = 32,resolution=64) {
    if(!Number.isInteger(resolution)||resolution<8||resolution>512)throw RangeError("Terrain resolution must be 8–512");
    const e = new Construct(name);
    e.Terrain = terrainData({
      size,
      resolution,dyntopo:false,mixer:{},
      heights: Array((resolution+1)**2).fill(0),
      weights: [],
      materials: [],
      grass: Array(resolution**2).fill(false),
      water: false,
      level: 0,
    });
    return e;
  },
});
function source(e) {
  if (!e?.AudioSource || entityById.get(e.Id) !== e) throw TypeError("Expected live AudioSource");
  return e.AudioSource;
}
const shaderSources = new Map();
const mapSlots = ["ColorMap","NormalMap","RoughnessMap","MetalnessMap","AlbedoMap","AOMap","DisplacementMap","OpacityMap","EmissiveMap"];
let nextMaterial = 0;
const materialRecord = key => {
  const mat = shaderSources.get(key);
  if (!mat) throw Error("Unknown runtime material");
  return mat;
};
function uniformIndex(m,slot) {
  const index = typeof slot === "string" ? m.names?.indexOf(slot) : slot;
  if (!Number.isInteger(index) || index < 0 || index >= 16) throw RangeError("Unknown uniform slot");
  return index;
}
function setUniform(key,slot,components) {
  const m=materialRecord(key), index=uniformIndex(m,slot);
  const values = Array.from(components);
  if (!values.length || values.length > 4 || !values.every(Number.isFinite)) throw TypeError("Expected finite uniform values");
  while(values.length<4) values.push(0);
  m.uniforms ??= [];
  while(m.uniforms.length<=index) m.uniforms.push([0,0,0,0]);
  m.uniforms[index]=values;
}
const Material = Object.freeze({MapSlot:enumOf(mapSlots),Filter:enumOf(["Nearest","Bilinear","Trilinear"]),
Surface:enumOf(["Standard","Cloud","Water","Grass"]),
  Load(path) {
    const {names=[],uniforms=[],source,shader,...settings}=JSON.parse(__projectIO("material",path));
    const key=Material.Create({...settings,names,...(source?{source}:{}),...(shader?{shader}:{})});
    materialRecord(key).uniforms=uniforms;
    return key;
  },
  GetVector(key,slot){
    const m=materialRecord(key);
    const index=uniformIndex(m,slot);
    return (m.uniforms?.[index]??[0,0,0,0]).slice();
  },
  GetFloat(key,slot){return Material.GetVector(key,slot)[0];},
  Create({name, names=[], maps={}, ...options}={}) {
    if (!Array.isArray(names) || names.length>16 || !names.every(v=>typeof v==="string" && v.length) || new Set(names).size!==names.length)
      throw Error("Specify up to 16 unique uniform names");
    for (const field of Object.keys(options)) {
      if (!["physics","filter","source","shader","surface","roughness","metalness","displacement","tiling","motion","opacity","intensity","emissive"].includes(field))
        throw Error("Unknown material setting "+field);
    }
    if(options.physics){
      options.physics={enabled:false,friction:0.5,bounce:0.1,...options.physics};
      const {enabled,friction,bounce}=options.physics;
      if(typeof enabled!=="boolean"||![friction,bounce].every(x=>Number.isFinite(x)&&x>=0&&x<=1)) throw TypeError("Invalid material physics");
    }
    const key="runtime:material:"+(++nextMaterial)+"-"+(name??"surface")+".mat";
    if(options.emissive instanceof Color)options.emissive=vectorArray(options.emissive);
    const m=JSON.parse(JSON.stringify({...options,maps:{}}));
    Object.defineProperty(m,"names",{value:names.slice()});
    shaderSources.set(key,m);
    try {
      for (const [slot,path] of Object.entries(maps)) Material.SetTexture(key,slot,path);
      for (const prop of ["intensity","opacity","roughness","metalness","displacement","tiling","motion"]) {
        if (prop in m && !Number.isFinite(m[prop])) throw TypeError("Expected a finite "+prop);
      }
      if (m.emissive && (!Array.isArray(m.emissive)||m.emissive.length!==3||!m.emissive.every(Number.isFinite))) throw TypeError("Expected RGB");
      for(const field of ["shader","source"])if(field in m && typeof m[field]!=="string") throw TypeError("Expected a shader string");
      if ("surface" in m && !["Standard","Cloud","Grass","Water"].includes(m.surface)) throw Error("Unknown surface");
      if ("filter" in m && !["Nearest","Bilinear","Trilinear"].includes(m.filter)) throw Error("Unknown filter");
    } catch (e) {shaderSources.delete(key);throw e;}
    return key;
  },
  SetFloat(key,slot,value) { setUniform(key,slot,[value]); },
  SetVector(key,slot,value) { setUniform(key,slot,value instanceof Vector3?vectorArray(value):value); },
  SetColor(key,slot,value) { if(value instanceof Color)value=value.toJSON(); setUniform(key,slot,value.length===3?[...value,1]:value); },
  SetTexture(key,slot,path) {
    if (!mapSlots.includes(slot)) throw Error("Unknown material map "+slot);
    const maps=materialRecord(key).maps??={};
    if (path===null) delete maps[slot];
    else if (typeof path==="string" && path.length) maps[slot]=path;
    else throw TypeError("Expected an image key");
  },
  Dispose(key){Shader.Dispose(key);}
});
// Send source across the V8 boundary only when the script changes the effect.
let pendingPost;
function takePost(){
  const change=pendingPost;
  pendingPost=undefined;
  return change;
}
const Shader = Object.freeze({
  LoadSource(path){
    if(typeof path!=="string"||!path.endsWith(".wgsl"))throw TypeError("Expected a WGSL asset path");
    return __projectIO("shader",path);
  },
  SetPostProcess(source,params=[0,0,0,0]){
    if(source!==null && (typeof source!=="string"||!source.trim()||source.length>262144))
      throw TypeError("Expected WGSL source or null");
    if(!Array.isArray(params)||params.length!==4||!params.every(x=>Number.isFinite(x)&&Number.isFinite(Math.fround(x))))
      throw TypeError("Expected four finite post-process parameters");
    pendingPost={source,params:[...params]};
  },
  SetFloat:Material.SetFloat, SetVector:Material.SetVector, SetColor:Material.SetColor, SetTexture:Material.SetTexture,
  Publish(name, source) {
    if (!name || typeof source !== "string" || !source.trim() || source.length > 262144)
      throw Error("Invalid shader name or source");
    const key = "runtime:shader:" + name + ".mat";
    shaderSources.set(key, {source});
    return key;
  },
  Dispose(key) {
    if (entities.some((e) => e.Material === key||e.Mesh?.Submeshes?.some(p=>p.material===key))) throw Error("Shader still in use");
    shaderSources.delete(key);
  },
});
const buses=new Map(),audioFades=new Map();
let master=1;
function volume(v){
  if(!Number.isFinite(v)||v<0||v>4)throw RangeError("Expected audio gain in [0,4]");
  return v;
}
function pitchValue(v){
  if(!Number.isFinite(v)||v<0.05||v>4)throw RangeError("Expected pitch in [0.05,4]");
  return v;
}
function updateAudio(){
  for(const [e,f] of audioFades){
    if(!e.IsAlive||!e.AudioSource){audioFades.delete(e);continue;}
    const t=Math.min(1,(uptime-f.start)/f.seconds);
    source(e).volume=Mathf.Lerp(f.from,f.to,t);
    if(t>=1)audioFades.delete(e);
  }
}
function mixSource(s){return s&&{...s,gain:master*(buses.get(s.bus??"Master")??1)}}
const Audio = Object.freeze({
  SetMasterVolume(v){master=volume(v)},
  get MasterVolume(){return master},
  set MasterVolume(v){master=volume(v)},
  SetBusVolume(name,v){buses.set(name,volume(v))},
  GetBusVolume(name){return buses.get(name)??1},
  SetPosition(e,v){source(e);e.Position=finite3(v)},
  Fade(e,to,seconds){
    if(!Number.isFinite(seconds)||seconds<0)throw RangeError("Invalid seconds");
    const from=source(e).volume;
    if(!seconds)return Audio.SetVolume(e,to);
    audioFades.set(e,{start:uptime,from,to:volume(to),seconds});
  },
  Play(target, options = {}) {
    if("volume" in options)volume(options.volume);
    if("pitch" in options)pitchValue(options.pitch);
    const e = typeof target === "string" ? Construct.AudioSource(target, target) : target;
    const s = source(e);
    Object.assign(s, options, { playing: true, paused: false, generation: s.generation + 1 });
    e.Emit("play", s.clip);
    return e;
  },
  Stop(e) {
    source(e).playing = false;
    e.Emit("stop");
  },
  Pause(e) {
    source(e).paused = true;
    e.Emit("pause");
  },
  Resume(e) {
    source(e).paused = false;
    e.Emit("resume");
  },
  SetVolume(e, gain) {
    source(e).volume=volume(gain);
    audioFades.delete(e);
  },
  SetPitch(e, pitch) {
    source(e).pitch = pitchValue(pitch);
  },
});
function terrainStep(e, ground, h) {
  const t = ground.Terrain,
    b = e.Body;
  if (b.sensor || b.mode !== "Dynamic") return;
  const p = ground.WorldToLocalPoint(e.Transform.Position),
    cells=t.resolution??64,side=cells+1,
    gx = (p.X / t.size + 0.5) * cells,
    gz = (p.Z / t.size + 0.5) * cells;
  if (Math.abs(p.X)>t.size/2 || Math.abs(p.Z)>t.size/2) return;
  const x = Math.min(cells-1,Math.floor(gx)), z = Math.min(cells-1,Math.floor(gz));
  // Positive boundaries sample the last vertex but belong to cell cells-1.
  const height = t.HeightAt(p.X,p.Z);
  const box = collider(e),
    scale = ground.Transform.Scale.Y;
  if(b.contour){fitContour(box);if(!box.bound)return;}
  const extent = (box.r ? box.r + box.half*Math.abs(box.axes[1][1]) : extentOn(box, basis[1])) / scale;
  const v = b.velocity;
  if (t.water && t.level > height) {
    const fraction = Math.min(1, Math.max(0, (t.level + extent - p.Y) / (2 * extent)));
    if (fraction > 0) {
      const volume = box.r ? (4 * Math.PI * box.r ** 3) / 3 : 8 * box.h[0] * box.h[1] * box.h[2];
      v[1] += Math.min(5, (volume * 1000) / b.mass) * fraction * 9.81 * h;
      for (let j = 0; j < 3; j++) v[j] *= Math.exp(-3.4 * fraction * h);
    }
  }
  // Match the exact diagonal and scale used by Terrain.HeightAt. At the
  // outside boundary keep the sampled point support of the last cell.
  const k=z*side+x, heights=t.heights, upper=(gx-x)+(gz-z)>1;
  const dx=upper?heights[k+(side+1)]-heights[k+side]:heights[k+1]-heights[k];
  const dz=upper?heights[k+(side+1)]-heights[k+1]:heights[k+side]-heights[k];
  const s=ground.Transform.Scale;
  const edge=gx===0||gx===cells||gz===0||gz===cells;
  const n=edge?basis[1]:unit(rotate([-dx*scale*cells/(s.X*t.size),1,-dz*scale*cells/(s.Z*t.size)],vectorArray(ground.Rotation)));
  const point=support(box,scale3(n,-1));
  const depth=dot(sub(box.p,point),n)-(p.Y-height)*scale*n[1];
  if(depth>=0){
    const floor={inv:0,p:point,b:{mode:"Static",bounce:0,friction:b.friction}};
    resolveContact(floor,box,n,depth,point,{impulse:0});
    if(t.grass[z*cells+x])b.velocity=scale3(b.velocity,Math.exp(-2*h));
  }
}
function updateBindings() {
  for (const e of entities) {
    const b = e.InputBinding;
    if (!e.Active || !b) continue;
    for (const [keys, phase] of [
      [pressed, "pressed"],
      [released, "released"],
    ]) {
      if (b.controls.some((k) => keys.has(k))) {
        e.Emit(phase, b.action);
        Scene.Emit(b.action, { phase, source: e });
      }
    }
  }
}
