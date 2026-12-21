// A collider overrides the render surface unless explicitly set to mesh contour.
const boxIndices = [
  0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4, 1, 5, 7, 1,
  7, 3,
];
function corners(box) {
  return Array.from({ length: 8 }, (_, i) =>
    box.axes.reduce((p, n, j) => advance(p, n, i & (1 << j) ? box.h[j] : -box.h[j]), box.p),
  );
}
// The solver uses all active triangle children. Queryable is a search filter.
function shapeFor(e, forContact=false) {
  if (e.Terrain) {
    const { heights, size, resolution:cells=64 } = e.Terrain, side=cells+1;
    const points = heights.map((y, i) =>
      vectorArray(
        e.LocalToWorldPoint(
          new Vector3(((i % side) / cells - 0.5) * size, y, (Math.floor(i / side) / cells - 0.5) * size),
        ),
      ),
    );
    const indices = [];
    for (let z = 0; z < cells; z++)
      for (let x = 0; x < cells; x++) {
        const i = side * z + x;
        indices.push(i, i + side, i + 1, i + 1, i + side, i + (side+1));
      }
    return { points, indices };
  }
  if(e._body?.contour){
    const points=[],indices=[];
    for(const c of contourChildren(e,forContact)){
      const offset=points.length;
      for(const i of c.Mesh.Indices)indices.push(i+offset);
      for(const p of worldVertices(c))points.push(p);
    }
    return {points,indices};
  }
  if(e._body)return collider(e);
  return { points: worldVertices(e), indices: e.Mesh.Indices };
}
function contourOwner(e){
  for(let p=e.Parent;p;p=p.Parent)if(p._body)return p._body.contour?p:null;
  return null;
}
function targets(options) {
  const { root = Scene, ignore, filter, includeSensors = true } = options;
  const ignored=new Set(Array.isArray(ignore)?ignore:[ignore]);
  for(const item of [...ignored]) if(item?.Mesh){
    const owner=item.Parent?._body ? item.Parent : contourOwner(item);
    if(owner)ignored.add(owner);
  }
  return scopeOf(root).filter(
    (e) =>
      e.Active &&
      (e._body || (e.Mesh && !e.Parent?._body && !contourOwner(e)) || e.Terrain) &&
      (!e._body?.attached || e.Children.some(c=>c.Active&&c.Queryable)) &&
      !ignored.has(e) &&
      ((options.layerMask??0xffffffff)&(1<<(e._body?.layer??e.Layer))) &&
      (options.layer===undefined || options.layer===(e._body?.layer??e.Layer)) &&
      (includeSensors || !e.Body?.sensor) &&
      (!filter || filter(e)),
  );
}
function sweepSphere(e, o, d, r, limit,forContact=false) {
  const b = shapeFor(e,forContact);
  if(b.half){
    const start=vectorArray(o),dir=unit(vectorArray(d));
    let t=0;
    for(let i=0;i<48 && t<=limit;i++){
      const p=advance(start,dir,t),core=closestCore(p,b),delta=sub(p,core),len=Math.hypot(...delta);
      const n=len?unit(delta):dir.map(x=>-x),gap=len-r-b.r;
      if(gap<=1e-7)return {Entity:e,Distance:t,Normal:new Vector3(...n),Position:new Vector3(...advance(core,n,b.r))};
      const rate=-dot(dir,n);
      if(rate<=0)return null;
      t+=gap/rate;
    }
    return null;
  }
  if (b.r) {
    const delta = sub(vectorArray(o), b.p),
      v = unit(vectorArray(d)),
      s = dot(delta, v),
      c = dot(delta, delta) - (r + b.r) ** 2;
    const t = c <= 0 ? 0 : -s - Math.sqrt(s * s - c);
    if (!(t >= 0 && t <= limit)) return null;
    const n = advance(delta, v, t),
      normal = dot(n, n) > 1e-14 ? unit(n) : v.map((x) => -x);
    return {
      Entity: e,
      Distance: t,
      Normal: new Vector3(...normal),
      Position: new Vector3(...advance(b.p, normal, b.r)),
    };
  }
  if (b.axes && b.axes.every((axis, i) => Math.abs(dot(sub(vectorArray(o), b.p), axis)) <= b.h[i]))
    return { Entity: e, Position: o, Distance: 0, Normal: d.Normalized().Scale(-1) };
  return castMesh(o, d, r, limit, e, b.points ?? corners(b), b.indices ?? boxIndices);
}
function sweep(o, d, r, options = {}) {
  o=asVector(o);d=asVector(d);
  const limit = options.maxDistance ?? Infinity;
  if (!(limit >= 0) || !Number.isFinite(r) || r < 0 || !vectorArray(o).every(Number.isFinite))
    throw RangeError("Invalid cast");
  unit(vectorArray(d));
  return targets(options)
    .map((e) => sweepSphere(e, o, d, r, limit))
    .filter(Boolean)
    .sort((a, b) => a.Distance - b.Distance);
}
function extentOn(box, n) {
  return box.axes.reduce((s, a, i) => s + box.h[i] * Math.abs(dot(a, n)), 0);
}
// Separating axes of the triangle and box. Keep the minimum translation for resolution.
function triangleContact(box, a, b, c) {
  const edges = [sub(b, a), sub(c, b), sub(a, c)],
    face = cross(edges[0], edges[1]);
  if (dot(face, face) < 1e-16) return null;
  if (box.r) {
    const normal = unit(face),
      dist = dot(sub(box.p, a), normal);
    if (Math.abs(dist) > box.r) return null;
    let best = Infinity,
      axis;
    const projected = advance(box.p, normal, -dist);
    let inside = true;
    for (const [i, p] of [a, b, c].entries()) {
      const edge = edges[i],
        w = sub(box.p, p);
      if (dot(cross(edge, sub(projected, p)), normal) < 0) inside = false;
      const v = advance(w, edge, -Math.max(0, Math.min(1, dot(w, edge) / dot(edge, edge))));
      const len = Math.hypot(...v);
      if (len < best) {
        best = len;
        axis = len ? unit(v) : normal;
      }
    }
    if (inside) return [normal.map((x) => (dist < 0 ? -x : x)), box.r - Math.abs(dist)];
    return best <= box.r ? [axis, box.r - best] : null;
  }
  let min = Infinity,
    normal;
  for (const axis of [face, ...box.axes, ...edges.flatMap((v) => box.axes.map((w) => cross(v, w)))]) {
    if (dot(axis, axis) < 1e-14) continue;
    const n = unit(axis),
      r = extentOn(box, n),
      center = dot(box.p, n);
    const values = [dot(a, n), dot(b, n), dot(c, n)];
    const pos = Math.max(...values) - center + r,
      neg = center + r - Math.min(...values);
    if (pos < 0 || neg < 0) return null;
    if (Math.min(pos, neg) < min) {
      min = Math.min(pos, neg);
      normal = pos < neg ? n : n.map((x) => -x);
    }
  }
  return [normal, min];
}
function meshContact(box, { points, indices }) {
  if(box.half){
    const p=segmentEnd(box,-1);
    const hit=castMesh(p,box.axes[1],box.r,box.half*2,null,points,indices);
    if(!hit)return null;
    const n=vectorArray(hit.Normal);
    const depth=box.r-dot(sub(box.p,vectorArray(hit.Position)),n)+box.half*Math.abs(dot(n,box.axes[1]));
    return [n,Math.max(0,depth)];
  }
  let best = null;
  for (let i = 0; i < indices.length; i += 3) {
    const pair = triangleContact(
      box,
      points[indices[i]],
      points[indices[i + 1]],
      points[indices[i + 2]],
    );
    if (pair && (!best || pair[1] > best[1])) best = pair;
  }
  return best;
}
// Cache world triangles once per fixed step, including nested visuals. Stop
// at child bodies, which have their own collision filters and transforms.
function contourChildren(e,forContact){
  const found=[],stack=[...e.Children];
  for(const c of stack){
    if(!c.Active||c._body)continue;
    if(c.Mesh&&(forContact||c.Queryable))found.push(c);
    stack.push(...c.Children);
  }
  return found;
}
function fitContour(o){
  o.mesh=shapeFor(o.e,true);
  o.bound=0;
  o.h=[0,0,0];
  for(const p of o.mesh.points){
    const d=sub(p,o.p);
    o.bound=Math.max(o.bound,Math.hypot(...d));
    for(let i=0;i<3;i++)o.h[i]=Math.max(o.h[i],Math.abs(dot(d,o.axes[i])));
  }
}
function outsideTriangleBounds(body,a,b,c){
  for(let i=0;i<3;i++){
    if(body.p[i]+body.bound<Math.min(a[i],b[i],c[i]) ||
       body.p[i]-body.bound>Math.max(a[i],b[i],c[i]))return true;
  }
  return false;
}
// Test actual moving mesh edges against the other surface. Project the
// intersecting endpoints onto the face and retain the deepest penetration.
function crossing(moving,surface){
  const {points:p,indices:ids}=surface.mesh;
  const {points:q,indices:edges}=moving.mesh;
  let best=null;
  for(let i=0;i<ids.length;i+=3){
    const a=p[ids[i]],b=p[ids[i+1]],c=p[ids[i+2]];
    if(outsideTriangleBounds(moving,a,b,c))continue;
    const ab=sub(b,a),bc=sub(c,b),ca=sub(a,c),face=cross(ab,bc);
    if(dot(face,face)<1e-14)continue;
    const axis=unit(face),center=dot(sub(moving.p,a),axis);
    if(Math.abs(center)>moving.bound)continue;
    const n=center<0?scale3(axis,-1):axis;
    let depth=-1;
    for(let k=0;k<edges.length;k++){
      const u=q[edges[k]],v=q[edges[k%3===2?k-2:k+1]];
      const x=dot(sub(u,a),n),y=dot(sub(v,a),n);
      if(x*y>0||Math.abs(x-y)<1e-10)continue;
      const hit=advance(u,sub(v,u),x/(x-y));
      if(dot(cross(ab,sub(hit,a)),axis)<-1e-7||dot(cross(bc,sub(hit,b)),axis)<-1e-7||
         dot(cross(ca,sub(hit,c)),axis)<-1e-7)continue;
      depth=Math.max(depth,-Math.min(x,y));
    }
    if(depth>=0&&(!best||depth<best[1]))best=[n,depth];
  }
  return best;
}
function contourContact(a,b,surface){
  if(a.mesh&&b.mesh){
    const first=crossing(b,a),second=crossing(a,b);
    if(second&&(!first||second[1]<first[1]))return [scale3(second[0],-1),second[1]];
    return first;
  }
  const other=surface===a?b:a;
  const pair=meshContact(other,surface.mesh);
  return !pair||surface===a?pair:[scale3(pair[0],-1),pair[1]];
}
// Continuous SAT. Intersect the interval of overlap on each face and edge axis.
function sweepBox(o, d, half, options = {}) {
  o=asVector(o);d=asVector(d);
  const p = vectorArray(o),
    dir = unit(vectorArray(d)),
    h = vectorArray(half),
    max = options.maxDistance ?? Infinity;
  if (!p.every(Number.isFinite) || !h.every((x) => Number.isFinite(x) && x > 0) || !(max >= 0))
    throw RangeError("Invalid box cast");
  const hits = [];
  for (const entity of targets(options)) {
    const shape = shapeFor(entity);
    if(shape.half){
      let t=0;
      for(let i=0;i<48&&t<=max;i++){
        const box={p:advance(p,dir,t),h,axes:basis};
        const [ball]=capsulePair(shape,box);
        const point=closestCore(ball.p,box),delta=sub(point,ball.p),len=Math.hypot(...delta);
        const n=len?unit(delta):dir.map(x=>-x);
        if(len-shape.r<=1e-7){
          hits.push({Entity:entity,Position:new Vector3(...point),Normal:new Vector3(...n),Distance:t});
          break;
        }
        const rate=-dot(dir,n);
        if(rate<=0)break;
        t+=(len-shape.r)/rate;
      }
      continue;
    }
    if (shape.r) {
      const box = { p, h, axes: basis };
      const reversed = castMesh(
        new Vector3(...shape.p),
        new Vector3(...dir).Scale(-1),
        shape.r,
        max,
        entity,
        corners(box),
        boxIndices,
      );
      if (shape.p.every((v, i) => Math.abs(v - p[i]) <= h[i]))
        hits.push({ Entity: entity, Position: o, Normal: d.Normalized().Scale(-1), Distance: 0 });
      else if (reversed) {
        const normal = reversed.Normal.Scale(-1);
        hits.push({
          ...reversed,
          Normal: normal,
          Position: new Vector3(...shape.p).Add(normal.Scale(shape.r)),
        });
      }
      continue;
    }
    const points = shape.points ?? corners(shape),
      indices = shape.indices ?? boxIndices;
    let best = null;
    if (shape.axes && overlap({ p, h, axes: basis }, shape))
      best = { Entity: entity, Distance: 0, Position: o, Normal: d.Normalized().Scale(-1) };
    for (let i = 0; i < indices.length && best?.Distance !== 0; i += 3) {
      const a = points[indices[i]],
        b = points[indices[i + 1]],
        c = points[indices[i + 2]];
      const edges = [sub(b, a), sub(c, b), sub(a, c)],
        face = cross(edges[0], edges[1]);
      if (dot(face, face) < 1e-14) continue;
      let enter = 0,
        exit = best?.Distance ?? max,
        normal = dir.map((x) => -x);
      for (const axis of [face, ...basis, ...edges.flatMap((v) => basis.map((w) => cross(v, w)))]) {
        if (dot(axis, axis) < 1e-14) continue;
        const n = unit(axis),
          r = h.reduce((s, x, j) => s + x * Math.abs(n[j]), 0),
          center = dot(p, n),
          speed = dot(dir, n);
        const values = [dot(a, n), dot(b, n), dot(c, n)];
        const low = Math.min(...values) - r - center,
          high = Math.max(...values) + r - center;
        if (Math.abs(speed) < 1e-12) {
          if (low > 0 || high < 0) {
            exit = -1;
            break;
          }
          continue;
        }
        const first = Math.min(low / speed, high / speed);
        if (first > enter) {
          enter = first;
          normal = speed > 0 ? n.map((x) => -x) : n;
        }
        exit = Math.min(exit, Math.max(low / speed, high / speed));
        if (exit < enter) break;
      }
      if (enter <= exit) {
        const center = advance(p, dir, enter);
        best = {
          Entity: entity,
          Distance: enter,
          Position: new Vector3(...center.map((v, j) => v - h[j] * Math.sign(normal[j]))),
          Normal: new Vector3(...normal),
        };
      }
    }
    if (best) hits.push(best);
  }
  return hits.sort((a, b) => a.Distance - b.Distance);
}
// Only treat closed surfaces as solid. Open triangles must not fill a half-space.
function containsPoint(shape, point) {
  const { points, indices } = shape;
  let angle = 0;
  for (let i = 0; i < indices.length; i += 3) {
    const a = sub(points[indices[i]], point),
      b = sub(points[indices[i + 1]], point),
      c = sub(points[indices[i + 2]], point);
    const x = Math.hypot(...a),
      y = Math.hypot(...b),
      z = Math.hypot(...c);
    angle +=
      2 * Math.atan2(dot(a, cross(b, c)), x * y * z + dot(a, b) * z + dot(b, c) * x + dot(c, a) * y);
  }
  return Math.abs(Math.abs(angle) - 4 * Math.PI) < 1e-4;
}
function overlaps(p, h, r, options) {
  if (![...vectorArray(p), ...h, r].every(Number.isFinite) || r < 0 || h.some((x) => x < 0))
    throw RangeError("Invalid overlap shape");
  const box = { p: vectorArray(p), axes: basis, h, r };
  return targets(options).filter((e) => {
    const shape = shapeFor(e);
    return shape.points
      ? meshContact(box, shape) || (!e.Terrain && containsPoint(shape, box.p))
      : overlap(box, shape);
  });
}
Object.assign(Physics, {
  RaycastAny(o,d,options){return Physics.Raycast(o,d,options)!==null},
  OverlapsSphere(p,r,options){return Physics.OverlapSphere(p,r,options).length>0},
  OverlapsBox(p,h,options){return Physics.OverlapBox(p,h,options).length>0},
  RaycastAll(o,d,options){return sweep(o,d,0,options);},
  Raycast(o, d, options) {
    return sweep(o, d, 0, options)[0] ?? null;
  },
  Shapecast(o, d, shape, options) {
    if (shape?.halfExtents) return sweepBox(o, d, shape.halfExtents, options);
    return sweep(o, d, typeof shape === "number" ? shape : shape.radius, options);
  },
  OverlapSphere(p, r, options = {}) {
    return overlaps(p, [r, r, r], r, options);
  },
  OverlapBox(p, h, options = {}) {
    return overlaps(p, vectorArray(h), 0, options);
  },
});
