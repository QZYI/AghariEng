@group(0) @binding(0) var src:texture_2d<f32>;
@group(0) @binding(1) var linear:sampler;
@fragment fn downsample(s:Screen)->@location(0) vec4f {
    return textureSampleLevel(src,linear,s.uv,0.0);
}
