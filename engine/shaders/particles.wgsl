@group(1) @binding(1) var tile:sampler;
@group(1) @binding(2) var picture:texture_2d<f32>;
@group(1) @binding(4) var erosion:texture_2d<f32>;
@group(1) @binding(5) var warping:texture_2d<f32>;
@group(2) @binding(0) var<storage,read> params:array<vec4f>;
struct Billboard {
    @builtin(position) clip:vec4f,
    @location(0) uv:vec2f,
    @location(1) color:vec4f,
    @location(2) age:vec2f,
}
fn rnd(seed:u32)->f32{
    var t=seed*747796405u+2891336453u;
    t=((t>>((t>>28u)+4u))^t)*277803737u;
    return f32((t>>22u)^t)/4294967296.0;
}
fn pair(k:u32,i:u32)->vec2f{
    let q=params[96u+k*16u+i/2u];
    return select(q.xy,q.zw,(i&1u)!=0u);
}
fn curve(k:u32,time:f32,seed:u32)->f32{
    let x=saturate(time)*31.0;
    let i=u32(x);
    let r=mix(pair(k,i),pair(k,min(31u,i+1u)),fract(x));
    return mix(r.x,r.y,mix(0.5,rnd(seed+77u*k),params[9].w));
}
fn orient(p:vec3f,r:vec3f)->vec3f{
    let c=cos(r);let s=sin(r);
    let a=vec3f(p.x*c.y+p.z*s.y,p.y,p.z*c.y-p.x*s.y);
    let b=vec3f(a.x,a.y*c.x-a.z*s.x,a.y*s.x+a.z*c.x);
    return vec3f(b.x*c.z-b.y*s.z,b.y*c.z+b.x*s.z,b.z);
}
fn birth(slot:u32)->vec2f{
    let clock=params[0];let schedule=params[1];
    if f32(slot)<schedule.x{return vec2f(0,0);}
    var index=f32(slot)-schedule.x;
    for(var i=0u;i<u32(schedule.y);i++){
        let burst=params[20u+i];
        if index<burst.w{return vec2f(burst.x+floor(index/burst.y)*burst.z,0);}
        index-=burst.w;
    }
    let cycle=floor(((min(clock.x,clock.z)+clock.y)*clock.w-index)/schedule.z);
    return vec2f((cycle*schedule.z+index)/clock.w-clock.y,cycle);
}
@vertex fn vs_particle(@builtin(vertex_index) vertex:u32,@builtin(instance_index) slot:u32)->Billboard{
    var out:Billboard;
    out.clip=vec4f(0,0,-1,1);
    let born=birth(slot);
    let age=params[0].x-born.x;
    if born.y<0.0 || age<0.0 || born.x>params[0].z{return out;}
    let seed=(u32(params[1].w)|(u32(params[15].z)<<16u))+slot*30323u+u32(born.y)*18521u;
    let phase=fract(born.x/params[15].y);
    let lifetime=curve(0u,phase,seed);
    if age>=lifetime{return out;}
    let t=age/lifetime;
    let mode=u32(params[2].w);
    let shape=u32(params[3].w);
    let radius=params[4].w;
    let azimuth=rnd(seed+1u)*6.2831853;
    let around=vec3f(cos(azimuth),0,sin(azimuth));
    let randoms=vec3f(rnd(seed+2u),rnd(seed+3u),rnd(seed+4u));
    let surface=mode==2u;
    var dir=vec3f(0,1,0);var start=vec3f(0);
    if shape==1u || shape==2u {
        dir.y=select(randoms.y*2.0-1.0,randoms.y,shape==2u);
        dir+=around*sqrt(max(0.0,1.0-dir.y*dir.y));
        start=radius*dir*select(pow(randoms.x,1.0/3.0),1.0,surface);
    }else if shape==3u{
        start=randoms-0.5;
        if surface{
            let face=u32(min(2.0,floor(3.0*rnd(seed+5u))));
            start[face]=select(-0.5,0.5,start[face]>0.0);
            dir=vec3f(0);dir[face]=sign(start[face]);
        }
        start*=params[5].xyz;
    }else if shape==4u || shape==5u{
        let r=select(sqrt(randoms.x),1.0,surface);
        start=radius*around*r;
        if shape==4u{
            let angle=params[5].w*r;
            dir=dir*cos(angle)+around*sin(angle);
            if mode==1u {start+=dir*randoms.z*params[5].y;}
        }
    }else if shape==6u{
        let i=272u+min(u32(params[15].x)-1u,u32(randoms.x*params[15].x))*2u;
        start=params[i].xyz*select(1.0,pow(randoms.z,1.0/3.0),mode==1u);
        dir=params[i+1u].xyz;
    }
    if mode==0u {start=vec3f(0);}
    let spread=sin(radians(curve(4u,phase,seed)))*params[9].w;
    dir=safe_unit(dir+spread*(vec3f(rnd(seed+22u),rnd(seed+23u),rnd(seed+24u))*2.0-1.0));
    let rotation=params[3].xyz;
    start=orient(start*params[4].xyz,rotation);
    let speed=curve(2u,phase,seed)*curve(8u,t,seed);
    let velocity=orient(dir,rotation)*speed+params[9].xyz*curve(5u,phase,seed);
    let drag=params[6].w;
    var travel=age;var integral=0.5*age*age;
    if drag>0.001{
        travel=(1.0-exp(-drag*age))/drag;
        integral=(age-travel)/drag;
    }
    var offset=start+velocity*travel+(params[6].xyz+params[7].xyz)*integral;
    let wave=randoms*6.2831853;
    offset+=params[7].w*0.32*(sin(wave+vec3f(3.2,2.4,3.8)*age)-sin(wave));
    offset=orient(offset,params[8].xyz*age+vec3f(0,params[8].w*age,0));
    var world=params[2].xyz+offset;
    for(var i=0u;i<u32(params[14].z);i++){
        let f=params[40u+i];let delta=f.xyz-world;
        let amount=f.w*integral/pow(1.0+length(delta),params[56u+i/4u][i%4u]);
        world+=safe_unit(delta)*clamp(amount,-1000.0,length(delta));
    }
    let corner=array<vec2f,6>(vec2f(-1,-1),vec2f(1,-1),vec2f(1,1),vec2f(-1,-1),vec2f(1,1),vec2f(-1,1))[vertex];
    let angle=curve(3u,phase,seed)+curve(10u,t,seed);
    let size=max(0.0,curve(1u,phase,seed)*curve(7u,t,seed));
    let view=transpose(camera_axes())*(world-frame.eye.xyz);
    let xy=(view.xy+0.5*size*vec2f(corner.x*cos(angle)-corner.y*sin(angle),corner.x*sin(angle)+corner.y*cos(angle)))/tan(frame.angles.z*0.5)/vec2f(frame.viewport.x,1.0);
    let z=(view.z-frame.projection.x)/(frame.projection.y-frame.projection.x);
    out.clip=select(vec4f(xy,frame.projection.y*z,view.z),vec4f(xy/frame.projection.z,z,1),frame.eye.w>0.0);
    out.uv=corner*vec2f(0.5,-0.5)+0.5;
    let k=t*(params[14].w-1.0);
    let index=64u+u32(k);
    out.color=mix(params[index],params[min(index+1u,95u)],fract(k));
    out.color.a*=saturate(curve(6u,phase,seed)*curve(9u,t,seed));
    out.age=vec2f(age,t);
    return out;
}
@fragment fn fs_particle(v:Billboard)->@location(0) vec4f{
    let settings=params[13];let flags=params[12];
    var uv=v.uv;
    let scroll=v.age.x*settings.z;
    if settings.x!=0.0{
        let q=v.uv*settings.y+vec2f(0,scroll);
        var warp=textureSampleLevel(warping,tile,q,0).rg*2.0-1.0;
        if flags.w<0.5{warp=vec2f(noise(vec3f(q*3.2,scroll)),noise(vec3f(q*3.2,scroll+20.0)))*2.0-1.0;}
        uv+=warp*settings.x*params[14].xy;
    }
    let d=distance(uv,vec2f(0.5))*2.0;
    var c=v.color;
    if flags.z>0.5{c*=textureSampleLevel(picture,tile,uv,0);}
    else{c.a*=1.0-smoothstep(0.0,1.0,d);}
    if any(uv<vec2f(0))||any(uv>vec2f(1)){discard;}
    let er=params[10];
    if er.x!=0.0{
        let q=uv+flags.xy*v.age.x;
        var field=textureSampleLevel(erosion,tile,q,0).r;
        if er.w<0.5{field=noise(vec3f(q*5.0,v.age.x));}
        let a=field-er.x*v.age.y;
        let w=max(0.0001,er.z);
        c.a*=smoothstep(-w,w,a);
        c=vec4f(mix(c.rgb,params[11].rgb,params[11].a*(1.0-smoothstep(0.0,max(0.0001,er.y),a))),c.a);
    }
    if settings.w==2.0{return vec4f(mix(vec3f(1),c.rgb,c.a),1);}
    return c;
}
