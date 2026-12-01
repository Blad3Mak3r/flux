// Semi-planar 4:2:0 (NV12, P010) to RGB, drawn into a picture's texture the size of the picture, so
// every other pass reads it like any RGBA picture. The picture's texture is sRGB: the conversion
// gives the encoded values, so they are turned to light here for the texture to encode them back, and
// the bytes are the ones the CPU conversion (`xhape_core::yuv420_to_rgba`) gives.

struct Params {
    // Factors of the matrix: red from Cr, green from Cb, green from Cr, blue from Cb.
    factors: vec4f,
    // What a sample of 1.0 is in the picture's units, the luma offset and span, the chroma centre.
    levels: vec4f,
    // The chroma span.
    chroma: vec4f,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var luma: texture_2d<f32>;
@group(0) @binding(2) var chroma: texture_2d<f32>;
@group(0) @binding(3) var chroma_sampler: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    // One triangle that covers the target.
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let at = vec2i(pos.xy);
    let y = (textureLoad(luma, at, 0).r * params.levels.x - params.levels.y) / params.levels.z;
    // Chroma is sited on the even luma columns and between two luma rows (MPEG-2), and read with
    // bilinear weights; `xhape_core::yuv420_to_rgba` does the same.
    let site = vec2f(f32(at.x) * 0.5, (f32(at.y) - 0.5) * 0.5) + 0.5;
    let uv = site / vec2f(textureDimensions(chroma));
    let c = (textureSampleLevel(chroma, chroma_sampler, uv, 0.0).rg * params.levels.x - params.levels.w)
        / params.chroma.x;
    let rgb = vec3f(
        y + params.factors.x * c.y,
        y - params.factors.y * c.x - params.factors.z * c.y,
        y + params.factors.w * c.x,
    );
    let v = clamp(rgb, vec3f(0.0), vec3f(1.0));
    let light = select(pow((v + 0.055) / 1.055, vec3f(2.4)), v / 12.92, v <= vec3f(0.04045));
    return vec4f(light, 1.0);
}
