@group(0) @binding(0) var source_depth:texture_depth_multisampled_2d;
@vertex fn fullscreen(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
    return vec4f(vec2f(f32((i<<1u)&2u),f32(i&2u))*2.0-1.0,0,1);
}
@fragment fn resolve_depth(@builtin(position) pos:vec4f)->@builtin(frag_depth) f32{
    let p=vec2i(pos.xy);
    return min(min(textureLoad(source_depth,p,0),textureLoad(source_depth,p,1)),
               min(textureLoad(source_depth,p,2),textureLoad(source_depth,p,3)));
}
