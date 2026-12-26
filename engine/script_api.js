(() => {
  const classMetadataKey = Symbol.for("aghari.engine.classMetadata");
  const propertyMetadataKey = Symbol.for("aghari.engine.propertyMetadata");
  const scriptTypes = [];
  const entities = [];
  const entityById = new Map();
  const childrenOf = new WeakMap();
  let scriptInstances = [];
  const failedScriptInstances = new WeakSet();
  const fixedStepSeconds = 1 / 60;
  const fixedAccumulators = new WeakMap();
  const consoleLines = [];
  const consoleInputLines = [];
  const componentSnapshots = new WeakMap();
  const assetMeshes = new Map();
  const viewportDebug = { ShowWireframe: false, ShowNormals: false, ShowColliders:false };
  let runtimeDebugEnabled = true;
  let currentConsoleInput = null;
  let nextEntityId = 0;
  let nextMeshId = 1;
  let snapshotNumber = 0;
  const transfers = [];

  const Console = {
    Oneln(...values) {
      appendConsoleEntry(values.map((value) => String(value)).join(" "));
    },

    Getln() {
      if (currentConsoleInput !== null) {
        const line = currentConsoleInput;
        currentConsoleInput = null;
        consoleInputLines.pop();
        return line;
      }
      return consoleInputLines.shift() ?? "";
    },
  };

  globalThis.console = Object.assign(globalThis.console ?? {}, { log: Console.Oneln });

  const appendConsoleEntry = (message, stack = new Error().stack || "", level) => {
    const severity = /^error\b|^uncaught\b/i.test(message)
      ? "error"
      : /^warning\b/i.test(message)
        ? "warning"
        : "info";
    consoleLines.push({
      message,
      severity:level??severity,
      timestamp: new Date().toISOString(),
      stack,
    });
    if (consoleLines.length > 500) consoleLines.shift();
  };

  const reportScriptError = (scriptName, hook, error) => {
    const detail = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
    appendConsoleEntry(
      `Error in ${scriptName}.${hook}: ${detail}`,
      error instanceof Error ? error.stack || "" : new Error().stack || "",
    );
  };

  let errorPolicy="disable";
  function runHook(name,dt){
    for(const {instance} of scriptInstances)
      if(instance.Enabled && instance.entity?.Active!==false && !failedScriptInstances.has(instance) &&
          instance[name]!==Runtime.prototype[name])callScriptHook(instance,name,dt);
  }
  const callScriptHook = (instance, hook, ...args) => {
    const previous = activeOwner;
    activeOwner = instance.entity;
    try {
      instance[hook](...args);
      return true;
    } catch (error) {
      if(errorPolicy==="disable")failedScriptInstances.add(instance);
      if(errorPolicy==="pause")Scene.Paused=true;
      reportScriptError(instance.constructor.name, hook, error);
      return false;
    } finally {
      activeOwner = previous;
    }
  };

  const Out = {
    Console,
    Viewport: viewportDebug,
    get HookErrorPolicy(){return errorPolicy},
    set HookErrorPolicy(v){if(!["disable","pause","log"].includes(v))throw RangeError("Invalid error policy");errorPolicy=v},
    get EnableRuntimeDebug() {
      return runtimeDebugEnabled;
    },
    set EnableRuntimeDebug(enabled) {
      runtimeDebugEnabled = Boolean(enabled);
    },
  };

  const setClassMetadata = (target, key, value) => {
    const metadata = Object.hasOwn(target, classMetadataKey)
      ? target[classMetadataKey]
      : { ...(target[classMetadataKey] || {}) };
    metadata[key] = value;
    Object.defineProperty(target, classMetadataKey, { value: metadata });
    return target;
  };

  const classMarker =
    (key, value = true) =>
    (target) =>
      setClassMetadata(target, key, value);

  const propertyMarker =
    (key, value = true) =>
    (target, propertyName) => {
      const constructor = target.constructor;
      const metadata = Object.hasOwn(constructor, propertyMetadataKey)
        ? constructor[propertyMetadataKey]
        : { ...(constructor[propertyMetadataKey] || {}) };
      metadata[propertyName] = { ...(metadata[propertyName] || {}), [key]: value };
      Object.defineProperty(constructor, propertyMetadataKey, { value: metadata });
    };

  const serializedPropertyName = (propertyName) =>
    typeof propertyName === "symbol"
      ? `@symbol:${Symbol.keyFor(propertyName) ?? propertyName.description ?? ""}`
      : propertyName;

  class Vector3 {
    constructor(X = 0, Y = 0, Z = 0) {
      this.X = X;
      this.Y = Y;
      this.Z = Z;
    }
  }

  class Transform {
    constructor(Position = new Vector3(), Rotation = new Vector3(), Scale = new Vector3(1, 1, 1)) {
      this.Position = asVector(Position);
      this.Rotation = asVector(Rotation);
      this.Scale = asVector(Scale);
    }
  }

  const Primitive = Object.freeze({
    Cube: "cube",
    Torus: "torus",
    Cylinder: "cylinder",
    Sphere: "sphere",
    Plane: "plane",
  });

  class GeometryMesh {
    constructor(Kind, Primitive, data) {
      this.Kind = Kind;
      this.Primitive = Primitive;
      this._source = data;
      this.serial = nextMeshId++;
      this.Submeshes=[];
      this.dirty = false;
      this.lastSnapshot = -1;
      this.topologyDirty = true;
    }

    // Most render-only instances never need their own mutable vertex streams.
    #materialize() {
      const data = this._source;
      const streams = {
        Vertices: data.vertices.map(([p]) => new Vector3(...p)),
        Normals: data.vertices.map(([, n]) => new Vector3(...n)),
        Colors: data.vertices.map(([, , c]) => new Vector3(...c)),
        Indices: [...data.indices],
        UVs: data.uvs.map((uv) => [...uv]),
      };
      for (const [key, value] of Object.entries(streams))
        Object.defineProperty(this, key, { value, writable: true, enumerable: true });
      this._source = null;
      return streams;
    }
    get Vertices() {
      return this.#materialize().Vertices;
    }
    get Normals() {
      return this.#materialize().Normals;
    }
    get Colors() {
      return this.#materialize().Colors;
    }
    get Indices() {
      return this.#materialize().Indices;
    }
    get UVs() {
      return this.#materialize().UVs;
    }
    static CreatePrimitive(primitive) {
      if (!Object.values(Primitive).includes(primitive)) {
        throw new Error(`Unknown mesh primitive "${primitive}"`);
      }
      const data = meshSource(primitive);
      if (!data) throw new Error(`Primitive mesh "${primitive}" is unavailable`);
      return new GeometryMesh(primitive, primitive, data);
    }

    static LoadFromPath(path) {
      if (typeof path !== "string" || path.trim() === "") {
        throw new Error("Geometry.Mesh.LoadFromPath requires an asset path");
      }
      const normalized = path
        .trim()
        .replace(/\\/g, "/")
        .replace(/^assets\//, "");
      if (
        normalized.startsWith("/") ||
        normalized.split("/").some((part) => part === ".." || part === "")
      ) {
        throw new Error("Mesh asset path must stay inside the assets folder");
      }
      const key = `asset:${normalized}`;
      const data = meshSource(key);
      if (!data) throw new Error(`Mesh asset "${normalized}" was not found`);
      return new GeometryMesh(key, null, data);
    }

    GetVertex(index) {
      this.#checkVertexIndex(index);
      return this.Vertices[index];
    }

    SetVertices(data){
      if(!(data instanceof Float32Array)||data.length!==this.VertexCount*3)
        throw RangeError("Expected three finite float32 values per vertex");
      for(let i=0;i<data.length;i++) if(!Number.isFinite(data[i]))throw RangeError("Expected finite vertex data");
      const vertices=this.Vertices;
      for(let i=0,k=0;i<vertices.length;i++){
        const v=vertices[i];v.X=data[k++];v.Y=data[k++];v.Z=data[k++];
      }
      this.dirty=true;
    }
    get Bounds(){
      if(!this.VertexCount)return null;
      const lo=[Infinity,Infinity,Infinity],hi=[-Infinity,-Infinity,-Infinity];
      for(const v of this.Vertices){
        const p=vectorArray(v);
        for(let i=0;i<3;i++){lo[i]=Math.min(lo[i],p[i]);hi[i]=Math.max(hi[i],p[i]);}
      }
      return {min:new Vector3(...lo),max:new Vector3(...hi)};
    }
    get Tangents(){
      const sums=this.Vertices.map(()=>[0,0,0]);
      for(let i=0;i<this.Indices.length;i+=3){
        const [a,b,c]=this.Indices.slice(i,i+3),[u,v]=this.UVs[a];
        const du=this.UVs[b][0]-u,dv=this.UVs[b][1]-v,eu=this.UVs[c][0]-u,ev=this.UVs[c][1]-v;
        const det=du*ev-dv*eu;
        if(Math.abs(det)<1e-10)continue;
        const t=this.Vertices[b].Subtract(this.Vertices[a]).Scale(ev).Subtract(this.Vertices[c].Subtract(this.Vertices[a]).Scale(dv)).Scale(1/det);
        for(const j of [a,b,c])sums[j]=advance(sums[j],vectorArray(t),1);
      }
      return sums.map((s,i)=>{
        const n=this.Normals[i],t=Vector3.Unproject(s,n);
        return (t.Length()>1e-6?t:n.Cross(Math.abs(n.X)<.8?basis[0]:basis[1])).Normalized();
      });
    }
    SetSubmeshes(parts){
      this.Submeshes=parts.map(({start,count,material=null})=>{
        if(!Number.isInteger(start)||!Number.isInteger(count)||start<0||start%3||count<=0||count%3||start+count>this.Indices.length)throw RangeError("Expected triangle index ranges");
        if(material!==null && (typeof material!=="string"||!/(\.mat|\.ahimage)$/.test(material)))throw TypeError("Invalid submesh material");
        return {start,count,material};
      });
    }
    SetVertex(index, vertex) {
      this.#checkVertexIndex(index);
      if (!(vertex instanceof Vector3)) {
        throw new Error("Mesh vertex must be a Vector3");
      }
      if (!vectorArray(vertex).every(Number.isFinite)) throw new Error("Mesh position must be finite");
      this.Vertices[index] = vertex;
      this.dirty = true;
    }

    SetVertexPosition(index, x, y, z) {
      this.#checkVertexIndex(index);
      if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z)) {
        throw new Error("Mesh vertex position values must be finite numbers");
      }
      const vertex = this.Vertices[index];
      vertex.X = x;
      vertex.Y = y;
      vertex.Z = z;
      this.dirty = true;
    }

    AddVertex(vertex, normal = new Vector3(0, 1, 0), color = new Vector3(0.25, 0.72, 0.9)) {
      if(Array.isArray(normal))normal=asVector(normal);
      if (!(vertex instanceof Vector3) || !(normal instanceof Vector3) || !(color instanceof Vector3)) {
        throw new Error("Mesh vertex, normal, and color values must be Vector3 instances");
      }
      this.Vertices.push(vertex);
      this.Normals.push(normal);
      this.Colors.push(color);
      this.UVs.push([0, 0]);
      this.topologyDirty = true;
      this.dirty = true;
      return this.Vertices.length - 1;
    }

    RemoveVertex(index) {
      this.#checkVertexIndex(index);
      this.Submeshes=[];
      this.Vertices.splice(index, 1);
      this.Normals.splice(index, 1);
      this.Colors.splice(index, 1);
      this.UVs.splice(index, 1);
      const remaining = [];
      for (let triangle = 0; triangle < this.Indices.length; triangle += 3) {
        const face = this.Indices.slice(triangle, triangle + 3);
        if (face.length === 3 && !face.includes(index)) {
          remaining.push(...face.map((vertex) => (vertex > index ? vertex - 1 : vertex)));
        }
      }
      this.Indices = remaining;
      this.topologyDirty = true;
      this.dirty = true;
    }

    SetIndex(index, vertexIndex) {
      if (!Number.isInteger(index) || index < 0 || index >= this.Indices.length) {
        throw new Error(`Mesh index position ${index} is out of range`);
      }
      this.#checkVertexIndex(vertexIndex);
      this.Indices[index] = vertexIndex;
      this.topologyDirty = true;
      this.dirty = true;
    }

    AddTriangle(a, b, c) {
      this.#checkVertexIndex(a);
      this.#checkVertexIndex(b);
      this.#checkVertexIndex(c);
      this.Indices.push(a, b, c);
      this.topologyDirty = true;
      this.dirty = true;
    }

    Clear() {
      if (this._source) this.#materialize();
      this.Submeshes=[];
      this.Vertices = [];
      this.Normals = [];
      this.Colors = [];
      this.UVs = [];
      this.Indices = [];
      this.topologyDirty = true;
      this.dirty = true;
    }

    RecalculateNormals() {
      if (this.Normals.length !== this.Vertices.length) {
        this.Normals = this.Vertices.map(() => new Vector3());
      } else {
        for (let index = 0; index < this.Normals.length; index++) {
          const normal = this.Normals[index];
          normal.X = 0;
          normal.Y = 0;
          normal.Z = 0;
        }
      }
      for (let triangle = 0; triangle < this.Indices.length; triangle += 3) {
        const a = this.Indices[triangle];
        const b = this.Indices[triangle + 1];
        const c = this.Indices[triangle + 2];
        if (c === undefined) throw new Error("Mesh indices must contain complete triangles");
        this.#checkVertexIndex(a);
        this.#checkVertexIndex(b);
        this.#checkVertexIndex(c);
        const first = this.Vertices[a];
        const second = this.Vertices[b];
        const third = this.Vertices[c];
        const abX = second.X - first.X;
        const abY = second.Y - first.Y;
        const abZ = second.Z - first.Z;
        const acX = third.X - first.X;
        const acY = third.Y - first.Y;
        const acZ = third.Z - first.Z;
        const normalX = abY * acZ - abZ * acY;
        const normalY = abZ * acX - abX * acZ;
        const normalZ = abX * acY - abY * acX;
        let current = this.Normals[a];
        current.X += normalX;
        current.Y += normalY;
        current.Z += normalZ;
        current = this.Normals[b];
        current.X += normalX;
        current.Y += normalY;
        current.Z += normalZ;
        current = this.Normals[c];
        current.X += normalX;
        current.Y += normalY;
        current.Z += normalZ;
      }
      for (let index = 0; index < this.Normals.length; index++) {
        const normal = this.Normals[index];
        const length = Math.sqrt(normal.X * normal.X + normal.Y * normal.Y + normal.Z * normal.Z);
        if (length > 0) {
          normal.X /= length;
          normal.Y /= length;
          normal.Z /= length;
        } else {
          normal.X = 0;
          normal.Y = 1;
          normal.Z = 0;
        }
      }
      this.dirty = true;
    }

    get VertexCount() {
      return this._source?.vertices.length ?? this.Vertices.length;
    }

    get TriangleCount() {
      return (this._source?.indices.length ?? this.Indices.length) / 3;
    }

    // Reuse storage between updates. The host copies each typed view once.
    pack() {
      if (this.dirty) {
        const count = this.Vertices.length;
        if (this.packed?.length !== count * 11) this.packed = new Float32Array(count * 11);
        const dst = this.packed;
        for (let i = 0, k = 0; i < count; i++) {
          const p = this.Vertices[i],
            n = this.Normals[i],
            c = this.Colors[i],
            uv = this.UVs[i];
          dst[k++] = p.X;
          dst[k++] = p.Y;
          dst[k++] = p.Z;
          dst[k++] = n.X;
          dst[k++] = n.Y;
          dst[k++] = n.Z;
          if (this.topologyDirty) {
            dst[k] = c.X;
            dst[k + 1] = c.Y;
            dst[k + 2] = c.Z;
            dst[k + 3] = uv[0];
            dst[k + 4] = uv[1];
          }
          k += 5;
        }
        if (this.topologyDirty) {
          this.faces = Uint32Array.from(this.Indices);
          this.topologyDirty = false;
        }
      }
      if (!this.packed) return null;
      // The native cache evicts geometry once no entity references it.
      if (this.dirty || this.lastSnapshot < snapshotNumber - 1) {
        transfers.push(this.serial, this.packed, this.faces);
        this.dirty = false;
      }
      this.lastSnapshot = snapshotNumber;
      return this.serial;
    }

    #checkVertexIndex(index) {
      if (!Number.isInteger(index) || index < 0 || index >= this.Vertices.length) {
        throw new Error(`Mesh vertex index ${index} is out of range`);
      }
    }
  }

  const Geometry = Object.freeze({
    Primitive,
    Mesh: GeometryMesh,
  });

  class Construct {
    constructor(Name, mesh = null, isCamera = false, id = null) {
      const entityId = id ?? nextEntityId;
      Object.defineProperty(this, "Id", { value: entityId, enumerable: true });
      nextEntityId = Math.max(nextEntityId, entityId + 1);
      this.Name = Name;
      this.Properties = Object.create(null);
      this.IsFolder = false;
      this.AudioSource = null;
      this.InputBinding = null;
      this.Terrain = null;
      this._mesh = mesh;
      this.Primitive = mesh?.Primitive ?? null;
      this.IsCamera = isCamera;
      this.ColorTint = new Vector3(1, 1, 1);
      this.Material = null;
      this.Transform = new Transform();
      this.Enabled = true;
      this.Scripts = [];
      childrenOf.set(this, new Set());
      this._parent = null;
      this.IsGroup = false;
      this._body = null;
      this.Queryable=true;
      this.Persistent=false;this.Light=null;this.Instances=null;
      this.Visible=this.CastShadow=this.ReceiveShadow=true;this.Opacity=1;this.RenderOrder=this.RenderLayer=0;
      this.Canvas = null;
      this.IsBillboard = this.IsDecal = false;
      this.Layer=0;
      this.ProjectionBox={depth:0.2,distance:1,angle_fade:0.45,opacity:1,mask:0xffffffff};
      this.Curve = null;
      this.Texture = null;
      entities.push(this);
      entityById.set(this.Id, this);
    }

    get Animator(){return players.get(this)??null;} get IsAlive() { return entityById.get(this.Id)===this; }
    get Body() { return this._body ?? (this.Mesh ? this.Parent?._body ?? contourOwner(this)?._body ?? null : null); }
    get IsDynamic() { return !!this._body?.contour; }
    get IsRigidBody() { return !!this._body && !this.IsDynamic; }
    get Position(){return this.Transform.Position}
    set Position(v){this.Transform.WorldPosition=asVector(v)}
    get Rotation(){return this.Transform.Rotation}
    set Rotation(v){this.Transform.WorldRotation=asVector(v)}
    get Scale(){return this.Transform.Scale}
    set Scale(v){this.Transform.WorldScale=asVector(v)}
    static Light(name="Light",options={}){
      const e=new Construct(name);
      e.Light={kind:"Point",range:10,color:new Color(),intensity:3,angle:45,shadows:false,...options};
      return e;
    }
    static Instances(name,source,transforms=[]){
      const e=Construct.Mesh(name,source);
      e.Instances=transforms;
      return e;
    }
    static Dynamic(name="Dynamic", options={}) {
      return Construct.RigidBody(name,{mode:"Static",...options,contour:true});
    }
    get Annotations() { return this.Properties; }
    SampleProgress(progress) {
      if (!this.Curve) throw TypeError("Expected a curve");
      return this.Sample(this.Curve.parameterAt(progress,vectorArray(this.Transform.Scale)));
    }
    Sample(value) {
      if (!this.Curve) throw TypeError("Expected BezierCurve");
      const { Position, Rotation, Scale } = this.Transform;
      const local = vectorArray(this.Curve.Sample(value));
      const scale = vectorArray(Scale);
      const offset = rotate(
        local.map((x, i) => x * scale[i]),
        vectorArray(Rotation),
      );
      return new Vector3(...advance(vectorArray(Position), offset, 1));
    }
    Remove() {
      const owner=this.Parent;
      removeTree(this);
      if (owner?._body?.attached && !owner.Children.length) removeTree(owner);
    }
    OnRemoval(fn) {
      return subscribe(removals, this, fn);
    }
    OnCollision(fn) {
      return Physics.OnContact(this, fn);
    }
    static BillboardCanvas(name = "BillboardCanvas", children = [], width = 200, height = 60) {
      const e = UI.Create(name, children, width, height);
      e.IsBillboard = true;
      return e;
    }
    static Decal(name = "Decal", material = null) {
      if (material !== null && (typeof material !== "string" || !/\.(mat|ahimage)$/.test(material)))
        throw TypeError("Expected a .mat or .ahimage decal asset");
      const e = Construct.Mesh(name, "plane");
      e.IsDecal = true;
      if (material?.endsWith(".ahimage")) e.Texture = material;
      else e.Material = material;
      return e;
    }
    static CircularCurve(name="CircularCurve", radius=2, range) {
      if (!Number.isFinite(radius)||radius<=0) throw RangeError("Expected a positive radius");
      const e = Construct.BezierCurve(name,[[0,0,0],[radius,0,0],[0,0,radius],[0,0,0]],range);
      e.Curve.kind="Circle";
      return e;
    }
    static PolylineCurve(name="PolylineCurve", points, range) {
      const e = Construct.BezierCurve(name,points,range);
      e.Curve.kind="Polyline";
      return e;
    }
    static BezierCurve(name = "BezierCurve", points, range) {
      const curve = new BezierCurveData(points, range);
      const e = new Construct(name);
      e.Curve = curve;
      return e;
    }
    get Parent() {
      return this._parent;
    }
    set Parent(value) {
      if (value === this._parent) return;
      if (
        entityById.get(this.Id) !== this ||
        (value !== null && (!(value instanceof Construct) || entityById.get(value.Id) !== value))
      )
        throw Error("Invalid parent");
      for (let p = value; p; p = p.Parent) if (p === this) throw Error("Hierarchy cycle");
      if (this._parent) childrenOf.get(this._parent).delete(this);
      if (value) childrenOf.get(value).add(this);
      this._parent = value;
    }
    get Active() {
      return entityById.get(this.Id) === this && this.Enabled && (!this.Parent || this.Parent.Active);
    }
    get Children() {
      return Array.from(childrenOf.get(this));
    }
    get Transform() {
      return this.IsFolder ? undefined : this._transform;
    }
    set Transform(next) {
      if (this.IsFolder) throw TypeError("Folders have no transform. Use a Group.");
      if (this._transform && childrenOf.get(this)?.size) moveChildren(this, this._transform, next);
      if (owners.has(next)) next = new Transform(next.Position, next.Rotation, next.Scale);
      if (this._transform) owners.delete(this._transform);
      this._transform = next;
      owners.set(next, this);
    }
    static Group(name = "Group") {
      const g = new Construct(name);
      g.IsGroup = true;
      return g;
    }
    static RigidBody(name = "Rigid Body", options = {}) {
      const e = new Construct(name);
      Physics.attach(e, options);
      return e;
    }
    static BoxCollider(name = "Box Collider") {
      return Construct.RigidBody(name, { mode: "Static" });
    }
    static SphereCollider(name = "Sphere Collider") {
      return Construct.RigidBody(name, { mode: "Static", shape: "Sphere" });
    }
    get ColorTint() {
      return this._tint;
    }
    set ColorTint(value) {
      if (!(value instanceof Vector3) || !vectorArray(value).every(Number.isFinite)) {
        throw new TypeError("ColorTint must be a finite RGB Vector3");
      }
      this._tint = value;
    }

    get Texture(){return this._texture;}
    set Texture(key){
      if(key!==null && (typeof key!=="string"||!key.endsWith(".ahimage")||key.includes("..")||key.startsWith("/")))throw TypeError("Expected an .ahimage path or null");
      this._texture=key;
    }
    get Material() {
      return this._material;
    }
    set Material(value) {
      if (value !== null && (typeof value !== "string" || !value.toLowerCase().endsWith(".mat"))) {
        throw new TypeError("Material must be a .mat asset path or null");
      }
      this._material = value;
    }

    get Mesh() {
      return this._mesh;
    }

    set Mesh(mesh) {
      if (mesh !== null && !(mesh instanceof GeometryMesh)) {
        throw new Error("Construct mesh must be created with Geometry.Mesh");
      }
      this._mesh = mesh;
      this.Primitive = mesh?.Primitive ?? null;
    }

    static Mesh(Name = "Mesh", primitive = Primitive.Cube, mesh = null) {
      if (primitive instanceof GeometryMesh) {
        mesh = primitive;
        primitive = mesh.Primitive ?? Primitive.Cube;
      }
      const geometry = mesh ?? GeometryMesh.CreatePrimitive(primitive);
      if (!(geometry instanceof GeometryMesh)) throw new TypeError("Expected Geometry.Mesh");
      return new MeshConstruct(Name, geometry);
    }

    static Camera(Name = "Camera") {
      return new Camera(Name);
    }
  }

  /* SCENE_API */
  let playContext = {name:"Default", settings:{}};
  class Runtime {
    static get Context() { return playContext; }
    #enabled = true;

    get Enabled() {
      return this.#enabled;
    }

    set Enabled(value) {
      const next = Boolean(value);
      if (next === this.#enabled) return;
      this.#enabled = next;
      if (failedScriptInstances.has(this)) return;
      callScriptHook(this, next ? "OnEnable" : "OnDisable");
    }

    get Entity() {
      return this.entity;
    }
    PreInit() {}
    OnInit() {}
    OnUpdate(_deltaSeconds) {}
    OnFixedUpdate(_deltaSeconds) {}
    OnLateUpdate(_deltaSeconds) {}
    OnReload() {}
    OnScriptRemove() {}
    OnDisable() {}
    OnEnable() {}
  }

  const Script = (target) => {
    instrumentScript(target);
    scriptTypes.push(target);
    return target;
  };

  const Property = (options={},key) => {
    if(key!==undefined)return propertyMarker("property",{})(options,key);
    if(options.min>options.max || options.step<=0)throw RangeError("Invalid property range");
    return propertyMarker("property",options);
  };

  function vectorArray(value) { return Array.isArray(value)?value:[value.X, value.Y, value.Z]; }
  function asVector(v){return v instanceof Vector3?v:new Vector3(...v)}

  const propertyMetadata = (instance) => instance.constructor[propertyMetadataKey] || {};

  const serializableProperties = (instance) => {
    const metadata = propertyMetadata(instance);
    const isSerializable = instance.constructor[classMetadataKey]?.serializable;
    const names = new Set(
      Reflect.ownKeys(metadata).filter((name) => metadata[name].property || metadata[name].exposed),
    );
    if (isSerializable) {
      for (const name of Reflect.ownKeys(instance)) {
        if (name !== "entity") names.add(name);
      }
    }

    const outputNames = new Set();
    return [...names].flatMap((name) => {
      const serializedName = serializedPropertyName(name);
      if (outputNames.has(serializedName)) {
        throw new Error(`Script ${instance.constructor.name} has colliding serialized property names`);
      }
      outputNames.add(serializedName);
      const definition = metadata[name] || {};
      let value = instance[name];
      if (value === undefined) return [];
      const type = definition.property?.type || (definition.property?.choices ? "enum" : inferPropertyType(value));
      if (!type) return [];
      value = serializableValue(type, value, `${instance.constructor.name}.${String(name)}`);
      return [{ name: serializedName, type, value, options:definition.property }];
    });
  };

  const applyProperties = (instance, savedProperties = []) => {
    const metadata = propertyMetadata(instance);
    const isSerializable = instance.constructor[classMetadataKey]?.serializable;
    for (const saved of savedProperties) {
      const propertyName =
        Reflect.ownKeys(metadata).find((name) => serializedPropertyName(name) === saved.name) ??
        Reflect.ownKeys(instance).find((name) => serializedPropertyName(name) === saved.name);
      const definition = propertyName === undefined ? undefined : metadata[propertyName];
      if (
        (!definition || (!definition.property && !definition.exposed)) &&
        (!isSerializable || propertyName === undefined || !Object.hasOwn(instance, propertyName))
      ) {
        continue;
      }
      const key = propertyName ?? saved.name;
      const type = definition?.property?.type || (definition?.property?.choices ? "enum" : inferPropertyType(instance[key]));
      if (!type || type !== saved.type) {
        throw new Error(
          `Saved property ${instance.constructor.name}.${saved.name} has an incompatible type`,
        );
      }
      const value = serializableValue(type, saved.value, `${instance.constructor.name}.${String(key)}`);
      if(type==="enum"&&!definition.property.choices?.includes(value))throw Error("Invalid enum value for "+key);
      instance[key]=type==="Vector3"?new Vector3(...value):type==="Color"?new Color(...value):
        type==="entity"?entityById.get(value)??null:value;
    }
  };

  const inferPropertyType = (value) => {
    if(value instanceof Color)return "Color";
    if(value instanceof Construct)return "entity";
    if(Array.isArray(value))return "array";
    if (value instanceof Vector3) return "Vector3";
    if (typeof value === "number") return "number";
    if (typeof value === "boolean") return "boolean";
    if (typeof value === "string") return "string";
    return null;
  };

  const serializableValue = (type, value, label) => {
    if(type==="Color"){
      const rgba=value instanceof Color?value.toJSON():value;
      if(Array.isArray(rgba)&&rgba.length===4&&rgba.every(Number.isFinite))return rgba;
    }
    if(type==="entity"){
      if(value instanceof Construct)return value.IsAlive?value.Id:null;
      if(value===null||(Number.isInteger(value)&&value>=0))return value;
    }
    if(type==="array"&&Array.isArray(value)&&value.every(v=>Number.isFinite(v)||typeof v==="string"||typeof v==="boolean"))return [...value];
    if((type==="enum"||type==="asset")&&typeof value==="string")return value;
    if (type === "Vector3") {
      const components = value instanceof Vector3 ? vectorArray(value) : value;
      if (
        Array.isArray(components) &&
        components.length === 3 &&
        components.every((component) => Number.isFinite(component))
      ) {
        return components;
      }
    } else if (type === "number" && typeof value === "number" && Number.isFinite(value)) {
      return value;
    } else if (type === "string" && typeof value === "string") {
      return value;
    } else if (type === "boolean" && typeof value === "boolean") {
      return value;
    }
    throw new Error(`Property ${label} cannot be serialized as ${type}`);
  };

  const EngineHost = {
    setMeshLibrary(serializedLibrary) {
      const library = JSON.parse(serializedLibrary);
      if (!library || typeof library !== "object" || Array.isArray(library)) {
        throw new Error("Mesh library must be an object");
      }
      assetMeshes.clear();
      decodedAssets.clear();
      for (const [key, data] of Object.entries(library)) {
        assetMeshes.set(key,data);
      }
    },

    transition(json) {
      incoming = JSON.parse(json);
      sceneName = incoming.name;
      Shader.SetPostProcess(null);
      Scene.ResetRenderResolution();
      physicalMaterials.clear();
      if (incoming.context) playContext = Object.freeze(incoming.context);
    },
    click(json) {
      const [id, key, value] = JSON.parse(json),
        e = entities.find((e) => e.Id === id);
      if (!e?.Canvas) return;
      const element = UI.Find(e,key);
      if (!element || element.disabled || element.visible === false) return;
      if (value !== undefined) {
        if (typeof value === "string") element.text = value;
        else element.value = value;
        dispatch(changes.get(element)??element.onChange, e, value);
      } else {
        if (["Checkbox","Toggle"].includes(element.kind)) {
          element.value = (element.value ?? 0) >= 0.5 ? 0 : 1;
          dispatch(changes.get(element)??element.onChange,e,element.value);
        }
        dispatch(actions.get(id + ":" + key) ?? element.onClick, e);
      }
    },
    failure(text) {
      Console.Oneln("Error: " + text);
    },
    webEvents(json) { Web.__dispatch(JSON.parse(json)); },
    setScene(serializedScene) {
      const scene = JSON.parse(serializedScene);
      if (!Array.isArray(scene)) throw new Error("Editor scene must be an array");
      const keep=new Set(entities.filter(e=>e.Persistent));
      for(const e of keep)for(const child of e.Children)keep.add(child);
      Web.__sceneUnload(owner=>keep.has(owner));
      for(const e of entities)if(!keep.has(e)){e.Parent=null;entityById.delete(e.Id)}
      for(const e of keep)if(e.Parent&&!keep.has(e.Parent))e.Parent=null;
      entities.length = 0;
      entityById.clear();
      nextEntityId = 0;
      usedCamera = null;
      uptime = 0; timeScale=1; paused=false;
      Physics.gravity = [0, -9.81, 0];
      pendingSwitch = null;
      elapsed = 0;
      contacts.clear();
      joints.clear();
      listeners.clear();
      resetServices();
      ikPasses.clear();
      ownedCleanups = new WeakMap();
      channels = new WeakMap();
      observers.clear();
      debugLines.length=0;audioFades.clear();
      spans.length = 0;
      samples.clear();
      featureCosts.clear();
      counters.clear();
      actions.clear();
      if(!keep.size){graphs.clear();shaderSources.clear();}
      allocations.clear();
      allocated = 0;
      streaming = true;
      for(const e of keep){
        if(e instanceof ParticleSystem)e._callbacks.clear();
        entities.push(e);entityById.set(e.Id,e);nextEntityId=Math.max(nextEntityId,e.Id+1);
      }
      if(keep.size)remapRecords(scene);
      hydrate(scene);
    },

    bootstrap(subset=null) {
      const orderedTypes = [...scriptTypes].sort(
        (left, right) =>
          (left[classMetadataKey]?.priority || 0) - (right[classMetadataKey]?.priority || 0),
      );
      const knownTypes = new Set(orderedTypes.map((type) => type.name));

      for (const entity of entities) {
        for (const attached of entity.Scripts) {
          if (!knownTypes.has(attached.name)) {
            Console.Oneln(
              `Error: Script "${attached.name}" attached to "${entity.Name}" was not found in the game script`,
            );
          }
        }
      }

      const initialEntities = subset??entities.slice();
      for (const ScriptType of orderedTypes) {
        const allowed = ScriptType[classMetadataKey]?.contexts;
        if (allowed?.length && !allowed.includes(playContext.name)) continue;
        const attached = initialEntities.flatMap((entity) =>
          entity.Scripts.filter((script) => script.name === ScriptType.name).map((script) => ({
            entity,
            script,
          })),
        );
        if(subset && !attached.length)continue;
        if (ScriptType[classMetadataKey]?.disallowMultiple && (attached.length > 1 || (subset && scriptInstances.some(s=>s.scriptName===ScriptType.name)))) {
          Console.Oneln(`Error: Script ${ScriptType.name} disallows multiple instances`);
          continue;
        }
        const meta = ScriptType[classMetadataKey];
        if (!attached.length && !meta?.global) {
          if (!meta?.optionalAttachment) Console.Oneln("Warning: " + ScriptType.name + " has no attachments. Attach it or use @Global.");
          continue;
        }
        if (meta?.global && (attached.length || meta.requiredComponents?.length)) {
          Console.Oneln("Error: @Global script " + ScriptType.name + " cannot be attached or require components.");
          continue;
        }
        const targets = attached.length > 0 ? attached : [{ entity: null, script: null }];
        for (const { entity, script } of targets) {
          if (entity && !entityById.has(entity.Id)) continue;
          let instance;
          try {
            instance = new ScriptType();
            instrumentScript(ScriptType,instance);
            instance.entity = entity;
            applyProperties(instance, script?.properties);
          } catch (error) {
            reportScriptError(ScriptType.name, "construction", error);
            continue;
          }
          try {
            this.validateRequirements(ScriptType, instance);
          } catch (error) {
            reportScriptError(ScriptType.name, "requirements", error);
            continue;
          }
          scriptInstances.push({ instance, entity, scriptName: ScriptType.name });
          if (!callScriptHook(instance, "PreInit") || (entity && !entityById.has(entity.Id))) continue;
          callScriptHook(instance, "OnInit");
        }
      }
      if (!subset) Scene.Emit("scene:ready",sceneName);
      if (!subset && incoming?.switched) for (const cb of switches) dispatch(cb, incoming.params, sceneName);
    },

    reload(json){
      const {source,file}=JSON.parse(json);
      const old=scriptTypes.splice(0);
      try{
        (0,eval)("(function(){"+source+"\n})()\n//# sourceURL="+file.replaceAll("\\","/"));
        const replacements=scriptInstances.map(s=>scriptTypes.find(t=>t.name===s.scriptName));
        if(replacements.some(t=>!t))throw Error("Stop Play to detach a removed class");
        for(const [i,t] of replacements.entries()){
          const s=scriptInstances[i];
          Object.setPrototypeOf(s.instance,t.prototype);
          failedScriptInstances.delete(s.instance);
        }
        runHook("OnReload",0);
        Console.Oneln("Reloaded game script");
        return true;
      }catch(error){
        scriptTypes.splice(0,scriptTypes.length,...old);
        reportScriptError("Runtime","reload",error);
        return false;
      }
    },
    inspectScripts() {
      return [...scriptTypes].map((ScriptType) => ({
        name: ScriptType.name,
        properties: serializableProperties(new ScriptType()),
      }));
    },

    debugState(profile) {
      profiling = !!profile;
      return {
        resources: profiling ? resourceRows() : [],
        allocated,
        enabled: Out.EnableRuntimeDebug,
        consoleLines: [...consoleLines],
        lines:debugLines,
        showWireframe: viewportDebug.ShowWireframe,
        showNormals: viewportDebug.ShowNormals,showColliders:viewportDebug.ShowColliders,
      };
    },

    setViewportDebug(serializedSettings) {
      const settings = JSON.parse(serializedSettings);
      if (!Array.isArray(settings) || settings.length !== 3) {
        throw new Error("Viewport debug settings must contain three values");
      }
      viewportDebug.ShowWireframe = Boolean(settings[0]);
      viewportDebug.ShowNormals = Boolean(settings[1]);
      viewportDebug.ShowColliders=Boolean(settings[2]);
    },

    setResolution(json) {
      const [Width, Height] = JSON.parse(json);
      resolution = Object.freeze({ Width, Height });
    },

    audioEnded(json) {
      for (const id of JSON.parse(json)) {
        const e = entityById.get(id);
        if (e?.AudioSource) {
          e.AudioSource.playing = false;
          e.Emit("ended", e.AudioSource.clip);
        }
      }
    },
    input(json) {
      readInput(JSON.parse(json));
      updateBindings();
    },
    update(deltaSeconds) {
      for(let i=debugLines.length-1;i>=0;i--)if(debugLines[i].until<uptime)debugLines.splice(i,1);
      if(paused||timeScale===0)return;
      deltaSeconds*=timeScale;
      uptime += deltaSeconds;
      Scene.Emit("frame:begin",deltaSeconds);
      featureTime("Audio",updateAudio);
      featureTime("Scheduler",runTasks);
      featureTime("Animation",advanceMotion,deltaSeconds);
      featureTime("Physics",physicsStep,deltaSeconds);
      for (const { instance } of scriptInstances) {
        if (
          instance.entity?.Active === false ||
          !instance.Enabled ||
          failedScriptInstances.has(instance)
        )
          continue;

        if (instance.constructor[classMetadataKey]?.fixedUpdate) {
          let accumulated = Math.min(
            (fixedAccumulators.get(instance) || 0) + deltaSeconds,
            fixedStepSeconds * 5,
          );
          while (accumulated >= fixedStepSeconds && instance.entity?.Active !== false) {
            if (!callScriptHook(instance, "OnUpdate", fixedStepSeconds)) break;
            accumulated -= fixedStepSeconds;
          }
          fixedAccumulators.set(instance, accumulated);
        } else {
          callScriptHook(instance, "OnUpdate", deltaSeconds);
        }
      }
      runHook("OnLateUpdate",deltaSeconds);
      featureTime("Particles",advanceEmitters,deltaSeconds);
      featureTime("Observers",pollObservers);
      Scene.Emit("frame:end",deltaSeconds);
    },

    shutdown() {
      const closing = scriptInstances;
      scriptInstances = [];
      for (const { instance, entity, scriptName } of closing) {
        callScriptHook(instance, "OnScriptRemove");
        const attached = entity?.Scripts.find((script) => script.name === scriptName);
        if (attached) attached.properties = serializableProperties(instance);
      }
      scriptInstances.length = 0;
      switches.clear();
    },

    transfers,
    snapshot() {
      transfers.length = 0;
      snapshotNumber++;
      const items=entities.map(e=>{
        const start=profiling ? __now() : 0;
        const item=recordOf(e,true);
        // Compare the exact serialized value, including in-place array and vector edits.
        if(e.Instances||e.Terrain){
          const value=JSON.stringify(item.components);
          if(componentSnapshots.get(e)===value){item.reuse=true;item.components=undefined}
          else componentSnapshots.set(e,value);
        }else componentSnapshots.delete(e);
        if (profiling) {
          if (!methodCosts.has(e)) methodCosts.set(e,new Map());
          recordCost(methodCosts.get(e),'snapshot',start);
        }
        return item;
      });
      const request = pendingSwitch;
      pendingSwitch = null;
      return {
        streaming,
        controls: {
          ...takeCommands(), post: takePost(), locked: cursorLocked, visible: cursorVisible, rumble: rumble.splice(0),
          render_size: renderResolution && [renderResolution.Width, renderResolution.Height],
        },
        items,
        request,
        shaders: Object.fromEntries(
          [...shaderSources].filter(([key]) => items.some((item) => item.appearance.material === key||item.appearance.submeshes.some(p=>p.material===key))),
        ),
        graphs: Object.fromEntries(graphs),
      };
    },

    setEntityState(serializedState) {
      const state = JSON.parse(serializedState);
      const entity = entities.find((candidate) => candidate.Id === state.id);
      if (!entity) throw new Error(`No entity exists with id ${state.id}`);

      entity.Enabled = state.enabled;
      entity.Name = state.name;
      if (!entity.IsFolder) entity.Transform = new Transform(
        new Vector3(...state.position),
        new Vector3(...state.rotation),
        new Vector3(...state.scale),
      );
      applyAppearance(entity, state);
      applySpatialComponents(entity, state.components);
      for (const savedScript of state.scripts || []) {
        const instance = scriptInstances.find(
          (entry) => entry.entity === entity && entry.scriptName === savedScript.name,
        )?.instance;
        if (!instance) continue;
        applyProperties(instance, savedScript.properties);
      }
    },

    executeConsole(source) {
      const line = String(source);
      consoleInputLines.push(line);
      if (consoleInputLines.length > 100) consoleInputLines.shift();
      Console.Oneln(`> ${line}`);
      currentConsoleInput = line;
      try {
        const result = eval(line);
        if (result !== undefined) Console.Oneln(result);
      } catch (error) {
        const detail = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
        appendConsoleEntry(
          `Uncaught ${detail}`,
          error instanceof Error ? error.stack || "" : new Error().stack || "",
        );
      } finally {
        currentConsoleInput = null;
      }
    },

    validateRequirements(ScriptType, instance) {
      const required = ScriptType[classMetadataKey]?.requiredComponents || [];
      if (required.length === 0) return;

      for (const component of required) {
        const present = instance.entity && hasComponent(instance.entity, component);
        if (!present) {
          throw new Error(`Script ${ScriptType.name} requires component "${component}"`);
        }
      }
    },
  };

  GeometryMesh.fromKey = (key, primitive) => {
    const data = key.startsWith("asset:") ? meshSource(key) : meshSource(primitive || key);
    if (!data) throw new Error(`Mesh "${key}" is unavailable`);
    return new GeometryMesh(key, key.startsWith("asset:") ? null : (primitive ?? key), data);
  };

  Object.assign(globalThis, {
    Construct,
    Camera,
    MeshConstruct,
    Scene,
    UI,
    NodeImage,Animation,Animator,Bone,Skeleton,
    Schedule,
    Compression,
    Input,
    Physics,
    DisallowMultiple: classMarker("disallowMultiple"),
    Expose: Property,
    Global: classMarker("global"),
    OptionalAttachment: classMarker("optionalAttachment"),
    RunOnContext: (name) => (target) => {
      if (typeof name !== "string" || !name.trim()) throw new TypeError("Expected a context name");
      return setClassMetadata(target,"contexts",[...(target[classMetadataKey]?.contexts || []),name]);
    },
    FixUpdate: classMarker("fixedUpdate"),
    Geometry,
    Priority: (priority) => classMarker("priority", priority),
    Property,
    RequireComponent: (component) => (target) => {
      const required = target[classMetadataKey]?.requiredComponents || [];
      return setClassMetadata(target, "requiredComponents", [...required, component]);
    },
    RunInEditor: classMarker("runInEditor"),
    Out, Viewport:viewportDebug,
    Runtime,
    Script,
    Serialize: classMarker("serializable"),
    Transform,
    Shader,
    Material,
    Audio,Storage,ParticleSystem,OS,Web,ILoveFunStuff,
    Vector3,
    Vector2,Color,Quaternion,Mathf,
    Random,
    Component,
    Projection, LightKind:enumOf(["Point","Spot","Directional"]),HookPolicy:Object.freeze({Log:"log",Disable:"disable",Pause:"pause"}),
    Debug: Out,
  });
  Object.defineProperty(globalThis, "__engineHost", { value: EngineHost });
})();
