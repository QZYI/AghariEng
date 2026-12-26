struct Screen { @builtin(position) clip:vec4f, @location(0) uv:vec2f }
@vertex fn fullscreen(@builtin(vertex_index) i:u32)->Screen {
    let p=vec2f(f32((i<<1u)&2u),f32(i&2u));
    return Screen(vec4f(p*2.0-1.0,0,1),vec2f(p.x,1.0-p.y));
}
fn gray(v:f32)->vec4f {return vec4f(vec3f(v),1);}
fn hash(p:vec2f)->f32 {
    let q=vec2u(vec2i(p));
    var v=(q.x*2654435761u)^(q.y*2246822519u);
    v=(v^(v>>16u))*0x7feb352du;
    v=(v^(v>>15u))*0x846ca68bu;
    return f32(v^(v>>16u))/4294967295.0;
}
fn noise(p:vec2f)->f32 {
    let f=floor(p);
    let r=fract(p);
    let t=r*r*(3.0-2.0*r);
    return mix(mix(hash(f),hash(f+vec2f(1,0)),t.x),
               mix(hash(f+vec2f(0,1)),hash(f+1.0),t.x),t.y);
}
fn tile_noise(uv:vec2f,scale:f32,phase:f32)->f32{
    let period=max(1.0,round(scale));
    let p=uv*period+vec2f(phase,0);
    let a=floor(p)-period*floor(floor(p)/period);
    let b=(a+1.0)-period*floor((a+1.0)/period);
    let t=smoothstep(vec2f(0),vec2f(1),fract(p));
    return mix(mix(hash(a),hash(vec2f(b.x,a.y)),t.x),
               mix(hash(vec2f(a.x,b.y)),hash(b),t.x),t.y);
}
fn cells(p:vec2f,jitter:f32)->f32 {
    var d=2.0;
    for(var i=-1;i<=1;i++) {
        for(var j=-1;j<=1;j++) {
            let f=floor(p)+vec2f(f32(i),f32(j));
            d=min(d,length(p-f-mix(vec2f(0.5),vec2f(hash(f),hash(f.yx+vec2f(41,0))),jitter)));
        }
    }
    return d;
}
fn transform_uv(a:vec2f,v:f32,scale:f32,offset:vec2f)->vec4f {
    let m=mat2x2f(cos(v),sin(v),-sin(v),cos(v));
    return vec4f(m*((a-0.5)*scale)+0.5+offset,0,1);
}

fn grad(p:vec2f,f:vec2f)->f32{
 let a=hash(p)*6.283185307;
 return dot(f,vec2f(cos(a),sin(a)));
}
fn perlin(p:vec2f)->f32{
 let i=floor(p);let f=fract(p);
 let t=f*f*f*(f*(f*6.0-15.0)+10.0);
 let x=vec2f(1,0);let y=vec2f(0,1);
 return mix(mix(grad(i,f),grad(i+x,f-x),t.x),mix(grad(i+y,f-y),grad(i+1.0,f-1.0),t.x),t.y);
}
fn simplex_corner(p:vec2f,i:vec2f)->f32{
 let d=p-i+(i.x+i.y)*0.21132487;
 let h=max(0.5-dot(d,d),0.0);
 return h*h*h*h*grad(i,d);
}
fn simplex(p:vec2f)->f32{
 let i=floor(p+(p.x+p.y)*0.3660254);
 let f=p-i;
 let j=i+select(vec2f(0,1),vec2f(1,0),f.x>f.y);
 return 70.0*(simplex_corner(p,i)+simplex_corner(p,j)+simplex_corner(p,i+1.0));
}
fn fractal(p:vec2f,mode:i32,octaves:i32,persistence:f32)->f32{
 var sum=0.0;var freq=1.0;
 var amplitude=0.5;
 for(var i=0;i<octaves;i++){
    let v=perlin(p*freq)*1.4;
    let ridge=1.0-abs(v);
    sum+=select(v*0.5+0.5,select(abs(v),ridge*ridge,mode==2),mode!=0)*amplitude;
    amplitude*=persistence;
    freq*=2.0;
 }
 return sum;
}
fn curl(p:vec2f)->vec4f{
 let x=vec2f(0.01,0);let y=x.yx;
 return vec4f(0.5+20.0*vec2f(perlin(p+y)-perlin(p-y),perlin(p-x)-perlin(p+x)),0,1);
}
fn fold_uv(p:vec2f,k:f32,phase:f32)->vec4f{
 let w=6.283185307/max(1.0,abs(k));
 let f=p-0.5;
 let a=abs(fract((atan2(f.y,f.x)+phase)/w)-0.5)*w;
 return vec4f(0.5+length(f)*vec2f(cos(a),sin(a)),0,1);
}
fn hsv(a:vec4f)->vec4f{
 let p=abs(fract(a.x+vec3f(0,4,2)/6.0)*6.0-3.0);
 return vec4f(a.z*mix(vec3f(1),saturate(p-1.0),a.y),a.a);
}
fn hue_shift(a:vec4f,offset:f32)->vec4f{
 let m=max(a.r,max(a.g,a.b));
 let d=max(1e-6,m-min(a.r,min(a.g,a.b)));
 let h=select(select(4.0+(a.r-a.g)/d,2.0+(a.b-a.r)/d,m==a.g),(a.g-a.b)/d,m==a.r);
 return hsv(vec4f(h/6.0+offset,d/max(m,1e-6),m,a.a));
}
fn hex(p:vec2f)->f32{return max(p.x,dot(p,vec2f(0.5,0.8660254)));}
fn pattern(p:vec2f,value:f32,kind:i32)->vec4f{
 let f=abs(fract(p)-0.5);
 var d=max(f.x,f.y);
 if kind==1 {d=max(abs(fract(p.x+floor(p.y)*0.5)-0.5),f.y);}
 if kind==2 {d=select(f.x,f.y,fract((floor(p.x)+floor(p.y))*0.5)>0.0);}
 if kind==3 {
 let q=vec2f(f.x,abs(fract(p.y*0.57735026)-0.5)*1.7320508);
 d=min(hex(q),hex(vec2f(0.5,0.8660254)-q));
 }
 return gray(select(0.0,1.0,d<0.5-0.12*value));
}
fn raw_uv(q:vec2f)->vec4f{return vec4f(fract(q),0,1);}

fn shape_edge(d:f32,radius:f32,feather:f32)->vec4f {return gray(select(saturate(0.5+(radius-d)/max(feather,1e-8)),select(0.0,1.0,d<=radius),feather==0.0));}
