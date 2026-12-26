@group(3) @binding(2) var ground_color:texture_2d<f32>;
@group(3) @binding(0) var<storage,read> roots:array<u32>;
@group(3) @binding(1) var<storage,read> terrain:array<f32>;

@group(3) @binding(3) var<storage,read> paint_map:array<u32>;
fn painted(uv:vec2f)->f32{
    let span=bitcast<f32>(paint_map[0]);
    if span<=0.0{return 1.0;}
    let p=vec2u(clamp(uv/span*256.0,vec2f(0),vec2f(255)));
    let pixel=p.x+p.y*256u;
    return unpack4x8unorm(paint_map[1u+pixel/4u])[pixel%4u];
}

// Packed UploadVertex, same stride as the regular vertex input.
fn ground(i:u32)->Vertex{
    let b=roots[i]*16u;
    return Vertex(vec3f(terrain[b],terrain[b+1],terrain[b+2]),
        vec3f(terrain[b+3],terrain[b+4],terrain[b+5]),
        vec3f(terrain[b+6],terrain[b+7],terrain[b+8]),
        vec2f(terrain[b+9],terrain[b+10]),vec3f(terrain[b+11],terrain[b+12],terrain[b+13]),vec2f(terrain[b+14],terrain[b+15]));
}

fn random01(i:u32)->f32{
    var h=i*747796405u+2891336453u;
    h=((h>>((h>>28u)+4u))^h)*277803737u;
    return f32((h>>22u)^h)*(1.0/4294967296.0);
}

@vertex fn vs_grass(@builtin(vertex_index) vertex:u32,@builtin(instance_index) index:u32)->Varyings{
    let obj=instances[index];
    let blade=vertex/9u;
    let a=ground(blade*6u);
    let b=ground(blade*6u+1u);
    let c=ground(blade*6u+2u);
    let stored=roots[blade*6u+5u];
    let lattice=stored!=0xffffffffu;
    let seed=select(blade*5u,stored,lattice);
    let u=sqrt(random01(seed));
    let v=random01(seed+1u);
    let uvw=vec2f(bitcast<f32>(roots[blade*6u+3u]),bitcast<f32>(roots[blade*6u+4u]));
    let weights=select(vec3f(1.0-u,u*(1.0-v),u*v),vec3f(1.0-uvw.x-uvw.y,uvw),lattice);
    let root=mat3x3f(world_position(a,obj),world_position(b,obj),world_position(c,obj))*weights;
    let uv=(mat3x2f(a.uv,b.uv,c.uv)*weights)*mat.pbr.w;
    let scale=select(vec3f(0.0001),obj.scale.xyz,abs(obj.scale.xyz)>vec3f(0.0001));
    let normal=safe_unit(rotate((mat3x3f(a.normal,b.normal,c.normal)*weights)/scale,obj.rotation.xyz));
    let dist=distance(root,frame.eye.xyz);
    // Fade before reaching the edge of the snapped camera lattice, including
    // the maximum distance between the eye and the nearest 4-unit center.
    let budget=min(45.0,sqrt(360000.0/(3.141593*max(frame.grass_options.z,0.01))))-2.9;
    let reach=select(41.0*frame.meadow.w,min(41.0*frame.meadow.w,max(1.0,budget)),lattice);
    let fraction=dist/reach;
    let weight=painted(uv/mat.pbr.w);
    let density=1.0-0.44*smoothstep(0.25,0.54,fraction)-0.44*smoothstep(0.55,0.89,fraction);
    let lod=(1.0-smoothstep(0.62,1.0,fraction))*smoothstep(0.0,0.48,weight);
    // Reject the whole tuft before sampling colors. Allow for the longest
    // wind-bent tip even at a narrow field of view.
    let clip=project(root);
    let margin=frame.meadow.x*(3.0+4.0*frame.weather.x)*(1.0+1.0/tan(frame.angles.z*0.5));
    let outside=any(abs(clip.xy)>vec2f(clip.w)+margin/vec2f(min(frame.viewport.x,1.0),1.0));
    if outside || normal.y<0.44 || lod<=0.0 || random01(seed+2u)>weight*density {
        return Varyings(vec4f(0,0,-1,1),root,normal,vec4f(0),uv,0.0,vec4f(0),root,0u);
    }
    let corners=array<vec2f,9>(vec2f(-1,0),vec2f(1,0),vec2f(-1,0.54),
        vec2f(-1,0.54),vec2f(1,0),vec2f(1,0.54),
        vec2f(-1,0.54),vec2f(1,0.54),vec2f(0,1));
    let xy=corners[vertex%9u];
    let h=xy.y;
    let size=random01(seed+3u);
    let turn=random01(seed+4u)*6.283;
    let clump=noise(root*2.35);
    let flower=random01(seed+1112u)<frame.meadow.y*smoothstep(0.55,0.73,clump);
    let height=frame.meadow.x*(0.39+0.69*size+0.62*clump+select(0.0,0.33,flower))*lod;
    let phase=frame.viewport.w*mat.surface.y*frame.weather.x;
    let breeze=sin(root.x*1.7+root.z*0.8-phase*4.1)+0.4*sin(root.z*3.1-phase*7.7);
    let lean=vec3f(cos(turn),0,sin(turn))*0.37+vec3f(0.13+frame.weather.x*breeze*0.56,0,clump*0.67-0.31);
    let right=camera_axes()[0];
    let width=height*(0.037+0.031*size)*(1.0-0.61*h)*mix(0.55,1.0,lod);
    var p=root+height*(vec3f(0,h-0.035,0)+lean*h*(0.28+0.72*h))+right*width*xy.x;
    let base=grass_color(root)*obj.tint.xyz*textureSampleLevel(color_map,tile,uv,0).rgb*textureSampleLevel(albedo_map,tile,uv,0).rgb;
    var blade_color=base*mix(vec3f(0.36,0.54,0.66),vec3f(1.45,1.25,0.91),h);
    if flower && lod>0.55 {
        // A narrow stem and two petals sharing the blade's triangle budget.
        let tip=root+height*(vec3f(0,0.95,0)+lean*0.68);
        let point=vertex%9u;
        let petal=point>=3u;
        let petal_side=select(-1.0,1.0,point>=6u);
        let end=point%3u;
        if petal{
            let petal_uv=array<vec2f,3>(vec2f(0,-0.016),vec2f(0.104,0.051),vec2f(0.018,0.106))[end];
            p=tip+height*(right*petal_side*petal_uv.x+camera_axes()[1]*petal_uv.y);
            blade_color=select(vec3f(1.34,1.15,0.89),vec3f(0.74,0.55,1.4),clump>0.71);
            if end==0u {blade_color=vec3f(1.03,0.65,0.15);}
        }else{
            p=select(root+right*xy.x*width*0.37,tip,end==2u);
        }
    }
    for(var i=0u;i<u32(frame.meadow.z);i++){
        let delta=root-frame.bodies[i].xyz;
        let radius=frame.bodies[i].w+height;
        let push=1.0-smoothstep(radius*0.45,radius,length(delta));
        p+=height*h*h*push*(safe_unit(vec3f(delta.x,0,delta.z))*0.93-vec3f(0,0.73,0));
    }
    let at=(clip.xy/clip.w*vec2f(0.5,-0.5)+0.5)*frame.viewport.yz;
    let variation=1.0+(size*2.0-1.0)*frame.grass_options.y;
    return Varyings(project(p),p,normal,vec4f(blade_color*sun_patch(root),obj.tint.w),uv,0.0,vec4f(at,lod,variation),root,0u);
}

@fragment fn fs_grass(v:Varyings)->@location(0) vec4f{
    if frame.flags.x!=0u {return vec4f(v.normal*0.5+0.5,v.color.w);}
    let dither=fract(52.982*fract(dot(floor(v.clip.xy),vec2f(0.06711056,0.00583715))));
    if dither>smoothstep(0.0,0.8,v.blade.z) { discard; }
    let light=visibility(v.world,v.normal)*max(0.0,dot(v.normal,sun_dir()));
    let rgb=v.color.rgb*(vec3f(0.14,0.31,0.54)*frame.sunlight.w+frame.sunlight.rgb*light*frame.sun.w*0.43);
    // Quarter-offset alpha keeps the selection bit and marks reeds for the foam pass.
    var color=aerial(shade(rgb,v.world,v.normal,v.uv,frame.viewport.w),v.world,frame.eye.xyz);
    if frame.grass_options.x>0.0 && all(v.blade.xy>=vec2f(0)) && all(v.blade.xy<frame.viewport.yz) {
        color=mix(color,textureLoad(ground_color,vec2i(v.blade.xy),0).rgb,frame.grass_options.x);
    }
    return vec4f(color*v.blade.w,0.25+v.color.w*0.5);
}
