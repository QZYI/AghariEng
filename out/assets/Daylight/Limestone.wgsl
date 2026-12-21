// World-space brush marks blend across UV seams and neighboring outcrops.
fn shade(color:vec3f, world:vec3f, normal:vec3f, uv:vec2f, time:f32)->vec3f{
    let p=world*vec3f(1.0,1.3,1.0);
    let rock=noise(p*1.9);
    let wash=noise(p*4.4+rock*0.83);
    let stroke=noise(p*vec3f(13,28,12)+wash*0.61);
    let grain=rock*0.48+wash*0.31+stroke*0.21;
    let layer=world.y+0.12*world.x+0.08*world.z+0.2*grain;
    let seam=abs(fract(layer*2.7)-0.5);
    let cracks=(1.0-smoothstep(0.0,0.038,seam))*smoothstep(0.47,0.67,wash)*(1.0-abs(normal.y));
    let warm=mix(vec3f(0.63,0.77,0.93),vec3f(1.46,1.25,0.95),smoothstep(0.24,0.78,grain));
    let moss=smoothstep(0.62,0.74,grain+normal.y*0.105+0.07*stroke);
    let pigment=mix(warm,vec3f(0.61,0.86,0.37),moss*0.82);
    let facets=0.76+floor(grain*6.0)*0.084;
    return color*pigment*facets*(1.0-0.42*cracks);
}
