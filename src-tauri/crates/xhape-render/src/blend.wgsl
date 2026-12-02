// Light to the sRGB-encoded values Resolume blends, and back (the exact transfer, as an sRGB
// texture's own).
fn to_gamma(v: vec3f) -> vec3f {
    let c = clamp(v, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}

fn from_gamma(v: vec3f) -> vec3f {
    let c = clamp(v, vec3f(0.0), vec3f(1.0));
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

// The W3C Compositing and Blending formulas, per channel, of the light below `b` and the
// picture's `s`.
fn hard_light(b: vec3f, s: vec3f) -> vec3f {
    return select(1.0 - 2.0 * (1.0 - b) * (1.0 - s), 2.0 * b * s, s <= vec3f(0.5));
}

fn soft_light(b: vec3f, s: vec3f) -> vec3f {
    let d = select(sqrt(b), ((16.0 * b - 12.0) * b + 4.0) * b, b <= vec3f(0.25));
    return select(b + (2.0 * s - 1.0) * (d - b), b - (1.0 - 2.0 * s) * b * (1.0 - b), s <= vec3f(0.5));
}

fn dodge(b: vec3f, s: vec3f) -> vec3f {
    let q = min(vec3f(1.0), b / max(1.0 - s, vec3f(0.00001)));
    return select(select(q, vec3f(1.0), s >= vec3f(1.0)), vec3f(0.0), b <= vec3f(0.0));
}

fn burn(b: vec3f, s: vec3f) -> vec3f {
    let q = 1.0 - min(vec3f(1.0), (1.0 - b) / max(s, vec3f(0.00001)));
    return select(select(q, vec3f(0.0), s <= vec3f(0.0)), vec3f(1.0), b >= vec3f(1.0));
}

fn lum(c: vec3f) -> f32 {
    return dot(c, vec3f(0.3, 0.59, 0.11));
}

fn clip_colour(c: vec3f) -> vec3f {
    let l = lum(c);
    let n = min(c.r, min(c.g, c.b));
    let x = max(c.r, max(c.g, c.b));
    var out = c;
    if n < 0.0 {
        out = l + (out - l) * l / (l - n);
    }
    if x > 1.0 {
        out = l + (out - l) * (1.0 - l) / (x - l);
    }
    return out;
}

fn set_lum(c: vec3f, l: f32) -> vec3f {
    return clip_colour(c + (l - lum(c)));
}

fn sat(c: vec3f) -> f32 {
    return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
}

fn set_sat(c: vec3f, s: f32) -> vec3f {
    let n = min(c.r, min(c.g, c.b));
    let x = max(c.r, max(c.g, c.b));
    if x <= n {
        return vec3f(0.0);
    }
    return (c - n) * s / (x - n);
}

// What blend `mode` (its place in `Blend::ALL`, see `Blend::shading`; 0 is the picture itself) makes of the light below `b`
// and the picture's `s`.
fn blend_mode(mode: u32, b: vec3f, s: vec3f) -> vec3f {
    switch mode {
        case 1u: { return min(b + s, vec3f(1.0)); }
        case 2u: { return max(b - s, vec3f(0.0)); }
        case 3u: { return b * s; }
        case 4u: { return b + s - b * s; }
        case 5u: { return max(b, s); }
        case 6u: { return min(b, s); }
        case 7u: { return abs(b - s); }
        case 8u: { return b + s - 2.0 * b * s; }
        case 9u: { return hard_light(s, b); }
        case 10u: { return soft_light(b, s); }
        case 11u: { return hard_light(b, s); }
        case 12u: { return dodge(b, s); }
        case 13u: { return burn(b, s); }
        case 14u: { return clamp(b + 2.0 * s - 1.0, vec3f(0.0), vec3f(1.0)); }
        case 15u: {
            let lo = burn(b, 2.0 * s);
            let hi = dodge(b, 2.0 * s - 1.0);
            return select(hi, lo, s <= vec3f(0.5));
        }
        case 16u: {
            let lo = min(b, 2.0 * s);
            let hi = max(b, 2.0 * s - 1.0);
            return select(hi, lo, s <= vec3f(0.5));
        }
        case 17u: { return set_lum(set_sat(s, sat(b)), lum(b)); }
        case 18u: { return set_lum(set_sat(b, sat(s)), lum(b)); }
        case 19u: { return set_lum(s, lum(b)); }
        case 20u: { return set_lum(b, lum(s)); }
        case 25u: { return 1.0 - abs(b - s); }
        case 26u: { return b * lum(s); }
        default: { return s; }
    }
}
