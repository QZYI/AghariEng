struct Instance {
    position: vec4f,
    rotation: vec4f,
    scale: vec4f,
    tint: vec4f,
}
struct Material { pbr: vec4f, surface: vec4f, emission: vec4f, uniforms:array<vec4f,16> }
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(1) @binding(0) var<uniform> mat: Material;
@group(1) @binding(1) var tile: sampler;
@group(1) @binding(2) var color_map: texture_2d<f32>;
@group(1) @binding(3) var normal_map: texture_2d<f32>;
@group(1) @binding(4) var rough_map: texture_2d<f32>;
@group(1) @binding(5) var metal_map: texture_2d<f32>;
@group(1) @binding(6) var albedo_map: texture_2d<f32>;
@group(1) @binding(7) var ao_map: texture_2d<f32>;
@group(1) @binding(8) var height_map: texture_2d<f32>;
@group(1) @binding(9) var opacity_map:texture_2d<f32>;
@group(1) @binding(10) var emissive_map:texture_2d<f32>;
@group(2) @binding(0) var shadow_map: texture_depth_2d;
@group(2) @binding(1) var shadow_sampler: sampler_comparison;

struct Vertex {
    @location(0) position:vec3f,
    @location(1) normal:vec3f,
    @location(2) color:vec3f,
    @location(3) uv:vec2f,
    @location(4) direction:vec3f,
    @location(5) sample_uv:vec2f,
}
struct Varyings {
    @builtin(position) clip:vec4f,
    @location(0) world:vec3f,
    @location(1) normal:vec3f,
    @location(2) color:vec4f,
    @location(3) uv:vec2f,
    @location(4) @interpolate(flat) decal:f32,
    @location(5) @interpolate(flat) blade:vec4f,
    @location(6) local:vec3f,
    @location(7) @interpolate(flat) object_id:u32,
}

fn rotate(v:vec3f,r:vec3f)->vec3f{
    let c=cos(r);
    let s=sin(r);
    let a=vec3f(v.x*c.y+v.z*s.y,v.y,v.z*c.y-v.x*s.y);
    let b=vec3f(a.x,a.y*c.x-a.z*s.x,a.y*s.x+a.z*c.x);
    return vec3f(b.x*c.z-b.y*s.z,b.y*c.z+b.x*s.z,b.z);
}

fn sun_clip(p:vec3f)->vec4f{
    let d=sun_dir();
    let x=safe_unit(cross(select(vec3f(0,1,0),vec3f(0,0,1),abs(d.y)>0.98),d));
    let y=cross(d,x);
    let radius=frame.weather.z;
    let center=frame.eye.xyz+camera_axes()[2]*radius*0.4;
    let unit=radius/1024.0;
    let snapped=round(vec2f(dot(center,x),dot(center,y))/unit)*unit;
    return vec4f((vec2f(dot(p,x),dot(p,y))-snapped)/radius,0.5-dot(p-center,d)/(4.0*radius),1.0);
}

fn swell(p:vec2f,t:f32)->f32{
    let a=sin(dot(p,vec2f(0.67,1.25))+t*1.1);
    let b=sin(dot(p,vec2f(-1.39,0.43))+t*0.83+a*0.8);
    return (0.036*a+0.024*b)*frame.ocean.z;
}

fn world_position(v:Vertex, obj:Instance)->vec3f{
    let height=textureSampleLevel(height_map,tile,v.sample_uv*mat.pbr.w,0).r*mat.pbr.z;
    var p=rotate((v.position+v.direction*height)*obj.scale.xyz,obj.rotation.xyz)+obj.position.xyz;
    let t=frame.viewport.w*mat.surface.y;
    if mat.surface.x==1.0 {
        p.y+=swell(p.xz,t);
    }else if mat.surface.x==3.0{
        p+=v.normal*noise(p*1.3+vec3f(t*0.1,0,0))*0.27;
    }
    return deform(p,v.normal,v.uv,t);
}

struct ShadowInput { @builtin(position) clip:vec4f, @location(0) uv:vec2f,@location(1) amount:f32 }
fn coverage_threshold(pixel:vec2f)->f32{
    return fract(52.982*fract(dot(floor(pixel),vec2f(0.06711056,0.00583715))));
}
fn opacity(uv:vec2f)->f32{return mat.surface.w*textureSample(opacity_map,tile,uv).r;}
@vertex fn vs_shadow(v:Vertex,@builtin(instance_index) i:u32)->ShadowInput{
    let clip=select(sun_clip(world_position(v,instances[i])),vec4f(0,0,-1,1),instances[i].position.w>0.5);
    return ShadowInput(clip,v.uv*mat.pbr.w,instances[i].scale.w);
}
@fragment fn fs_shadow(v:ShadowInput) {
    if v.amount*opacity(v.uv)<=coverage_threshold(v.clip.xy) {discard;}
}

fn project(world:vec3f)->vec4f{
    let view=transpose(camera_axes())*(world-frame.eye.xyz);
    let focal=1.0/tan(frame.angles.z*0.5);
    let xy=view.xy*focal/vec2f(frame.viewport.x,1.0);
    let depth=(view.z-frame.projection.x)/(frame.projection.y-frame.projection.x);
    let ortho=frame.eye.w>0.0;
    return select(vec4f(xy,frame.projection.y*depth,view.z),vec4f(xy/frame.projection.z,depth,1.0),ortho);
}

fn mirrored(p:vec3f)->vec3f{return vec3f(p.x,2.0*frame.weather.w-p.y,p.z);}

fn transform(v:Vertex,i:u32,mirror:bool)->Varyings{
    let obj=instances[i];
    let world=world_position(v,obj);
    var clip=project(select(world,mirrored(world),mirror));
    if obj.position.w>0.5 {clip.z-=max(0.0,clip.w)*0.000002;}
    // Resolve coplanar selection ties before the visible ID mask is written.
    // Offset by a few depth ULPs only in the main view.
    if !mirror && obj.tint.w>0.5 { clip.z-=max(0.0,clip.w)*0.00000048; }
    let scale=select(vec3f(0.0001),obj.scale.xyz,abs(obj.scale.xyz)>vec3f(0.0001));
    let n=safe_unit(rotate(v.normal/scale,obj.rotation.xyz));
    return Varyings(clip,world,n,vec4f(v.color*obj.tint.xyz,obj.tint.w),v.uv*mat.pbr.w,obj.position.w,vec4f(obj.scale.w,obj.rotation.w,0,0),v.position,i);
}

@vertex fn vs_main(v:Vertex,@builtin(instance_index) i:u32)->Varyings{return transform(v,i,false);}
@vertex fn vs_mirror(v:Vertex,@builtin(instance_index) i:u32)->Varyings{return transform(v,i,true);}

fn sun_patch(p:vec3f)->f32{
    let sun=sun_dir();
    let xz=p.xz-sun.xz*p.y/max(0.24,sun.y);
    let cover=noise(vec3f(xz*0.086+vec2f(frame.viewport.w*frame.weather.x*0.13,0),4.6));
    return 1.0-0.65*smoothstep(0.37,0.79,cover)*saturate(frame.sky.w*1.62)*frame.effects.w;
}
fn visibility(p:vec3f,n:vec3f)->f32{
    if frame.effects.w<=0.0 {return 1.0;}
    let sc=sun_clip(p+n*(frame.weather.z/1500.0));
    let edge=max(abs(sc.x),abs(sc.y));
    if edge>=1.0 || sc.z<0.0 || sc.z>1.0 {return 1.0;}
    let uv=sc.xy*vec2f(0.5,-0.5)+0.5;
    var light=0.0;
    for(var i=0u;i<4u;i++){
        let delta=vec2f(f32(i&1u),f32(i>>1u))-0.5;
        light+=textureSampleCompareLevel(shadow_map,shadow_sampler,uv+delta/1450.0,sc.z-0.00012);
    }
    return 1.0-frame.effects.w*(1.0-smoothstep(0.84,1.0,edge))*(1.0-light*0.25);
}

// Derivative basis also supports mirrored UV islands and non-uniform transforms.
fn mapped_normal(v:Varyings)->vec3f{
    let a=dpdx(v.world);
    let b=dpdy(v.world);
    let u=dpdx(v.uv);
    let w=dpdy(v.uv);
    let orientation=select(-1.0,1.0,u.x*w.y-u.y*w.x>=0.0);
    var n=safe_unit(v.normal);
    if mat.surface.z>0.0 && mat.pbr.z!=0.0 {
        let face=safe_unit(cross(a,b));
        n=select(-face,face,dot(face,n)>0.0);
    }
    let t=safe_unit((a*w.y-b*u.y)*orientation);
    let bitangent=safe_unit((b*u.x-a*w.x)*orientation);
    let m=textureSample(normal_map,tile,v.uv).xyz*2.0-1.0;
    return safe_unit(n*m.z+t*m.x+bitangent*m.y);
}

fn grass_color(p:vec3f)->vec3f {
    let field_value=noise(p*0.32)*0.62+noise(p*1.27)*0.25+noise(p*4.1)*0.13;
    let meadow=mix(vec3f(0.024,0.108,0.058),vec3f(0.21,0.37,0.076),smoothstep(0.26,0.81,field_value));
    let straw=smoothstep(0.57,0.81,noise(p*0.17+8.1));
    return mix(meadow,vec3f(0.37,0.34,0.088),straw*0.46);
}

fn blocked(origin:vec3f,direction:vec3f,reach:f32)->bool{
 for(var i=0u;i<32u;i++){
   let b=frame.blockers[i];
   if b[0].w==0.0 {break;}
   let axes=transpose(mat3x3f(b[1].xyz,b[2].xyz,b[3].xyz));
   let extent=max(vec3f(0.0001),vec3f(b[1].w,b[2].w,b[3].w));
   let p=(axes*(origin-b[0].xyz))/extent;
   let d=(axes*direction)/extent;
   if b[0].w==2.0 {
     let t=clamp(-dot(p,d)/max(1e-14,dot(d,d)),0.0,reach);
     if t>0.0 && dot(p,p)>1.0 && length(p+t*d)<1.0{return true;}
   }else{
     let inv=1.0/select(d,vec3f(1e-9),abs(d)<vec3f(1e-9));
     let a=(-1.0-p)*inv;let c=(1.0-p)*inv;
     let lo=min(a,c);let hi=max(a,c);
     let t=max(lo.x,max(lo.y,lo.z));
     if t>0.0001 && t<min(reach,min(hi.x,min(hi.y,hi.z))){return true;}
   }
 }
 return false;
}
fn lighting(v:Varyings,camera:vec3f)->vec4f{
    var n=mapped_normal(v);
    let eye=select(safe_unit(camera-v.world),-camera_axes()[2],frame.eye.w>0.0);
    // Compare the interpolated normal with the visible side of the triangle.
    // Using world derivatives keeps mirrored transforms and mixed winding valid.
    let geometric=cross(dpdx(v.world),dpdy(v.world));
    if dot(geometric,eye)*dot(geometric,v.normal)<0.0 { n=-n; }
    let layer=textureSample(color_map,tile,v.uv)*textureSample(albedo_map,tile,v.uv);
    if v.decal>0.5 && layer.a<0.5 {discard;}
    let glow=textureSample(emissive_map,tile,v.uv).rgb*mat.emission.rgb*mat.emission.w;
    var base=v.color.rgb*layer.rgb;
    var rough=clamp(mat.pbr.x*textureSample(rough_map,tile,v.uv).r,0.08,1.0);
    let metal=mat.pbr.y*textureSample(metal_map,tile,v.uv).r;
    let ao=textureSample(ao_map,tile,v.uv).r;
    let time=frame.viewport.w;
    let t=time*mat.surface.y;
    let style=frame.weather.y;
    if mat.surface.x==2.0 {
        base*=grass_color(v.world)*0.78;
        rough=0.96;
    }else if mat.surface.x==3.0{
        base*=mix(vec3f(0.58,0.82,1.0),vec3f(1.65),smoothstep(0.2,0.83,noise(v.world+vec3f(t*0.07,0,0))));
    }

    if frame.flags.x!=0u {return vec4f(n*0.5+0.5,v.color.w);}
    let l=sun_dir();
    let h=safe_unit(eye+l);
    let nl=saturate(dot(n,l));
    // Two-sided meshes can be seen from below. A negative N.V used to
    // saturate the entire back face to the reflected sky.
    let nv=max(abs(dot(n,eye)),0.001);
    let nh=saturate(dot(n,h));
    let f0=mix(vec3f(0.04),base,metal);
    let fresnel=f0+(1.0-f0)*pow(1.0-saturate(dot(h,eye)),5.0);
    let a2=rough*rough*rough*rough;
    let den=nh*nh*(a2-1.0)+1.0;
    let distribution=a2/max(0.000001,3.14159*den*den);
    let k=(rough+1.0)*(rough+1.0)*0.125;
    let spec=distribution*fresnel/(4.0*mix(nv,1.0,k)*mix(nl,1.0,k));
    let diff=(1.0-fresnel)*(1.0-metal)*base/3.14159;
    let ramp=mix(nl,0.58*smoothstep(-0.09,0.29,dot(n,l))+0.42*nl,style);
    let light=frame.sunlight.rgb*frame.sun.w*select(1.0,visibility(v.world,n)*sun_patch(v.world),v.blade.y>0.5);
    let ambient=mix(vec3f(0.105,0.095,0.12),frame.haze.rgb*vec3f(0.32,0.32,0.41),n.y*0.5+0.5);
    let reflected_dir=reflect(-eye,n);
    let reflected=sky_color(reflected_dir);
    let env=mix(reflected,ambient,rough)*(f0+(1.0-f0)*pow(1.0-saturate(nv),5.0)*(1.0-rough));
    var color=light*(diff*ramp+spec*nl)+(ambient*base*(1.0-metal)*frame.sunlight.w+env)*ao;
    // Broad wrap from the sky on edges facing the light.
    let rim=pow(1.0-saturate(nv),3.0)*smoothstep(-0.12,0.62,dot(l,n));
    color+=style*rim*light*0.105;
    for(var i=0u;i<u32(frame.projection.w);i++){
        let lamp=frame.lights[i];
        let delta=lamp[0].xyz-v.world;
        var dir=safe_unit(delta);
        var reach=length(delta);
        var strength=pow(saturate(1.0-reach/lamp[0].w),2.0);
        if lamp[1].w< -1.5 {dir=-lamp[1].xyz;reach=1e6;strength=1.0;}
        else if lamp[1].w>=0.0 { strength*=smoothstep(lamp[1].w,mix(lamp[1].w,1.0,0.2),dot(-dir,lamp[1].xyz)); }
        let cosine=saturate(dot(n,dir));
        if cosine*strength>0.0 {
            if lamp[3].x>0.0 && v.blade.y>0.5 && blocked(v.world+n*0.002,dir,reach){continue;}
            let glossy=pow(saturate(dot(safe_unit(dir+eye),n)),mix(128.0,3.0,rough));
            color+=lamp[2].rgb*lamp[2].w*strength*cosine*(diff+f0*glossy);
        }
    }
    color=material_surface(color,v,n,eye,time)+glow;
    return vec4f(aerial(color,v.world,camera),v.color.w);
}
@fragment fn fs_main(v:Varyings)->@location(0) vec4f{
    if v.blade.x*opacity(v.uv)<=coverage_threshold(v.clip.xy) {discard;}
    return lighting(v,frame.eye.xyz);
}
@fragment fn fs_mirror(v:Varyings)->@location(0) vec4f{
    if v.blade.x*opacity(v.uv)<=coverage_threshold(v.clip.xy) {discard;}
    let color=lighting(v,mirrored(frame.eye.xyz));
    if v.world.y<frame.weather.w {discard;}
    return vec4f(color.rgb,1);
}
@fragment fn fs_wireframe(v:Varyings)->@location(0) vec4f{
    return vec4f(1.3,1.4,1.6,v.color.w);
}

