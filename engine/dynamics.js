// Sequential impulses in world coordinates. Project both the effective
// mass and velocity changes onto the free axes of each body.
const torques=new WeakMap(), joints=new Set(), physicalMaterials=new Map();
const zero3=[0,0,0];
const scale3=(v,k)=>v.map(x=>x*k);
const unlocked=(v,mask)=>v.map((x,i)=>mask[i]?0:x);
function bodyOwner(e){
  if(!e?.IsAlive||!e.Body)throw Error("Live body required");
  return e._body?e:contourOwner(e)??e.Parent;
}
function physicalSurface(obj){
  if(!obj.e)return obj.b;
  const key=obj.e.Material??(obj.b.contour?contourChildren(obj.e,true):obj.e.Children)
    .find(c=>c.Active&&c.Mesh&&c.Material)?.Material;
  if(!key)return obj.b;
  let m=shaderSources.get(key)?.physics;
  if(!key.startsWith("runtime:") && key.endsWith(".mat")){
    if(!physicalMaterials.has(key))physicalMaterials.set(key,JSON.parse(__projectIO("physical",key)));
    m=physicalMaterials.get(key);
  }
  return m?.enabled?m:obj.b;
}
function inverseInertia(o,v){
  if(!o.inv)return zero3;
  const torque=unlocked(v,o.b.lockRotation);
  let result=zero3;
  for(let i=0;i<3;i++){
    const axis=o.axes[i];
    const inertia=o.b.shape==="Sphere" ? 0.4*o.r*o.r :
      (o.h[(i+1)%3]**2+o.h[(i+2)%3]**2)/3;
    result=advance(result,axis,dot(torque,axis)*o.inv/Math.max(1e-8,inertia));
  }
  return unlocked(result,o.b.lockRotation);
}
function translateMass(o,n){
  return o.inv?dot(n,unlocked(n,o.b.lockPosition))*o.inv:0;
}
function effective(o,r,n){
  if(!o.inv)return 0;
  const axis=cross(r,n);
  return translateMass(o,n)+dot(axis,inverseInertia(o,axis));
}
function applyImpulse(o,r,j){
  if(!o.inv)return;
  o.b.velocity=unlocked(advance(o.b.velocity,j,o.inv),o.b.lockPosition);
  o.b.angularVelocity=unlocked(advance(o.b.angularVelocity,inverseInertia(o,cross(r,j)),1),o.b.lockRotation);
}
function atVelocity(o,r){
  return o.b.mode==="Static"?zero3:advance(o.b.velocity,cross(o.b.angularVelocity,r),1);
}
function support(o,n){
  if(o.mesh?.points.length){
    let far=-Infinity,count=0,sum=zero3;
    for(const p of o.mesh.points){
      const d=dot(p,n);
      if(d>far+1e-4){far=d;sum=p;count=1;}
      else if(d>=far-1e-4){sum=advance(sum,p,1);count++;}
    }
    return scale3(sum,1/count);
  }
  if(o.r){
    const c=dot(o.axes[1],n);
    return advance(segmentEnd(o,Math.abs(c)<1e-5?0:Math.sign(c)),n,o.r);
  }
  return o.axes.reduce((p,axis,i)=>{
    const d=dot(axis,n);
    return Math.abs(d)<0.002?p:advance(p,axis,o.h[i]*Math.sign(d));
  },o.p);
}
function contactPoint(a,b,n){
  // Use the smaller contact patch. A large floor must not apply torque
  // about its own center to a body sitting near an edge.
  const first=a.mesh||b.mesh ? a.bound<=b.bound : a.r||(!b.r&&a.bound<=b.bound);
  return first?support(a,n):support(b,scale3(n,-1));
}
function resolveContact(a,b,n,depth,point,hit){
  const linear=translateMass(a,n)+translateMass(b,n);
  if(linear>1e-9){
    for(const [o,sign] of [[a,-1],[b,1]])if(o.inv){
      const shift=scale3(unlocked(n,o.b.lockPosition),sign*depth*o.inv/linear);
      o.p=advance(o.p,shift,1);
      // Later pairs in this step must see the corrected world triangles.
      if(o.mesh)for(const vertex of o.mesh.points)for(let i=0;i<3;i++)vertex[i]+=shift[i];
      o.e.Transform.WorldPosition=new Vector3(...o.p);
    }
  }
  const ra=sub(point,a.p),rb=sub(point,b.p);
  const relative=()=>sub(atVelocity(b,rb),atVelocity(a,ra));
  const inertia=axis=>effective(a,ra,axis)+effective(b,rb,axis);
  const push=j=>{applyImpulse(a,ra,scale3(j,-1));applyImpulse(b,rb,j);};
  const speed=dot(relative(),n),mass=inertia(n);
  if(speed>=0||mass<1e-9)return;
  const ma=physicalSurface(a),mb=physicalSurface(b);
  const restitution=speed<-.4?Math.max(ma.bounce,mb.bounce):0;
  const amount=-(1+restitution)*speed/mass;
  hit.impulse+=amount;
  push(scale3(n,amount));
  const delta=relative(),tangent=advance(delta,n,-dot(delta,n)),length=Math.hypot(...tangent);
  if(length<1e-8)return;
  const dir=scale3(tangent,1/length);
  const friction=Math.sqrt(ma.friction*mb.friction);
  push(scale3(dir,-Math.min(amount*friction,length/Math.max(1e-9,inertia(dir)))));
}
function anchor(e,local){
  return vectorArray(e.LocalToWorldPoint(new Vector3(...local)));
}
Object.assign(Physics,{
  SetAngularVelocity(e,w){
    const b=bodyOwner(e).Body;
    b.angularVelocity=unlocked(finite3(w),b.lockRotation);
  },
  AddTorque(e,t){
    const b=bodyOwner(e).Body;
    torques.set(b,advance(torques.get(b)??zero3,finite3(t),1));
  },
  ImpulseAt(e,j,point){
    const obj=collider(bodyOwner(e));
    if(obj.b.contour)fitContour(obj);
    applyImpulse(obj,sub(finite3(point),obj.p),finite3(j));
  },
  CreateJoint(first,second,{type="Distance",anchorA=zero3,anchorB=zero3,length,collide=false}={}){
    const a=bodyOwner(first),b=bodyOwner(second);
    const u=[...finite3(anchorA)],v=[...finite3(anchorB)];
    if(type==="Ball")length=0;
    length??=Math.hypot(...sub(anchor(a,u),anchor(b,v)));
    if(a===b||!["Ball","Distance"].includes(type)||!Number.isFinite(length)||length<0)
      throw RangeError("Invalid joint");
    const j={a,b,u,v,length,collide};
    joints.add(j);
    const Remove=trackCleanup(()=>joints.delete(j));
    return Object.freeze({Remove});
  }
});
function jointRows(boxes,h){
  const rows=[],excluded=new Set();
  if(!joints.size)return {rows,excluded};
  const lookup=new Map(boxes.map(o=>[o.e,o]));
  for(const j of joints){
    if(!j.a.IsAlive||!j.b.IsAlive){joints.delete(j);continue;}
    const a=lookup.get(j.a),b=lookup.get(j.b);
    if(!a||!b)continue;
    if(!j.collide){excluded.add(j.a.Id+":"+j.b.Id);excluded.add(j.b.Id+":"+j.a.Id);}
    const p=anchor(j.a,j.u),q=anchor(j.b,j.v),ra=sub(p,a.p),rb=sub(q,b.p);
    const d=sub(q,p),dist=Math.hypot(...d);
    for(const n of j.length?[dist>1e-8?unit(d):basis[0]]:basis){
      const mass=effective(a,ra,n)+effective(b,rb,n);
      if(mass<1e-9)continue;
      const bias=0.25*(dot(d,n)-j.length)/h;
      rows.push(()=>{
        const error=dot(sub(atVelocity(b,rb),atVelocity(a,ra)),n)+bias;
        const impulse=scale3(n,error/mass);
        applyImpulse(a,ra,impulse);applyImpulse(b,rb,scale3(impulse,-1));
      });
    }
  }
  return {rows,excluded};
}
