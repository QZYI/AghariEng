@group(0) @binding(1) var hdr:texture_2d<f32>;
@group(0) @binding(2) var depth:texture_depth_2d;
@group(0) @binding(3) var linear_sampler:sampler;
@group(1) @binding(0) var sky:texture_2d<f32>;
@group(1) @binding(1) var glow:texture_2d<f32>;

@group(1) @binding(2) var sky_sampler:sampler;

@fragment fn atmosphere(s:Screen)->@location(0) vec4f{
    if frame.sky.w < 0.0 {
      let d=distance(s.uv,vec2f(0.5,0.46));
      let dots=1.0-smoothstep(0.04,0.09,length(fract(s.uv*frame.viewport.yz/24.)-0.5));
      return vec4f(mix(vec3f(0.022,0.064,0.074),vec3f(0.005,0.015,0.023),smoothstep(0.,0.74,d))+dots*0.022,1.);
    }
    let xy=(s.uv*2.0-1.0)*vec2f(frame.viewport.x,-1)*tan(frame.angles.z*0.5);
    let ray=normalize(camera_axes()*vec3f(xy,1.0));
    return vec4f(cloudscape(ray,38,s.clip.xy),1);
}

// Fill empty depth before blending transparent particles. Leave selection alpha untouched.
struct SkyPixel { @builtin(frag_depth) z:f32, @location(0) color:vec4f }
@fragment fn background(s:Screen)->SkyPixel{
    return SkyPixel(1.0,vec4f(textureSampleLevel(sky,sky_sampler,s.uv,0).rgb,0));
}
@fragment fn mirror_sky(s:Screen)->@location(0) vec4f{
    let xy=(s.uv*2.0-1.0)*vec2f(frame.viewport.x,-1)*tan(frame.angles.z*0.5);
    let ray=normalize(camera_axes()*vec3f(xy,1.0));
    if ray.y>0.12 {return vec4f(sky_color(ray),0);}
    return vec4f(cloudscape(ray*vec3f(1,-1,1),19,s.clip.xy),0);
}

@fragment fn bright(s:Screen)->@location(0) vec4f{
    var glow_sum=vec3f(0);
    if frame.effects.y>0.0{
        for(var i=0u;i<4u;i++){
            let offset=(vec2f(f32(i&1u),f32(i>>1u))-0.5)*2.0/frame.viewport.yz;
            let col=textureSampleLevel(hdr,linear_sampler,s.uv+offset,0).rgb;
            glow_sum+=max(col-frame.effects.z,vec3f(0));
        }
    }
    return vec4f(glow_sum*0.25,1);
}

fn pixel(p:vec2i)->vec2i{return clamp(p,vec2i(0),vec2i(frame.viewport.yz)-1);}
fn z_at(p:vec2i)->f32{
    let raw=textureLoad(depth,pixel(p),0);
    return linear_depth(raw);
}
fn view_pos(p:vec2i,z:f32)->vec3f{
    let xy=((vec2f(p)+0.5)*2.0/frame.viewport.yz-1.0)*vec2f(frame.viewport.x,-1.0);
    return vec3f(xy*tan(frame.angles.z*0.5)*select(z,frame.projection.z,frame.eye.w>0.0),z);
}
const directions=array<vec2f,8>(vec2f(1,0),vec2f(-1,0),vec2f(0,1),vec2f(0,-1),
    vec2f(0.707,0.707),vec2f(-0.707,0.707),vec2f(0.707,-0.707),vec2f(-0.707,-0.707));

fn grade(col:vec3f)->vec3f{
    let c=max(vec3f(0),col*frame.grade.x*vec3f(1.0+frame.grade.w,1,1.0-frame.grade.w));
    let mapped=c*(1.55*c+0.3)/(c*(1.45*c+0.58)+0.22);
    let luma=dot(mapped,vec3f(0.2126,0.7152,0.0722));
    return saturate((mix(vec3f(luma),mapped,frame.grade.y)-0.4)*frame.grade.z+0.4);
}
fn scene_sample(uv:vec2f)->vec3f{
 let p=pixel(vec2i(uv*frame.viewport.yz));
 if frame.flags.y<2u && textureLoad(depth,p,0)>=0.9999999{return textureSampleLevel(sky,linear_sampler,uv,0).rgb;}
 return textureSampleLevel(hdr,linear_sampler,uv,0).rgb;
}
fn luminance(c:vec3f)->f32{return dot(c/(1.0+c),vec3f(0.299,0.587,0.114));}
fn edge_filter(uv:vec2f,base:vec3f)->vec3f{
 let px=1.0/frame.viewport.yz;
 let x=vec2f(px.x,0);let y=vec2f(0,px.y);
 let mid=luminance(scene_sample(uv));
 let n=luminance(scene_sample(uv-y));let s=luminance(scene_sample(uv+y));
 let w=luminance(scene_sample(uv-x));let e=luminance(scene_sample(uv+x));
 let hi=max(mid,max(max(n,s),max(w,e)));
 let lo=min(mid,min(min(n,s),min(w,e)));
 if hi-lo<max(0.032,hi*0.12){return base;}
 if frame.flags.w==1u{
    let nw=luminance(scene_sample(uv-x-y));let ne=luminance(scene_sample(uv+x-y));
    let sw=luminance(scene_sample(uv-x+y));let se=luminance(scene_sample(uv+x+y));
    let dir=vec2f(sw+se-nw-ne,nw+sw-ne-se);
    let reduce=max((nw+ne+sw+se)*0.03125,0.0078125);
    let step_uv=clamp(dir/(min(abs(dir.x),abs(dir.y))+reduce),vec2f(-8),vec2f(8))*px;
    let a=(scene_sample(uv-step_uv/6.0)+scene_sample(uv+step_uv/6.0))*0.5;
    let b=a*0.5+(scene_sample(uv-step_uv*0.5)+scene_sample(uv+step_uv*0.5))*0.25;
    let l=luminance(b);
    return mix(base,select(b,a,l<lo||l>hi),0.84);
 }
 // Morphological edge search. Integrate the area of the crossing edge analytically.
 let horizontal=max(abs(n-mid),abs(s-mid))>=max(abs(w-mid),abs(e-mid));
 let tangent=select(y,x,horizontal);
 let across=select(select(x,-x,abs(w-mid)>abs(e-mid)),select(y,-y,abs(n-mid)>abs(s-mid)),horizontal);
 let delta=luminance(scene_sample(uv+across))-mid;
 var area=0.0;
 for(var side=-1;side<=1;side+=2){
    for(var i=1;i<=12;i++){
      let q=uv+tangent*f32(i*side);
      let a=luminance(scene_sample(q))-mid;
      let b=luminance(scene_sample(q+across))-mid;
      if (b-a)*sign(delta)<abs(delta)*0.5{
        area+=saturate(a/delta)*0.5/f32(i);
        break;
      }
    }
 }
 return mix(base,scene_sample(uv+across),min(0.5,area));
}
fn composed(s:Screen)->vec3f{
    let p=pixel(vec2i(s.uv*frame.viewport.yz));
    let uv=(vec2f(p)+0.5)/frame.viewport.yz;
    let center=textureLoad(hdr,p,0);
    let z=z_at(p);
    let pos=view_pos(p,z);
    let normal=safe_unit(cross(dpdx(pos),dpdy(pos)));
    var c=center.rgb;
    let blades=center.a>0.1 && center.a<0.9;
    if textureLoad(depth,p,0)>=0.9999999{
        if frame.flags.y<2u{c=textureSampleLevel(sky,linear_sampler,uv,0).rgb;}
    }else if frame.flags.x==0u{
        // Sample nearby visible radiance over the receiver hemisphere.
        var occlusion=0.0;
        var bounce=vec3f(0);
        let radius=clamp(frame.viewport.z*0.19/select(z,frame.projection.z,frame.eye.w>0.0),4.0,42.0);
        if blades {
            // Small footprint reconstruction on subpixel blades and wind-blown tips.
            let delta=vec2f(0.51)/frame.viewport.yz;
            let filtered=textureSampleLevel(hdr,linear_sampler,uv+delta,0).rgb+
                         textureSampleLevel(hdr,linear_sampler,uv-delta,0).rgb;
            c=mix(c,filtered*0.5,0.37+0.5*smoothstep(2.0,25.0,z/frame.meadow.w));
        }
        if z<30.0 && !blades && (frame.effects.x>0.0 || frame.sunlight.w>0.0) {
            for(var i=0;i<8;i++){
                let q=pixel(p+vec2i(round(directions[i]*radius*select(0.31,1.0,i>=4))));
                let delta=view_pos(q,z_at(q))-pos;
                let weight=max(dot(normal,safe_unit(delta))-0.075,0.0)*max(0.0,1.0-dot(delta,delta)*2.0);
                occlusion+=weight;
                bounce+=min(textureLoad(hdr,q,0).rgb,vec3f(3.0))*weight;
            }
        }
        let range=1.0-smoothstep(12.0,30.0,z);
        c=c*(1.0-min(0.75,occlusion*0.23*frame.effects.x*range))+bounce*c*frame.sunlight.w*0.11*range;
    }
    if frame.flags.w==1u || frame.flags.w==2u {c=edge_filter(uv,c);}
    if frame.flags.x==0u || textureLoad(depth,p,0)>=0.9999999 {
        if frame.effects.y>0.0{
            // A separable tent on the quarter-size bloom texture. The former
            // sparse rings produced duplicate silhouettes around bright edges.
            var b=vec3f(0);
            let texel=1.0/vec2f(textureDimensions(glow));
            for(var y=-2;y<=2;y++){
                for(var x=-2;x<=2;x++){
                    let w=f32((3-abs(x))*(3-abs(y)));
                    b+=textureSampleLevel(glow,linear_sampler,uv+vec2f(f32(x),f32(y))*texel,0).rgb*w;
                }
            }
            c+=b*(frame.effects.y/81.0);
        }
        c=grade(c);
    }
    if (frame.flags.y&1u)!=0u && center.a>0.5 {
        for(var i=0;i<8;i++){
            let q=pixel(p+vec2i(round(directions[i]*3.0)));
            if textureLoad(hdr,q,0).a<0.5 && z_at(q)>=z-max(0.005,z*0.003) {c=vec3f(1.0,0.78,0.012);break;}
        }
    }
    return c;
}

@fragment fn compose_linear(s:Screen)->@location(0) vec4f{
    return vec4f(composed(s),1);
}

@fragment fn compose(s:Screen)->@location(0) vec4f{
    var c=composed(s);
    if frame.flags.z==0u {c=pow(c,vec3f(1.0/2.2));}
    return vec4f(c,1);
}
