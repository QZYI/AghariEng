@group(0) @binding(1) var sceneColor: texture_2d<f32>;
@group(0) @binding(2) var sceneDepth: texture_depth_2d;
@group(0) @binding(3) var sceneSampler: sampler;

fn screenSample(uv: vec2f) -> vec3f {
    return textureSampleLevel(sceneColor, sceneSampler, uv, 0).rgb;
}

fn screenLoad(pixel: vec2i) -> vec3f {
    let last = vec2i(textureDimensions(sceneColor)) - 1;
    return textureLoad(sceneColor, clamp(pixel, vec2i(0), last), 0).rgb;
}

@fragment fn apply_effect(s: Screen) -> @location(0) vec4f {
    var c = postProcess(s.uv, frame.viewport.yz, frame.viewport.w, frame.post);
    if frame.flags.z == 0u { c = pow(max(c, vec3f(0)), vec3f(1.0/2.2)); }
    return vec4f(c, 1);
}
