// Scene records share the same contract for play, cloning and additive loading.
// Omit the defaults defined by project::Body and DecalProjection only on
// native transfers. Preserve malformed and extended records for validation.
function transferBody(b) {
  if(!b || b.mode!=="Dynamic" || b.sensor!==false || b.contour!==false ||
    b.mass!==1 || b.gravity!==1 || b.layer!==0 || b.collidesWith!==0xffffffff ||
    b.continuous!==false || b.attached!==false || Object.keys(b).length!==17) return b;
  return {shape:b.shape,size:b.size,velocity:b.velocity,angularVelocity:b.angularVelocity,
    lockPosition:b.lockPosition,lockRotation:b.lockRotation,bounce:b.bounce,friction:b.friction};
}
function transferProjection(p) {
  if(p?.depth===0.2 && p.distance===1 && p.angle_fade===0.45 && p.opacity===1 &&
    p.mask===0xffffffff && Object.keys(p).length===5) return undefined;
  return p;
}
function recordOf(entity,transfer=false){
  return {
        id: entity.Id,
        // Sparse transfer for plain rigid bodies and their visuals. Full
        // records still drive cloning and the richer component types.
        components: transfer && !entity.IsBone && !entity.IsSkeleton && !entity.animation &&
          !entity.IsParticleSystem && !entity.IsGroup && !entity.IsFolder && !entity.InputBinding &&
          !entity.AudioSource && !entity.Terrain && !entity.Light && !entity.Instances &&
          !entity.Canvas && !entity.IsBillboard && !entity.IsDecal && !entity.Curve
          ? {parent:entity.Parent?.Id,body:transferBody(entity._body),properties:entity.Properties,
             persistent:entity.Persistent,queryable:entity.Queryable,layer:entity.Layer,
             projection:transferProjection(entity.ProjectionBox)}
          : {
          bone:!!entity.IsBone,skeleton:!!entity.IsSkeleton,animation:entity.animation,particles:entity instanceof ParticleSystem?entity.record():null,
          parent: entity.Parent?.Id ?? null,
          group: entity.IsGroup,
          properties: entity.Properties,
          folder: entity.IsFolder,
          input_binding: entity.InputBinding,
          audio: transfer?mixSource(entity.AudioSource):entity.AudioSource,
          terrain: entity.Terrain,
          body: entity._body, queryable:entity.Queryable,persistent:entity.Persistent,
          light:entity.Light && {...entity.Light,color:vectorArray(entity.Light.color)},
          instances:entity.Instances?.map(t=>({position:finite3(t.Position),rotation:finite3(t.Rotation),scale:finite3(t.Scale)})),
          canvas: entity.Canvas,
          billboard: entity.IsBillboard,
          decal: entity.IsDecal,
          layer: entity.Layer, projection: entity.ProjectionBox,
          curve: entity.Curve,
        },
        name: entity.Name,
        enabled: entity.Enabled,
        mesh: entity.Mesh?.Kind ?? null,
        primitive: entity.Primitive,
        geometry:transfer?entity.Mesh?.pack()??null:null,
        appearance: transfer && entity.Opacity===1 && entity.Visible===true &&
          entity.CastShadow===true && entity.ReceiveShadow===true &&
          entity.RenderLayer===0 && entity.RenderOrder===0 ?
          {tint:vectorArray(entity.ColorTint),submeshes:entity.Mesh?.Submeshes??[],
           material:entity.IsParticleSystem?null:entity.Texture??entity.Material} : {
          tint: vectorArray(entity.ColorTint),submeshes:entity.Mesh?.Submeshes??[],
          opacity:entity.IsParticleSystem?1:entity.Opacity,visible:entity.Visible,cast_shadow:entity.CastShadow,receive_shadow:entity.ReceiveShadow,
          render_layer:entity.RenderLayer,render_order:entity.RenderOrder,
          material: entity.IsParticleSystem?null:entity.Texture ?? entity.Material,
        },
        camera: entity.IsCamera
          ? { ...entity.view(), target:entity.TargetSize, active: entity === usedCamera, frozen: entity.Frozen }
          : null,
        isCamera: entity.IsCamera,
        scripts: entity.Scripts.map((script) => {
          const attached = scriptInstances.find(
            (entry) => entry.entity === entity && entry.scriptName === script.name,
          );
          return {
            name: script.name,
            properties: attached ? serializableProperties(attached.instance) : script.properties || [],
          };
        }),
        position: entity.IsFolder ? [0,0,0] : vectorArray(entity.Transform.Position),
        rotation: entity.IsFolder ? [0,0,0] : vectorArray(entity.Transform.Rotation),
        scale: entity.IsFolder ? [1,1,1] : vectorArray(entity.Transform.Scale),
  };

}
function hydrate(scene,meshes=new Map()){
  const created=new Map();
  try{
      for (const state of scene) {
        const entity = state.components.particles?new ParticleSystem(state.name,state.components.particles,state.id):state.isCamera
          ? new Camera(state.name, state.id)
          : state.mesh
            ? new MeshConstruct(state.name, meshes.get(state.id)??GeometryMesh.fromKey(state.mesh, state.primitive), state.id)
            : state.components.bone?new Bone(state.name,null,state.id):state.components.skeleton?new Skeleton(state.name,state.id):new Construct(state.name, null, false, state.id);
        created.set(state.id,entity);
        entity.Enabled = Boolean(state.enabled);
        entity.Transform = new Transform(
          new Vector3(...state.position),
          new Vector3(...state.rotation),
          new Vector3(...state.scale),
        );
        applyAppearance(entity, state);
        entity.Scripts = state.scripts || [];
        entity._body = state.components.body;
        entity.IsGroup = state.components.group;
        entity.Canvas = state.components.canvas;entity.animation=state.components.animation;bindMotion(entity);
        applySpatialComponents(entity, state.components);
      }
      for (const state of scene)
        if (state.components.parent != null)
          created.get(state.id).Parent = created.get(state.components.parent)??null;
  }catch(error){for(const e of created.values())removeTree(e);throw error}
  return [...created.values()];
}
function remapRecords(records){
  const ids=new Map(records.map(r=>[r.id,nextEntityId++]));
  for(const r of records){
    r.id=ids.get(r.id);
    r.components.parent=ids.get(r.components.parent)??null;
    for(const s of r.scripts)for(const p of s.properties)
      if(p.type==="entity"&&ids.has(p.value))p.value=ids.get(p.value);
  }
}
function instantiate(records,options={},originals){
  const meshes=new Map();
  remapRecords(records);
  records.forEach((r,i)=>{
    if(r.isCamera)r.camera.active=false;
    if(originals?.[i].Mesh)meshes.set(r.id,originals[i].Mesh);
  });
  const copies=hydrate(records,meshes),roots=copies.filter(e=>!e.Parent);
  try{
    for(const root of roots){
      if(options.parent)root.Parent=options.parent;
      if(options.name)root.Name=options.name;
      if(root.IsFolder)continue;
      if(options.position)root.Position=options.position;
      if(options.rotation)root.Rotation=options.rotation;
      if(options.scale)root.Scale=options.scale;
    }
  }catch(error){for(const e of copies)removeTree(e);throw error}
  EngineHost.bootstrap(copies);
  return roots;
}
Construct.prototype.Clone=function(options={}){
  if(!this.IsAlive)throw Error("Cannot clone a removed construct");
  const originals=[this];
  for(const e of originals)originals.push(...e.Children);
  const records=JSON.parse(JSON.stringify(originals.map(e=>recordOf(e))));
  return instantiate(records,{parent:this.Parent,...options},originals)[0];
};

let savedData=null;
function storeData(){
  return savedData??=JSON.parse(__projectIO("read",""));
}
function writeSave(next){
  const json=JSON.stringify(next);
  __projectIO("write",json);
  savedData=JSON.parse(json);
}
const Storage=Object.freeze({
  Get(key,fallback=null){
    const data=storeData().values;
    return data&&Object.hasOwn(data,key)?JSON.parse(JSON.stringify(data[key])):fallback;
  },
  Set(key,value){
    if(typeof key!=="string"||!key||JSON.stringify(value)===undefined)throw TypeError("Expected a key and JSON value");
    const data=storeData();
    writeSave({...data,values:{...data.values,[key]:value}});
  },
  Remove(key){
    const data=storeData(),values={...data.values};
    delete values[key]; writeSave({...data,values});
  }
});

const debugLines=[];
Object.assign(Out,{
  DrawLine(start,end,color=new Color(0,1,.6),duration=0){
    if(!Number.isFinite(duration)||duration<0||!(color instanceof Color))throw TypeError("Expected Color and nonnegative duration");
    if(debugLines.length>=16384)throw RangeError("Debug line budget exceeded");
    debugLines.push({a:finite3(start),b:finite3(end),color:color.ToBytes(),until:uptime+duration});
  },
  DrawRay(origin,delta,color,duration){Out.DrawLine(origin,Vector3.Add(origin,delta),color,duration)},
  DrawBox(center,size,color,duration){
    const points=corners({p:finite3(center),axes:basis,h:finite3(size).map(x=>x*.5)});
    for(let i=0;i<8;i++)for(const bit of [1,2,4])if(!(i&bit))Out.DrawLine(points[i],points[i|bit],color,duration);
  },
});
