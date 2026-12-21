struct Projection {
    origin:vec4f, x:vec4f, y:vec4f, z:vec4f, settings:vec4f,
}
@group(3) @binding(0) var<uniform> projector:Projection;
@group(3) @binding(1) var coverage:texture_2d<f32>;
@group(3) @binding(2) var weight_sampler:sampler;

@vertex fn vs_overlay(v:Vertex,@builtin(instance_index) i:u32)->Varyings {
    let obj=instances[i];
    var world=rotate(v.position*obj.scale.xyz,obj.rotation.xyz)+obj.position.xyz;
    if projector.origin.w>0.0 {
        let weight=textureSampleLevel(coverage,weight_sampler,v.uv/projector.origin.w,0).r;
        world=mix(world,world_position(v,obj),weight);
    }
    var clip=project(world);
    if obj.tint.w>0.5 {clip.z-=max(0.0,clip.w)*0.00000048;}
    let n=safe_unit(rotate(v.normal/select(vec3f(0.0001),obj.scale.xyz,abs(obj.scale.xyz)>vec3f(0.0001)),obj.rotation.xyz));
    return Varyings(clip,world,n,obj.tint,v.uv*mat.pbr.w,0.0,vec4f(obj.scale.w,obj.rotation.w,0,0),v.position,i);
}
@fragment fn fs_overlay(v:Varyings)->@location(0) vec4f {
    var mapped=v;
    let span=projector.origin.w;
    var alpha=1.0;
    if span>0.0 {
        alpha=textureSampleLevel(coverage,weight_sampler,v.uv/(mat.pbr.w*span),0).r;
    } else {
        let d=v.world-projector.origin.xyz;
        let p=vec3f(dot(d,projector.x.xyz)/projector.x.w,dot(d,projector.y.xyz)/projector.y.w,dot(d,projector.z.xyz)/projector.z.w);
        let settings=projector.settings;
        let facing=dot(safe_unit(v.normal),projector.y.xyz);
        let reach=settings.x*0.5;
        let inside=max(abs(p.x),abs(p.z))<=1.0 && p.y<=reach && p.y>=-settings.y-reach;
        mapped.uv=vec2f(0.5+p.x*0.5,0.5-p.z*0.5)*mat.pbr.w;
        alpha=select(0.0,settings.w*smoothstep(0.0,max(0.001,settings.z),facing),inside);
    }
    let tex=textureSample(color_map,tile,mapped.uv)*textureSample(albedo_map,tile,mapped.uv);
    alpha*=opacity(mapped.uv)*v.blade.x;
    let color=lighting(mapped,frame.eye.xyz);
    if alpha<=0.0 { discard; }
    return vec4f(color.rgb,alpha*tex.a);
}
