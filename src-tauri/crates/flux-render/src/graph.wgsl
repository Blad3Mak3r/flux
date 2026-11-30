struct Params {
    a: vec4f,
    b: vec4f,
    c: vec4f,
    d: vec4f,
    controls: array<vec4f, 24>,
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

const GRAPH_TAU = 6.283185307;

fn pattern_coords(uv: vec2f) -> vec2f {
    return (uv - vec2f(0.5)) * vec2f(p.b.w, 1.0);
}

fn pattern_density(density: f32) -> f32 {
    return clamp(abs(density), 0.5, 24.0);
}

fn rings(uv: vec2f, density: f32, phase: f32) -> f32 {
    let r = length(pattern_coords(uv));
    let band = cos(GRAPH_TAU * (r * pattern_density(density) - fract(phase)));
    return smoothstep(0.50, 0.88, band);
}

fn checkerboard(uv: vec2f, density: f32, phase: f32) -> f32 {
    let xy = pattern_coords(uv) * pattern_density(density) + vec2f(fract(phase), 0.0);
    let wave = cos(GRAPH_TAU * xy);
    return smoothstep(-0.16, 0.16, wave.x * wave.y);
}

fn waves(uv: vec2f, density: f32, phase: f32, amplitude: f32) -> f32 {
    let xy = pattern_coords(uv);
    let angle = GRAPH_TAU * fract(phase);
    let bend = clamp(amplitude, -1.0, 1.0)
        * (sin(GRAPH_TAU * xy.x + angle) + 0.35 * cos(2.0 * GRAPH_TAU * xy.x - angle));
    let band = cos(GRAPH_TAU * (xy.y + bend) * pattern_density(density));
    return smoothstep(0.68, 0.97, band);
}

fn spiral(uv: vec2f, density: f32, phase: f32) -> f32 {
    let xy = pattern_coords(uv);
    let r = length(xy);
    let angle = atan2(xy.y, xy.x + 0.000001);
    let spoke = cos(3.0 * angle + GRAPH_TAU * (r * pattern_density(density) - fract(phase)));
    return smoothstep(-0.25, 0.85, spoke) * smoothstep(0.0, 0.06, r);
}

fn tunnel(uv: vec2f, density: f32, phase: f32) -> f32 {
    let xy = pattern_coords(uv);
    let r = length(xy);
    let angle = atan2(xy.y, xy.x + 0.000001);
    let depth = log2(max(r, 0.035)) * pattern_density(density) - fract(phase);
    let band = smoothstep(0.42, 0.94, cos(GRAPH_TAU * depth));
    let seam = smoothstep(0.78, 0.98, cos(8.0 * angle));
    return max(band, 0.46 * seam) * smoothstep(0.035, 0.22, r);
}
