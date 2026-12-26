// @surface
// @property Reflection 0.72
// @property Tint 0.72 0.91 1 1
fn material_surface(color:vec3f,v:Varyings,n:vec3f,eye:vec3f,t:f32)->vec3f {
    let rim=pow(1.0-clamp(abs(dot(n,eye)),0.0,1.0),5.0);
    let environment=sky_color(reflect(-eye,n));
    let amount=clamp(mat.uniforms[0].x,0.0,1.0);
    let reflected=reflect(-eye,n);
    let glint=pow(max(0.0,dot(reflected,sun_dir())),420.0);
    let absorption=mix(vec3f(1),mat.uniforms[1].rgb,0.5+0.5*rim);
    return mix(color*absorption,environment,amount*(0.12+0.88*rim))+frame.sunlight.rgb*glint*0.7;
}
