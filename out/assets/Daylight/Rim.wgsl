fn shade(color: vec3f, world: vec3f, normal: vec3f, uv: vec2f, time: f32) -> vec3f {
    let v = normalize(frame.eye.xyz - world);
    let rim = pow(1.0 - saturate(dot(normal, v)), 3.0);
    return color + vec3f(0.16, 0.48, 0.73) * rim;
}
