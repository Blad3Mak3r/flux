struct Params {
    a: vec4f,
    b: vec4f,
    c: vec4f,
    d: vec4f,
};

@group(0) @binding(0) var composition: texture_2d<f32>;
@group(0) @binding(1) var top_layer: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;
@group(0) @binding(3) var<uniform> p: Params;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
};

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y, 0.0, 1.0), uv);
}

fn empty_image(uv: vec2f) -> vec4f {
    return vec4f(0.0);
}

fn inside(uv: vec2f) -> bool {
    return all(uv >= vec2f(0.0)) && all(uv <= vec2f(1.0));
}

fn scene(uv: vec2f) -> vec4f {
    if !inside(uv) { return vec4f(0.0); }
    let sample = textureSampleLevel(composition, linear_sampler, uv, 0.0);
    return vec4f(sample.rgb * sample.a, sample.a);
}

fn layer_image(uv: vec2f) -> vec4f {
    if !inside(uv) { return vec4f(0.0); }
    let sample = textureSampleLevel(top_layer, linear_sampler, uv, 0.0);
    return vec4f(sample.rgb * sample.a, sample.a);
}

fn coverage(distance: f32) -> f32 {
    let edge = p.c.x;
    return 1.0 - smoothstep(-edge, edge, distance);
}

fn over_image(top: vec4f, bottom: vec4f) -> vec4f {
    return top + bottom * (1.0 - top.a);
}

fn inverse_transform(uv: vec2f, shift: vec2f, scale: f32, angle: f32) -> vec2f {
    let aspect = vec2f(p.b.w, 1.0);
    let xy = (uv - vec2f(0.5) - shift) * aspect / max(abs(scale), 0.0001);
    let radians = -angle * 0.01745329252;
    let c = cos(radians);
    let s = sin(radians);
    return vec2f(c * xy.x - s * xy.y, s * xy.x + c * xy.y) / aspect + vec2f(0.5);
}

fn gradient(uv: vec2f, angle: f32, offset: f32) -> f32 {
    let radians = angle * 0.01745329252;
    let axis = vec2f(cos(radians), sin(radians)) * vec2f(p.b.w, 1.0);
    let at = dot(uv - vec2f(0.5), axis) / max(abs(axis.x) + abs(axis.y), 0.0001);
    return clamp(0.5 + at + offset, 0.0, 1.0);
}
