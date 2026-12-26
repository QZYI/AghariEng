@group(3) @binding(0) var bottom_color:texture_2d<f32>;
@group(3) @binding(1) var bottom_depth:texture_depth_2d;
@group(3) @binding(2) var reflection:texture_2d<f32>;
@group(3) @binding(3) var clamp_linear:sampler;

// Gradient of interpolated value noise. Each wave train has its own drift,
// direction and wavelength, with shorter ripples riding the long swell.
fn slope_at(p:vec2f)->vec2f{
    let b=vec3f(floor(p),3);
    let r=fract(p);
    let s=r*r*(3.0-2.0*r);
    let a=hash(b);
    let c=hash(b+vec3f(1,0,0));
    let d=hash(b+vec3f(0,1,0));
    let e=hash(b+vec3f(1,1,0));
    return (vec2f(c-a,d-a)+(a-c-d+e)*s.yx)*6.0*r*(1.0-r);
}

fn ripples(p:vec2f,t:f32,detail:f32)->vec2f{
    let turn=mat2x2f(0.8,0.6,-0.6,0.8);
    let broad=slope_at(turn*p*0.68+vec2f(t*0.21,0));
    let q=p+broad*0.13;
    let mid=slope_at(q*vec2f(1.38,3.8)+vec2f(-t*0.37,t*0.8));
    let fine=slope_at(turn*q*vec2f(4.4,10.6)+vec2f(t*0.7,t*1.72));
    return (broad*0.039+mid*vec2f(0.022,0.041)+detail*fine*vec2f(0.019,0.028))*frame.ocean.z;
}

// Distance to the bisector of the two nearest moving wave foci.
fn caustic(p:vec2f,t:f32)->f32{
    let q=p+0.12*slope_at(p*1.1+t*0.22);
    let cell=floor(q);
    var near=9.0;
    var second=9.0;
    for(var y=-1;y<=1;y++){
        for(var x=-1;x<=1;x++){
            let b=cell+vec2f(f32(x),f32(y));
            let phase=vec2f(hash(vec3f(b,4)),hash(vec3f(b,7)))*6.28;
            let d=b+0.5+0.43*sin(phase+t*0.84)-q;
            let d2=dot(d,d);
            second=min(second,max(d2,near));
            near=min(near,d2);
        }
    }
    return exp(-17.0*(second-near));
}

fn bottom_z(uv:vec2f)->f32{
    let pixel=clamp(vec2i(uv*frame.viewport.yz),vec2i(0),vec2i(frame.viewport.yz)-1);
    return linear_depth(textureLoad(bottom_depth,pixel,0));
}

@fragment fn fs_water(v:Varyings)->@location(0) vec4f{
    let uv=v.clip.xy/frame.viewport.yz;
    let t=frame.viewport.w*mat.surface.y;
    let ortho=frame.eye.w>0.0;
    let axes=camera_axes();
    let z=dot(v.world-frame.eye.xyz,axes[2]);
    let ray=select(safe_unit(v.world-frame.eye.xyz),axes[2],ortho);
    let p=v.world.xz;
    let detail=1.0-smoothstep(0.04,0.16,length(fwidth(p)));
    let slope=ripples(p,t,detail);
    let normal=safe_unit(mapped_normal(v)+vec3f(slope.x,0,slope.y));
    let dye=v.color.rgb*textureSample(color_map,tile,v.uv).rgb*textureSample(albedo_map,tile,v.uv).rgb;
    let gloss=1.0-0.64*mat.pbr.x*textureSample(rough_map,tile,v.uv).r;
    if frame.flags.x!=0u{return vec4f(normal*0.5+0.5,v.color.w);}

    // Reject refracted samples crossing the silhouette of a foreground object.
    let bend=vec2f(dot(slope,axes[0].xz),dot(slope,axes[2].xz))*vec2f(1.0/frame.viewport.x,1);
    let gap=max(0.0,bottom_z(uv)-z);
    let shift=bend*min(gap,2.0)*0.45/max(1.0,z*0.28);
    let refract_uv=select(uv,uv+shift,bottom_z(uv+shift)>z+gap*0.3);
    let floor_z=bottom_z(refract_uv);
    let path=max(0.0,floor_z-z)/max(0.15,dot(ray,axes[2]));
    let depth=path*max(0.12,abs(ray.y));
    let offset=(refract_uv-uv)*2.0*tan(frame.angles.z*0.5)*select(floor_z,frame.projection.z,ortho);
    let floor_pos=v.world+ray*path+(axes[0]*offset.x*frame.viewport.x-axes[1]*offset.y);
    let sun=sun_dir();
    let lit=visibility(v.world,vec3f(0,1,0))*sun_patch(v.world)*frame.sun.w/3.1;
    var bed=textureSampleLevel(bottom_color,clamp_linear,refract_uv,0).rgb;
    if depth<6.0 && frame.ocean.w>0.0 {
        let q=(floor_pos.xz+sun.xz*depth*0.6)*1.62;
        let lace=caustic(q,t)*(0.28+caustic(q.yx*1.16+1.3,-t));
        bed*=1.0+vec3f(0.75,1,0.82)*lace*lit*frame.ocean.w*2.34*detail*smoothstep(0.0,0.26,depth)*exp(-depth*0.51);
    }
    let absorption=select(path*frame.ocean.x*(0.84+0.45*noise(vec3f(floor_pos.xz*0.41,12))),50.0,floor_z>=frame.projection.y*0.99999);
    let transmission=exp(-absorption*vec3f(1.07,0.38,0.24));
    let mottling=noise(vec3f(p*0.17,t*0.04))*0.77+noise(vec3f(p*0.65+slope,t*0.08))*0.23;
    let deep=mix(vec3f(0.006,0.046,0.112),vec3f(0.018,0.21,0.31),smoothstep(0.19,0.85,mottling));
    let scatter=mix(vec3f(0.025,0.36,0.32),deep,smoothstep(0.3,6.0,absorption));
    let pool=mix(scatter*(0.28+0.72*lit)*dye,bed,transmission);

    let mirrored_uv=uv+bend*vec2f(0.27,0.56)*min(1.0,gap*1.7);
    let reflected=textureSampleLevel(reflection,clamp_linear,mirrored_uv,0).rgb;
    let angle=saturate(dot(normal,-ray));
    let fresnel=0.021+0.979*pow(1.0-angle,5.0);
    let highlight=pow(saturate(dot(reflect(ray,normal),sun)),mix(160.0,850.0,gloss));
    var color=mix(pool,reflected,saturate(fresnel*frame.ocean.y));
    color+=frame.sunlight.rgb*highlight*lit*5.0;
    // A broken wash line and a second retreating contour on shallow shelves.
    let turbulence=noise(vec3f(p*3.1,t*0.48));
    let wash=gap*max(0.18,abs(ray.y))+0.084*(turbulence-0.5);
    let coverage=textureLoad(bottom_color,vec2i(v.clip.xy),0).a;
    let contact=select(1.0,0.03,coverage>0.1 && coverage<0.9);
    let edge=(1.0-smoothstep(0.005,0.054,wash))*mix(0.35,0.95,turbulence);
    let crest=abs(wash-0.135-0.048*sin(t*1.67+p.x*0.87+p.y*0.6));
    let thread=(1.0-smoothstep(0.002,0.016,crest))*smoothstep(0.35,0.58,turbulence);
    let streak=noise(vec3f((p+slope*0.46)*vec2f(2.6,27),t*0.68));
    let glint=(smoothstep(0.054,0.087,slope.y)*smoothstep(0.47,0.74,turbulence)
        +smoothstep(0.86,0.98,streak)*smoothstep(0.47,0.78,turbulence))*detail;

    color=mix(color,vec3f(1.24,1.64,1.83)*(0.38+0.62*lit),saturate(((edge+thread*0.82)*contact+glint)*frame.air.w));
    color=shade(color,v.world,normal,v.uv,frame.viewport.w);
    return vec4f(aerial(color,v.world,frame.eye.xyz),v.color.w);
}
