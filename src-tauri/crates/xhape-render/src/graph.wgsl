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

/// Where a picture of `size` pixels, fitted into the output with its shape kept, is read for `uv`.
fn fit_uv(uv: vec2f, size: vec2f) -> vec2f {
    let picture = size.x / max(size.y, 1.0);
    let scale = select(vec2f(p.b.w / picture, 1.0), vec2f(1.0, picture / p.b.w), picture > p.b.w);
    return (uv - vec2f(0.5)) * scale + vec2f(0.5);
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

// Nodes added with the second set. A choice input is a number: it is rounded and kept inside its
// options here. The blend functions (`blend.wgsl`) are shared with the layer blends.
const GRAPH_PI = 3.14159265359;
const GRAPH_DEG = 0.01745329252;

fn pick(value: f32, last: f32) -> u32 {
    return u32(clamp(round(value), 0.0, last));
}

fn safe_div(a: f32, b: f32) -> f32 {
    if abs(b) < 0.000001 { return 0.0; }
    return clamp(a / b, -1e6, 1e6);
}

fn remap(value: f32, in_min: f32, in_max: f32, out_min: f32, out_max: f32) -> f32 {
    let span = in_max - in_min;
    if abs(span) < 0.000001 { return out_min; }
    return clamp(out_min + (value - in_min) / span * (out_max - out_min), -1e6, 1e6);
}

fn smooth_between(edge0: f32, edge1: f32, value: f32) -> f32 {
    if abs(edge1 - edge0) < 0.000001 { return select(0.0, 1.0, value >= edge0); }
    let t = clamp((value - edge0) / (edge1 - edge0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn power(base: f32, exponent: f32) -> f32 {
    return clamp(sign(base) * pow(max(abs(base), 0.000001), exponent), -1e6, 1e6);
}

// Integer hash to 0..1.
fn hash2(cell: vec2i) -> f32 {
    var h = (bitcast<u32>(cell.x) * 1597334677u) ^ (bitcast<u32>(cell.y) * 3812015801u);
    h = (h ^ (h >> 16u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

fn hash2v(cell: vec2i) -> vec2f {
    return vec2f(hash2(cell), hash2(cell + vec2i(37, 17)));
}

// 0..1 over a cycle of `beats` beats; `phase` shifts it.
fn lfo(shape: f32, beats: f32, phase: f32) -> f32 {
    let t = fract(p.a.y / max(beats, 0.0001) + phase);
    switch pick(shape, 4.0) {
        case 1u: { return 1.0 - abs(2.0 * t - 1.0); }
        case 2u: { return t; }
        case 3u: { return 1.0 - t; }
        case 4u: { return select(0.0, 1.0, t < 0.5); }
        default: { return 0.5 - 0.5 * cos(GRAPH_TAU * t); }
    }
}

// A value that changes at each step of `beats` beats and holds in between.
fn random_steps(beats: f32, seed: f32) -> f32 {
    let index = floor(p.a.y / max(beats, 0.0001));
    return hash2(vec2i(i32(clamp(index, -1e9, 1e9)), i32(clamp(round(seed), -1e9, 1e9))));
}

// The noise lattice point of this pixel. The phase moves it round a circle, so every phase of
// 1 is the same picture, like the other patterns.
fn noise_point(uv: vec2f, density: f32, phase: f32) -> vec2f {
    let a = GRAPH_TAU * fract(phase);
    return pattern_coords(uv) * pattern_density(density) + 1.7 * vec2f(cos(a), sin(a));
}

fn value_noise(x: vec2f) -> f32 {
    let cell = floor(x);
    let f = fract(x);
    let u = f * f * (3.0 - 2.0 * f);
    let c = vec2i(cell);
    return mix(
        mix(hash2(c), hash2(c + vec2i(1, 0)), u.x),
        mix(hash2(c + vec2i(0, 1)), hash2(c + vec2i(1, 1)), u.x),
        u.y,
    );
}

fn noise_mask(uv: vec2f, density: f32, phase: f32) -> f32 {
    return value_noise(noise_point(uv, density, phase));
}

fn mod289_2(x: vec2f) -> vec2f { return x - floor(x * (1.0 / 289.0)) * 289.0; }
fn mod289_3(x: vec3f) -> vec3f { return x - floor(x * (1.0 / 289.0)) * 289.0; }
fn permute3(x: vec3f) -> vec3f { return mod289_3(((x * 34.0) + 10.0) * x); }

// 2D simplex noise (Ashima Arts, MIT), -1..1.
fn simplex_2d(v: vec2f) -> f32 {
    let c = vec4f(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
    var i = floor(v + dot(v, c.yy));
    let x0 = v - i + dot(i, c.xx);
    let i1 = select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), x0.x > x0.y);
    var x12 = x0.xyxy + c.xxzz;
    x12 = vec4f(x12.xy - i1, x12.zw);
    i = mod289_2(i);
    let q = permute3(permute3(i.y + vec3f(0.0, i1.y, 1.0)) + i.x + vec3f(0.0, i1.x, 1.0));
    var m = max(vec3f(0.5) - vec3f(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), vec3f(0.0));
    m = m * m;
    m = m * m;
    let x = 2.0 * fract(q * c.www) - 1.0;
    let h = abs(x) - 0.5;
    let a0 = x - floor(x + 0.5);
    m = m * (1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h));
    let g = vec3f(a0.x * x0.x + h.x * x0.y, a0.y * x12.x + h.y * x12.y, a0.z * x12.z + h.z * x12.w);
    return 130.0 * dot(m, g);
}

fn simplex_mask(uv: vec2f, density: f32, phase: f32) -> f32 {
    return clamp(0.5 + 0.5 * simplex_2d(noise_point(uv, density, phase)), 0.0, 1.0);
}

// Layers of value noise, each twice as fine and half as strong; the sum is stretched, as it
// otherwise crowds round the middle.
fn fbm_mask(uv: vec2f, density: f32, phase: f32, octaves: f32) -> f32 {
    var q = noise_point(uv, density, phase);
    let count = i32(clamp(round(octaves), 1.0, 6.0));
    var sum = 0.0;
    var weight = 0.5;
    var total = 0.0;
    for (var o = 0; o < count; o++) {
        sum += weight * value_noise(q);
        total += weight;
        weight *= 0.5;
        q = q * 2.0 + vec2f(5.2, 1.3);
    }
    return clamp((sum / total - 0.5) * 1.7 + 0.5, 0.0, 1.0);
}

// Cells round moving points: `edges` 0 is the distance to the nearest point, 1 the borders
// between cells.
fn voronoi_mask(uv: vec2f, density: f32, phase: f32, edges: f32) -> f32 {
    let x = pattern_coords(uv) * pattern_density(density);
    let base = vec2i(floor(x));
    let spin = GRAPH_TAU * fract(phase);
    var first = 8.0;
    var second = 8.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let cell = base + vec2i(i, j);
            let seed = hash2v(cell);
            let point = vec2f(cell) + 0.5 + 0.5 * sin(spin + GRAPH_TAU * seed);
            let d = length(x - point);
            if d < first {
                second = first;
                first = d;
            } else if d < second {
                second = d;
            }
        }
    }
    let border = 1.0 - smoothstep(0.0, 0.12, second - first);
    return mix(clamp(first, 0.0, 1.0), border, clamp(edges, 0.0, 1.0));
}

// The colour nodes work on the straight colour; `c` and the result are premultiplied.
fn straight(c: vec4f) -> vec3f {
    return select(vec3f(0.0), c.rgb / c.a, c.a > 0.00001);
}

fn premultiplied(rgb: vec3f, alpha: f32) -> vec4f {
    return vec4f(clamp(rgb, vec3f(0.0), vec3f(1.0)) * alpha, alpha);
}

fn rgb_to_hsv(c: vec3f) -> vec3f {
    let k = vec4f(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0);
    let q = mix(vec4f(c.bg, k.wz), vec4f(c.gb, k.xy), step(c.b, c.g));
    let r = mix(vec4f(q.xyw, c.r), vec4f(c.r, q.yzx), step(q.x, c.r));
    let d = r.x - min(r.w, r.y);
    return vec3f(abs(r.z + (r.w - r.y) / (6.0 * d + 0.0000000001)), d / (r.x + 0.0000000001), r.x);
}

fn hsv_to_rgb(c: vec3f) -> vec3f {
    let k = vec4f(1.0, 2.0 / 3.0, 1.0 / 3.0, 3.0);
    let q = abs(fract(c.xxx + k.xyz) * 6.0 - k.www);
    return c.z * mix(k.xxx, clamp(q - k.xxx, vec3f(0.0), vec3f(1.0)), c.y);
}

fn adjust_hsv(c: vec4f, degrees: f32, saturation: f32, value: f32) -> vec4f {
    var hsv = rgb_to_hsv(straight(c));
    hsv = vec3f(fract(hsv.x + degrees / 360.0), clamp(hsv.y * saturation, 0.0, 1.0), max(hsv.z * value, 0.0));
    return premultiplied(hsv_to_rgb(hsv), c.a);
}

fn adjust_levels(c: vec4f, black: f32, white: f32, gamma: f32) -> vec4f {
    let v = clamp((straight(c) - black) / max(white - black, 0.0001), vec3f(0.0), vec3f(1.0));
    return premultiplied(pow(v, vec3f(1.0 / max(gamma, 0.01))), c.a);
}

fn adjust_brightness(c: vec4f, brightness: f32, contrast: f32) -> vec4f {
    return premultiplied((straight(c) - 0.5) * contrast + 0.5 + brightness, c.a);
}

fn invert_colour(c: vec4f, amount: f32) -> vec4f {
    let rgb = straight(c);
    return premultiplied(mix(rgb, vec3f(1.0) - rgb, clamp(amount, 0.0, 1.0)), c.a);
}

// The luma the layer keys read: of the encoded colour, so mid grey is 0.5.
fn encoded_luma(c: vec4f) -> f32 {
    return lum(to_gamma(straight(c)));
}

fn luma_ramp(c: vec4f, level: f32, softness: f32) -> f32 {
    let soft = max(softness, 0.0001);
    return smoothstep(level - soft, level + soft, encoded_luma(c));
}

fn threshold_image(c: vec4f, level: f32, softness: f32) -> vec4f {
    return premultiplied(vec3f(luma_ramp(c, level, softness)), c.a);
}

fn luma_key(c: vec4f, level: f32, softness: f32, invert: f32) -> vec4f {
    let keep = luma_ramp(c, level, softness);
    return c * select(keep, 1.0 - keep, invert >= 0.5);
}

// The distance of the two colours' chroma (their blue and red difference from luma), so a
// shadow on the key colour is still keyed.
fn chroma_key(c: vec4f, key: vec3f, tolerance: f32, softness: f32) -> vec4f {
    let rgb = straight(c);
    let a = vec2f(rgb.b - lum(rgb), rgb.r - lum(rgb));
    let b = vec2f(key.b - lum(key), key.r - lum(key));
    let d = length(a - b);
    return c * smoothstep(tolerance, tolerance + max(softness, 0.0001), d);
}

fn gradient_map(c: vec4f, a: vec4f, b: vec4f) -> vec4f {
    return mix(a, b, clamp(encoded_luma(c), 0.0, 1.0)) * c.a;
}

// A top image over a base, by one of the layer blends, in the encoded values the layers blend in.
fn blend_images(top: vec4f, base: vec4f, mode: f32, amount: f32) -> vec4f {
    let c = top.a * clamp(amount, 0.0, 1.0);
    let b = to_gamma(straight(base));
    let s = to_gamma(straight(top));
    let made = blend_mode(pick(mode, 20.0), b, s);
    let cover = c + base.a * (1.0 - c);
    let light = (1.0 - c) * base.a * b + c * ((1.0 - base.a) * s + base.a * made);
    return premultiplied(from_gamma(light / max(cover, 0.000001)), cover);
}

fn polar_uv(uv: vec2f, rotation: f32) -> vec2f {
    let xy = pattern_coords(uv);
    let turn = atan2(xy.y, xy.x + 0.000001) / GRAPH_TAU + rotation / 360.0;
    return vec2f(fract(turn), min(length(xy) * 2.0, 1.0));
}

fn mirror_uv(uv: vec2f, axis: f32) -> vec2f {
    let folded = vec2f(0.5) - abs(uv - vec2f(0.5));
    switch pick(axis, 2.0) {
        case 1u: { return vec2f(uv.x, folded.y); }
        case 2u: { return folded; }
        default: { return vec2f(folded.x, uv.y); }
    }
}

fn kaleidoscope_uv(uv: vec2f, segments: f32, rotation: f32) -> vec2f {
    let aspect = vec2f(p.b.w, 1.0);
    let xy = (uv - vec2f(0.5)) * aspect;
    let wedge = GRAPH_TAU / clamp(round(segments), 2.0, 32.0);
    let angle = atan2(xy.y, xy.x + 0.000001) - rotation * GRAPH_DEG;
    let folded = abs(angle - wedge * floor(angle / wedge) - 0.5 * wedge);
    return length(xy) * vec2f(cos(folded), sin(folded)) / aspect + vec2f(0.5);
}

fn tile_uv(uv: vec2f, columns: f32, rows: f32, offset: vec2f, mirror: f32) -> vec2f {
    let count = clamp(round(vec2f(columns, rows)), vec2f(1.0), vec2f(32.0));
    let t = uv * count + offset;
    let cell = floor(t);
    let odd = (cell - 2.0 * floor(cell * 0.5)) > vec2f(0.5);
    let f = fract(t);
    return select(f, select(f, 1.0 - f, odd), mirror >= 0.5);
}

// The map's luma moves the picture along `angle`: none at mid grey, `amount` at white (and away
// at black).
fn displace_uv(map: vec4f, amount: f32, angle: f32) -> vec2f {
    let level = select(0.5, encoded_luma(map), map.a > 0.00001);
    let radians = angle * GRAPH_DEG;
    return vec2f(cos(radians), sin(radians)) * (level - 0.5) * 2.0 * amount;
}

// Shapes: the distance to the edge, in height units, negative inside; `coverage` softens it.
fn shape_coords(uv: vec2f) -> vec2f {
    return (uv - vec2f(0.5)) * vec2f(p.b.w, 1.0);
}

// Clockwise from straight up.
fn shape_angle(q: vec2f, rotation: f32) -> f32 {
    return atan2(q.x, -q.y) - rotation * GRAPH_DEG;
}

fn polygon_distance(uv: vec2f, sides: f32, radius: f32, rotation: f32) -> f32 {
    let q = shape_coords(uv);
    let wedge = GRAPH_TAU / clamp(round(sides), 3.0, 32.0);
    let offset = (fract(shape_angle(q, rotation) / wedge) - 0.5) * wedge;
    return length(q) * cos(offset) - abs(radius) * cos(0.5 * wedge);
}

fn star_distance(uv: vec2f, points: f32, outer: f32, inner: f32, rotation: f32) -> f32 {
    let q = shape_coords(uv);
    let half_wedge = GRAPH_PI / clamp(round(points), 3.0, 32.0);
    let angle = shape_angle(q, rotation) + half_wedge;
    let folded = abs(angle - 2.0 * half_wedge * floor(angle / (2.0 * half_wedge)) - half_wedge);
    let at = length(q) * vec2f(cos(folded), sin(folded));
    let tip = vec2f(abs(outer), 0.0);
    let dip = abs(inner) * vec2f(cos(half_wedge), sin(half_wedge));
    let edge = dip - tip;
    let w = at - tip;
    let d = length(w - edge * clamp(dot(w, edge) / max(dot(edge, edge), 0.000001), 0.0, 1.0));
    return select(d, -d, edge.x * w.y - edge.y * w.x > 0.0);
}

fn ring_distance(uv: vec2f, radius: f32, width: f32) -> f32 {
    return abs(length(shape_coords(uv)) - abs(radius)) - 0.5 * abs(width);
}

fn box_distance(q: vec2f, half_size: vec2f, radius: f32) -> f32 {
    let d = abs(q) - half_size + vec2f(radius);
    return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - radius;
}

fn rounded_rect_distance(uv: vec2f, width: f32, height: f32, radius: f32) -> f32 {
    let half_size = 0.5 * abs(vec2f(width, height));
    return box_distance(shape_coords(uv), half_size, min(abs(radius), min(half_size.x, half_size.y)));
}

fn line_distance(uv: vec2f, angle: f32, thickness: f32, span: f32) -> f32 {
    let radians = -angle * GRAPH_DEG;
    let c = cos(radians);
    let s = sin(radians);
    let q = shape_coords(uv);
    return box_distance(vec2f(c * q.x - s * q.y, s * q.x + c * q.y), 0.5 * abs(vec2f(span, thickness)), 0.0);
}

// The picture's size in pixels, from its aspect ratio and the height, which `p.c.x` is the reciprocal of.
fn graph_size() -> vec2f {
    let height = 1.0 / max(p.c.x, 0.000001);
    return vec2f(p.b.w * height, height);
}
