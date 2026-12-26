// @surface
// @property Reflection 0.72
// @property Tint 0.72 0.91 1 1
fn material_surface(color:vec3f,v:Varyings,n:vec3f,eye:vec3f,t:f32)->vec3f {
    let rim=pow(1.0-clamp(abs(dot(n,eye)),0.0,1.0),5.0);
    let environment=sky_color(reflect(-eye,n));
    let amount=clamp(mat.uniforms[0].x,0.0,1.0);
    return mix(color*mat.uniforms[1].rgb,environment,amount*(0.24+0.76*rim));
}
