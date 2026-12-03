@group(0) @binding(0) var dry: texture_2d<f32>;
@group(0) @binding(1) var wet: texture_2d<f32>;
@group(0) @binding(2) var<uniform> amount: f32;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = vec2i(pos.xy);
    let a = textureLoad(dry, p, 0);
    let b = textureLoad(wet, p, 0);
    let alpha = mix(a.a, b.a, amount);
    if alpha == 0.0 { return vec4f(0.0); }
    return vec4f(mix(a.rgb * a.a, b.rgb * b.a, amount) / alpha, alpha);
}
