struct Frame {
    viewport: vec4f,
    eye: vec4f,
    angles: vec4f,
    flags: vec4u,
    sun: vec4f,
    sunlight: vec4f,
    sky: vec4f,
    haze: vec4f,
    effects: vec4f,
    grade: vec4f,
    weather: vec4f,
    air: vec4f,
    ocean: vec4f,
    meadow: vec4f,
    bodies:array<vec4f,16>,
    grass_options:vec4f,
    projection:vec4f,
    lights:array<mat4x4f,16>,
    blockers:array<mat4x4f,32>,
    post:vec4f,
}
@group(0) @binding(0) var<uniform> frame: Frame;

fn safe_unit(v: vec3f) -> vec3f {
    return v * inverseSqrt(max(1e-15,dot(v,v)));
}

fn camera_axes() -> mat3x3f {
    let a=frame.angles;
    let x=vec3f(cos(a.x),0,-sin(a.x));
    let z=vec3f(sin(a.x)*cos(a.y),sin(a.y),cos(a.x)*cos(a.y));
    let y=cross(z,x);
    return mat3x3f(x*cos(a.w)+y*sin(a.w),y*cos(a.w)-x*sin(a.w),z);
}

fn sun_dir() -> vec3f {
    return safe_unit(frame.sun.xyz+vec3f(0,0.00001,0));
}

fn hash(p:vec3f)->f32{
    var v=fract(p*vec3f(0.1031,0.103,0.0973));
    v+=dot(v,v.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}
fn noise(p:vec3f)->f32{
    let b=floor(p);
    let r=fract(p);
    let s=r*r*(3.0-2.0*r);
    let x=vec3f(1,0,0);
    let y=vec3f(0,1,0);
    let z=vec3f(0,0,1);
    let a=mix(vec4f(hash(b),hash(b+y),hash(b+z),hash(b+y+z)),
              vec4f(hash(b+x),hash(b+x+y),hash(b+x+z),hash(b+x+y+z)),s.x);
    return mix(mix(a.x,a.y,s.y),mix(a.z,a.w,s.y),s.z);
}
fn linear_depth(z:f32)->f32{
    let a=frame.projection.x;let b=frame.projection.y;
    return select(a*b/mix(b,a,z),mix(a,b,z),frame.eye.w>0.0);
}

fn horizon_color(dir:vec3f)->vec3f{
    let forward=pow(saturate(dot(dir,sun_dir())),5.0);
    return frame.haze.rgb*vec3f(0.52,0.82,1.12)+frame.sunlight.rgb*forward*0.26;
}

// Integrate an exponential density profile along the sight line. A second,
// more diffuse layer keeps high peaks blue while mist fills low valleys.
fn aerial(rgb:vec3f,p:vec3f,eye:vec3f)->vec3f {
    let v=p-eye;
    let d=max(0.0,length(v)-frame.air.z);
    let ray=safe_unit(v);
    let slope=clamp((p.y-eye.y)/frame.air.x,-60.0,60.0);
    let integral=select((1.0-exp(-slope))/slope,1.0-0.5*slope,abs(slope)<0.001);
    let low=min(3.0,exp(clamp((frame.air.y-eye.y)/frame.air.x,-60.0,10.0))*integral);
    let altitude=max(0.0,p.y-frame.air.y)/frame.air.x;
    let layer=exp(-altitude*1.72);
    let depth=d*frame.haze.w*(0.17+low*(0.58+0.54*layer));
    let blue=frame.haze.rgb*vec3f(0.23,0.46,0.83);
    let scatter=mix(blue,horizon_color(ray),smoothstep(0.0,1.94,depth)*(0.47+0.53*layer)*exp(-max(0.0,ray.y)*2.0));
    let sun=pow(saturate(dot(ray,sun_dir())),10.0);
    let trans=exp(-depth*vec3f(1.05,1.23,1.48));
    return mix(scatter+sun*frame.sunlight.rgb*0.24,rgb,trans);
}
fn sky_color(dir:vec3f)->vec3f{
    let h=max(dir.y,0.0);
    let sky=mix(horizon_color(dir),frame.sky.rgb,1.0-exp(-h*6.5));
    let lower=mix(sky,frame.sky.rgb*vec3f(1.0,0.69,0.9),smoothstep(0.0,0.38,-dir.y));
    let glow=max(dot(sun_dir(),dir),0.0);
    return lower+frame.sunlight.rgb*(pow(glow,12.0)*0.4+pow(glow,1200.0)*6.0);
}

fn density(p:vec3f)->f32{
    let q=p*vec3f(0.91,0.88,0.91)+0.23*vec3f(noise(p*2.7),noise(p*2.1+2.7),noise(p*2.3-7.3));
    let shape=noise(q)*0.57+noise(q*2.45)*0.26+noise(q*5.4)*0.12+noise(q*11.0)*0.05;
    let height=smoothstep(-0.08,0.14,p.y)*(1.0-smoothstep(0.38,1.35,p.y));
    return smoothstep(-0.048,0.095,shape+frame.sky.w*0.52-0.828-(1.0-height)*0.36);
}
fn cloudscape(ray:vec3f,steps:i32,pixel:vec2f)->vec3f{
    let clear=sky_color(ray);
    if frame.sky.w<=0.0 || ray.y<=-0.02{return clear;}
    // Curve the bottom of the layer away towards the horizon.
    let drift=frame.viewport.w*frame.weather.x*0.06;
    let origin=vec3f(frame.eye.x*0.007+drift+13.2,-0.25,frame.eye.z*0.007+2.6);
    // Start at the cloud base and end at the top of the curved layer.
    let start=max(2.1,0.36/(ray.y+sqrt(ray.y*ray.y+0.01296)));
    let end=3.38/(ray.y+sqrt(ray.y*ray.y+0.12168));
    // Distant rays traverse more volume. Bound the march interval near the horizon.
    // A continuous stride avoids row-wide jumps when the ray length
    // crosses an integer number of steps. Interleave phases per sky texel.
    let step_len=clamp((end-start)/f32(steps),0.022,0.048);
    let samples=i32(ceil(max(0.0,end-start)/step_len));
    let jitter=fract(52.9829189*fract(dot(floor(pixel),vec2f(0.06711056,0.00583715))));
    var cloud=vec3f(0);
    var trans=1.0;
    for(var i=0;i<samples;i++){
        let t=start+step_len*(f32(i)+0.4+0.2*jitter);
        let p=origin+ray*t+vec3f(0,t*t*0.018,0);
        if p.y>1.55 {break;}
        let d=density(p)*smoothstep(2.07,2.52,t);
        if d>0.01{
            let scatter=1.0-exp(-d*step_len*14.0);
            let shadow=density(p+sun_dir()*0.24)*0.66+density(p+sun_dir()*0.46)*0.34;
            let light=smoothstep(-0.32,0.69,d*0.24-shadow*0.78+p.y*0.57);
            let bands=0.18+0.36*smoothstep(0.26,0.35,light)+0.31*smoothstep(0.53,0.62,light)+0.15*smoothstep(0.8,0.86,light);
            let lit=mix(light,bands,frame.weather.y);
            let edge=smoothstep(0.58,0.98,lit);
            let tint=mix(vec3f(0.32,0.49,0.89),vec3f(2.8,2.69,2.5),lit*lit*0.56+edge*0.44);
            cloud+=tint*scatter*trans;
            trans*=1.0-scatter;
            if trans<0.015 {break;}
        }
    }
    let air=smoothstep(-0.024,0.115,ray.y);
    return mix(clear,cloud+clear*trans,air);
}

