class Vector2 {
  Add(b){return new Vector2(this.X+b.X,this.Y+b.Y);}
  Subtract(b){return new Vector2(this.X-b.X,this.Y-b.Y);}
  Scale(k){return new Vector2(this.X*k,this.Y*k);}
  Dot(b){return this.X*b.X+this.Y*b.Y;}
  Length(){return Math.hypot(this.X,this.Y);}
  Normalized(){return this.Scale(1/(this.Length()||1));}
  Distance(b){return this.Subtract(b).Length();}
  Lerp(b,t){return this.Add(b.Subtract(this).Scale(t));}
  constructor(X = 0, Y = 0) {
    this.X = X;
    this.Y = Y;
  }
}
const withVector = (v, fn) => new Vector3(...vectorArray(v).map(fn));
const pairwise = (a, b, fn) => withVector(a, (v, i) => fn(v, vectorArray(b)[i]));
const vectorMethods = {
  Add: (a, b) => pairwise(a, b, (x, y) => x + y),
  Subtract: (a, b) => pairwise(a, b, (x, y) => x - y),
  Multiply: (a, b) => pairwise(a, b, (x, y) => x * y),
  Divide: (a, b) => pairwise(a, b, (x, y) => x / y),
  Scale: (a, k) => withVector(a, (x) => x * k),
  Dot: (a, b) => dot(vectorArray(a), vectorArray(b)),
  Cross: (a, b) => new Vector3(...cross(vectorArray(a), vectorArray(b))),
  Distance: (a, b) => Vector3.Subtract(a, b).Length(),
  DistanceSquared: (a, b) => Vector3.Subtract(a, b).LengthSquared(),
  Length: (a) => Math.hypot(...vectorArray(a)),
  LengthSquared: (a) => Vector3.Dot(a, a),
  Normalized: (a) => (Vector3.Length(a) ? Vector3.Scale(a, 1 / Vector3.Length(a)) : new Vector3()),
  Lerp: (a, b, t) => pairwise(a, b, (x, y) => x + (y - x) * t),
  Reflect: (a, n) => Vector3.Subtract(a, Vector3.Project(a, n).Scale(2)),
  Angle: (a, b) => Math.atan2(Vector3.Cross(a, b).Length(), Vector3.Dot(a, b)),
  Project: (a, b) => Vector3.Scale(b, Vector3.Dot(a, b) / (Vector3.LengthSquared(b) || 1)),
  Unproject: (a, b) => Vector3.Subtract(a, Vector3.Project(a, b)),
  EpsilonEquals: (a, b, tolerance = 1e-6) => Vector3.Distance(a, b) <= tolerance,
};
Object.assign(Vector3, vectorMethods);
for (const [name, fn] of Object.entries(vectorMethods))
  Vector3.prototype[name] = function (...args) {
    return fn(this, ...args);
  };

function angles([x, y, z]) {
  const pitch = Math.asin(Math.max(-1, Math.min(1, y[2])));
  return new Vector3(
    pitch,
    ...(Math.abs(Math.cos(pitch)) < 1e-6
      ? [0, Math.atan2(x[1], x[0])]
      : [Math.atan2(-x[2], z[2]), Math.atan2(-y[0], y[1])]),
  );
}
function cameraBasis([x, y, z]) {
  const right = [Math.cos(y), 0, -Math.sin(y)],
    forward = [Math.sin(y) * Math.cos(x), -Math.sin(x), Math.cos(y) * Math.cos(x)],
    up = cross(forward, right);
  return [
    advance(
      right.map((v) => v * Math.cos(z)),
      up,
      Math.sin(z),
    ),
    advance(
      up.map((v) => v * Math.cos(z)),
      right,
      -Math.sin(z),
    ),
    forward,
  ];
}
function orient(e, i) {
  const r = vectorArray(e.Transform.Rotation);
  return new Vector3(...(e.IsCamera ? cameraBasis(r)[i] : rotate(basis[i], r)));
}
function relativeRotation(r, parent, inverse) {
  const axes = basis.map((v) => rotate(v, vectorArray(parent)));
  return angles(
    basis.map((v) => {
      const axis = rotate(v, vectorArray(r));
      return inverse ? axes.map((a) => dot(a, axis)) : rotate(axis, vectorArray(parent));
    }),
  );
}
const owners = new WeakMap();
function spatialParent(t) {
  let parent = owners.get(t)?.Parent;
  while (parent?.IsFolder) parent = parent.Parent;
  return parent;
}
for (const part of ["Position", "Rotation", "Scale"]) {
  Object.defineProperty(Transform.prototype, "World" + part, {
    get() {
      return this[part];
    },
    set(value) {
      if (!(value instanceof Vector3) || !vectorArray(value).every(Number.isFinite))
        throw TypeError("Expected finite Vector3");
      const owner = owners.get(this);
      if (owner?.Children.length)
        moveChildren(
          owner,
          this,
          Object.assign(new Transform(this.Position, this.Rotation, this.Scale), { [part]: value }),
        );
      this[part] = value;
    },
  });
  Object.defineProperty(Transform.prototype, "Local" + part, {
    get() {
      const p = spatialParent(this);
      if (!p) return this[part];
      if (part === "Position") return p.WorldToLocalPoint(this.Position);
      if (part === "Rotation") return relativeRotation(this.Rotation, p.Transform.Rotation, true);
      return this.Scale.Divide(p.Transform.Scale);
    },
    set(v) {
      const p = spatialParent(this);
      this["World" + part] = !p
        ? v
        : part === "Position"
          ? p.LocalToWorldPoint(v)
          : part === "Rotation"
            ? relativeRotation(v, p.Transform.Rotation, false)
            : v.Multiply(p.Transform.Scale);
    },
  });
}
Object.assign(Transform.prototype, {
  Translate(delta) {
    this.WorldPosition = this.Position.Add(delta);
    return this;
  },
  Rotate(delta) {
    this.WorldRotation = relativeRotation(this.Rotation, delta, false);
    return this;
  },
  LookAt(target, up = new Vector3(0, 1, 0)) {
    const z = unit(vectorArray(Vector3.Subtract(target,this.Position)));
    let x = cross(vectorArray(up), z);
    if (Math.hypot(...x) < 1e-8) x = cross(Math.abs(z[0]) < 0.9 ? basis[0] : basis[2], z);
    x = unit(x);
    if (owners.get(this)?.IsCamera) {
      const pitch = -Math.asin(z[1]),
        yaw = Math.atan2(z[0], z[2]),
        [u, v] = cameraBasis([pitch, yaw, 0]);
      this.WorldRotation = new Vector3(pitch, yaw, Math.atan2(dot(x, v), dot(x, u)));
    } else this.WorldRotation = angles([x, cross(z, x), z]);
    return this;
  },
});
Object.assign(Construct.prototype, {
  LocalToWorldPoint(v) {
    const t = this.Transform;
    return new Vector3(...rotate(vectorArray(t.Scale.Multiply(v)), vectorArray(t.Rotation))).Add(
      t.Position,
    );
  },
  WorldToLocalPoint(v) {
    const t = this.Transform,
      d = vectorArray(Vector3.Subtract(v,t.Position));
    if (vectorArray(t.Scale).includes(0)) throw RangeError("Cannot invert zero scale");
    return new Vector3(...basis.map((axis) => dot(rotate(axis, vectorArray(t.Rotation)), d))).Divide(
      t.Scale,
    );
  },
  SetWorldTransform(p, r = this.Transform.Rotation, s = this.Transform.Scale) {
    this.Transform = p instanceof Transform ? p : new Transform(p, r, s);
  },
});
for (const [i, name] of ["Right", "Up", "Forward"].entries())
  Object.defineProperty(Construct.prototype, name, {
    get() {
      return orient(this, i);
    },
  });

function screenFrame(camera) {
  const resolution=camera.ScreenResolution;
  const { position, rotation, fov, mode, orthographic_size } = camera.view();
  const [x, y, z] = cameraBasis(rotation).map((a) => new Vector3(...a));
  return {
    x,
    y,
    z,
    p: new Vector3(...position),
    ortho: mode === "Orthographic" ? (orthographic_size/Math.tan(fov*Math.PI/360)||8) : 0,
    k: resolution.Height / (2 * Math.tan((fov * Math.PI) / 360)),
  };
}
function installCamera(Camera) {
  Object.assign(Camera.prototype, {
    WorldToScreenPoint(point) {
      const resolution=this.ScreenResolution;
      const { x, y, z, p, ortho, k } = screenFrame(this),
        v = Vector3.Subtract(point,p),
        depth = ortho || z.Dot(v);
      if(z.Dot(v)<=0)throw RangeError("Point is on or behind the camera plane");
      return new Vector2(
        resolution.Width / 2 + (k * x.Dot(v)) / depth,
        resolution.Height / 2 - (k * y.Dot(v)) / depth,
      );
    },
    WorldToViewportPoint(point) {
      const resolution=this.ScreenResolution;
      const s = this.WorldToScreenPoint(point);
      return new Vector2(s.X / resolution.Width, s.Y / resolution.Height);
    },
    ScreenToWorldPoint(point, depth) {
      const resolution=this.ScreenResolution;
      const { x, y, z, p, ortho, k } = screenFrame(this),
        m = (ortho || depth) / k;
      return p
        .Add(z.Scale(depth))
        .Add(x.Scale((point.X - resolution.Width / 2) * m))
        .Add(y.Scale((resolution.Height / 2 - point.Y) * m));
    },
    ScreenPointToRay(point) {
      const Origin = this.ScreenToWorldPoint(point, 0);
      return { Origin, Direction: this.ScreenToWorldPoint(point, 1).Subtract(Origin).Normalized() };
    },
  });
}

// Normalized RGBA. UI converts to bytes at the canvas boundary.
class Color extends Vector3 {
  constructor(r=1,g=1,b=1,a=1){
    if(![r,g,b,a].every(Number.isFinite))throw RangeError("Invalid RGBA color");
    super(r,g,b);
    this.A=a;
  }
  Add(b){return new Color(...vectorArray(super.Add(b)),this.A);}
  Subtract(b){return new Color(...vectorArray(super.Subtract(b)),this.A);}
  Scale(k){return new Color(...vectorArray(super.Scale(k)),this.A);}
  Lerp(b,t){return new Color(...vectorArray(super.Lerp(b,t)),Mathf.Lerp(this.A,b.A??this.A,t));}
  get R(){return this.X}
  get G(){return this.Y}
  get B(){return this.Z}
  static FromBytes(r,g,b,a=255){
    if(![r,g,b,a].every(c=>Number.isInteger(c)&&c>=0&&c<=255))throw RangeError("Expected RGBA bytes");
    return new Color(r/255,g/255,b/255,a/255);
  }
  static FromHex(hex){
    if(typeof hex!=="string"||!/^#?([\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})$/i.test(hex))throw RangeError("Expected a hex color");
    let s=hex.replace("#","");
    if(s.length<5)s=s.split("").map(c=>c+c).join("");
    return Color.FromBytes(...s.match(/../g).map(c=>parseInt(c,16)));
  }
  ToLinear(){return new Color(...vectorArray(this).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4),this.A)}
  ToSRGB(){return new Color(...vectorArray(this).map(x=>x<=.0031308?12.92*x:1.055*x**(1/2.4)-.055),this.A)}
  toJSON(){return [this.R,this.G,this.B,this.A]}
  ToBytes(){return this.toJSON().map(c=>Math.round(Math.max(0,Math.min(1,c))*255))}
}
class Quaternion{
  static get Identity(){return new Quaternion();}
  Conjugate(){return new Quaternion(-this.X,-this.Y,-this.Z,this.W);}
  Normalized(){
    const n=Math.hypot(this.X,this.Y,this.Z,this.W);
    if(!n)throw RangeError("Zero quaternion");
    return new Quaternion(this.X/n,this.Y/n,this.Z/n,this.W/n);
  }
  Inverse(){
    const n=this.X**2+this.Y**2+this.Z**2+this.W**2;
    if(!n)throw RangeError("Zero quaternion");
    return new Quaternion(-this.X/n,-this.Y/n,-this.Z/n,this.W/n);
  }
  static Angle(a,b){return 2*Math.acos(Math.min(1,Math.abs(a.Inverse().Multiply(b).Normalized().W)));}
  constructor(X=0,Y=0,Z=0,W=1){Object.assign(this,{X,Y,Z,W})}
  static FromAxisAngle(axis,radians){
    return new Quaternion(...unit(finite3(axis)).map(x=>x*Math.sin(radians/2)),Math.cos(radians/2));
  }
  Multiply(b){
    const a=vectorArray(this),v=vectorArray(b);
    return new Quaternion(...advance(advance(cross(a,v),a,b.W),v,this.W),this.W*b.W-dot(a,v));
  }
  static Euler(x,y,z){
    if(typeof x!=="number")[x,y,z]=finite3(x);
    const q=Quaternion.FromAxisAngle;
    return q(basis[2],z).Multiply(q(basis[0],x)).Multiply(q(basis[1],y));
  }
  static LookRotation(forward,up=basis[1]){
    const f=unit(finite3(forward));
    let right=cross(finite3(up),f);
    if(dot(right,right)<1e-14)right=cross(Math.abs(f[0])<.9?basis[0]:basis[2],f);
    right=unit(right);
    return Quaternion.Euler(angles([right,cross(f,right),f]));
  }
  static Slerp(a,b,t){
    const p=unit([...vectorArray(a),a.W]),q=unit([...vectorArray(b),b.W]);
    let c=dot(p,q)+p[3]*q[3];
    if(c<0){for(let i=0;i<4;i++)q[i]*=-1;c=-c}
    const theta=Math.acos(Math.min(1,c)),sin=Math.sin(theta);
    const weight=x=>sin<1e-6?x:Math.sin(theta*x)/sin;
    return new Quaternion(...unit(p.map((v,i)=>v*weight(1-t)+q[i]*weight(t))));
  }
  Rotate(v){
    const q=vectorArray(this),p=finite3(v),t=cross(q,p);
    return new Vector3(...advance(advance(p,t,2*this.W),cross(q,t),2));
  }
  ToEuler(){return angles(basis.map(v=>vectorArray(this.Rotate(v))))}
}
const Mathf=Object.freeze({
  Deg2Rad:Math.PI/180,Rad2Deg:180/Math.PI,Sign:Math.sign,
  MoveTowards:(x,target,step)=>x+Math.sign(target-x)*Math.min(Math.abs(target-x),Math.max(0,step)),
  InverseLerp:(a,b,x)=>a===b?0:Mathf.Clamp((x-a)/(b-a),0,1),
  SmoothStep(a,b,t){const x=Mathf.Clamp(t,0,1);return Mathf.Lerp(a,b,x*x*(3-2*x));},
  DeltaAngle:(a,b)=>((b-a+180)%360+360)%360-180,
  Clamp:(x,a,b)=>Math.max(a,Math.min(b,x)),
  Lerp:(a,b,t)=>a+(b-a)*t,
  Remap(x,a,b,c,d){if(a===b)throw RangeError("Empty input range");return c+(x-a)*(d-c)/(b-a)},
  SmoothDamp(value,target,state,time,dt){
    if(!Number.isFinite(dt)||dt<0)throw RangeError("Expected a nonnegative timestep");
    const rate=2/Math.max(.0001,time),offset=value-target,decay=Math.exp(-rate*dt);
    const velocity=state.velocity??0,k=(velocity+rate*offset)*dt;
    state.velocity=(velocity-rate*k)*decay;
    return target+(offset+k)*decay;
  }
});
