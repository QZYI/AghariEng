// Inclusive elapsed CPU-side time. Weak keys let removed instances be collected.
let profiling = false;
const featureCosts = new Map(), methodCosts = new WeakMap();
function recordCost(map, name, start) {
  const stat = map.get(name) ?? [0,0];
  stat[0]++;
  stat[1] += __now() - start;
  map.set(name,stat);
}
function featureTime(name,fn,arg) {
  if (!profiling) return fn(arg);
  const start = __now();
  try { return fn(arg); }
  finally { recordCost(featureCosts,name,start); }
}
const instrumented = new WeakSet();
function instrumentScript(type, instance) {
  for (let proto=instance ?? type.prototype; proto && proto!==Runtime.prototype && proto!==Object.prototype; proto=Object.getPrototypeOf(proto)) {
    if (instrumented.has(proto)) break;
    instrumented.add(proto);
    for (const [name,descriptor] of Object.entries(Object.getOwnPropertyDescriptors(proto))) {
      const fn = descriptor.value;
      if (name==="constructor" || typeof fn!=="function" || !descriptor.configurable) continue;
      Object.defineProperty(proto,name,{...descriptor,value:function(...args) {
        if (!profiling || !this || (typeof this!=="object" && typeof this!=="function")) return fn.apply(this,args);
        if (!methodCosts.has(this)) methodCosts.set(this,new Map());
        const start = __now();
        try { return fn.apply(this,args); }
        finally { recordCost(methodCosts.get(this),name,start); }
      }});
    }
  }
}
function resourceRows() {
  const rows = [];
  for (const [name,stat] of featureCosts) rows.push(["Engine / "+name,...stat]);
  for (const [name,s] of samples) rows.push(["Sample / "+name,s.count,s.total]);
  for (const type of scriptTypes) {
    const methods = new Set();
    for (let p=type.prototype; p && p!==Runtime.prototype && p!==Object.prototype; p=Object.getPrototypeOf(p))
      for (const [key,d] of Object.entries(Object.getOwnPropertyDescriptors(p)))
        if (key!=="constructor" && typeof d.value==="function") methods.add(key);
    const attached = scriptInstances.filter(s=>s.scriptName===type.name);
    if (!attached.length) attached.push({});
    for (const {instance,entity} of attached) {
      const label = type.name+" / "+(entity ? entity.Name+" #"+entity.Id : instance ? "Global" : "Unattached");
      const stats = methodCosts.get(instance);
      const names = new Set(methods);
      if (instance) for (const [k,d] of Object.entries(Object.getOwnPropertyDescriptors(instance)))
        if (typeof d.value==="function") names.add(k);
      const total = [label,0,0];
      rows.push(total);
      for (const name of names) {
        const [calls,time]=stats?.get(name) ?? [0,0];
        rows.push(["    "+name,calls,time]);
        total[1]+=calls;
        total[2]+=time;
      }
    }
  }
  for (const e of entities) {
    let count=0;
    for(const handlers of channels.get(e)?.values() ?? []) count+=handlers.size;
    const label=e.Name+" #"+e.Id+" · "+e.Scripts.length+" scripts · "+count+" listeners";
    rows.push([label,...(methodCosts.get(e)?.get("snapshot") ?? [0,0])]);
  }
  return rows;
}
