// The runtime owns the clock. The GPU reconstructs each particle at that time.
class ParticleSystem extends Construct {
  constructor(name="ParticleSystem",options={},id=null) {
    const {Preset="Fire",...overrides}=options;
    if(!["Fire","Smoke","Sparks","Magic","Rain"].includes(Preset))throw Error("Unknown particle preset "+Preset);
    const defaults=JSON.parse(__projectIO("particles",Preset));
    for(const k in overrides)if(!Object.hasOwn(defaults,k))throw Error("Unknown particle setting "+k);
    super(name,null,false,id);
    this._fields=Object.keys(defaults);
    Object.assign(this,defaults,overrides);
    this._callbacks=new Set();
    this._last=null;
  }
  get IsParticleSystem(){return true}
  get IsPlaying(){return this.Playing && this.StopTime==null && !this.Cleared}
  Play(){if(this.Cleared||this.StopTime!=null)this.Restart();else this.Playing=true}
  Pause(){this.Playing=false}
  Stop(clear=true){
    if(this.Cleared)return;
    this.StopTime??=this.Time;
    this.Playing=true;
    if(clear)this._finish();
  }
  Restart(){this.Time=0;this.Cleared=false;this.StopTime=null;this.Playing=true;this._last=null}
  OnFinished(fn){
    if(typeof fn!=="function")throw TypeError("Expected callback");
    this._callbacks.add(fn);
    return trackCleanup(()=>this._callbacks.delete(fn));
  }
  _finish(){
    this.Playing=false;this.Cleared=true;
    for(const fn of [...this._callbacks])dispatch(fn,this);
  }
  record(){
    const data={};
    for(const k of this._fields)data[k]=this[k];
    for(const k of ["ShapeSize","Gravity","Acceleration","OrbitalVelocity","Velocity"])data[k]=finite3(data[k]);
    for(const k of ["Repulsors","Attractors"])data[k]=data[k].map(f=>({...f,position:finite3(f.position)}));
    return data;
  }
}
Object.assign(ParticleSystem,{Preset:enumOf(["Fire","Smoke","Sparks","Magic","Rain"]),
EmissionMode:enumOf(["FixedEmission","VolumeEmission","SurfaceEmission"]),
EmissionShape:enumOf(["Point","Sphere","Hemisphere","Box","Cone","Circle","Mesh"]),
BlendMode:enumOf(["Alpha","Add","Multiply"]),});
Construct.ParticleSystem=(name,options)=>new ParticleSystem(name,options);
function advanceEmitters(dt){
  let finished;
  for(const s of entities){
    if(!(s instanceof ParticleSystem&&s.Active&&s.Playing&&!s.Cleared))continue;
    const pos=vectorArray(s.Position);
    s.Velocity=s._last&&dt>0?sub(pos,s._last).map(x=>x/dt):[0,0,0];
    s._last=pos;
    s.Time+=dt;
    let end=s.StopTime??(s.Duration>0?s.Duration:Infinity);
    if(!s.Rate)end=Math.min(end,Math.max(0,...s.Bursts.map(b=>(b.time??0)+((b.cycles??1)-1)*(b.interval??1))));
    if(s.Time>=end){
      s.StopTime=end;
      const life=s.Lifetime;
      const max=typeof life==="number"?life:Array.isArray(life)?life[1]:Math.max(...life.curve.map(p=>p[1]));
      if(s.Time>=end+max)(finished??=[]).push(s);
    }
  }
  // User callbacks may remove themselves, restart a peer or spawn another emitter.
  if(finished)for(const s of finished){
    if(s.IsAlive&&!s.Cleared&&s.StopTime!=null)s._finish();
  }
}
