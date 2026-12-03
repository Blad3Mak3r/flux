use std::f32::consts::TAU;
use std::sync::LazyLock;

use super::{Control, Edge, ExposedInput, Node, NodeKind, Patch, PatchKind};

pub fn generator_presets() -> &'static [Patch] {
    static PRESETS: LazyLock<[Patch; 15]> = LazyLock::new(|| {
        [
            line_weave(),
            chromatic_drift(),
            radial_rings(),
            tilted_checkerboard(),
            line_landscape(),
            crossing_waves(),
            spiral_bloom(),
            pulse_tunnel(),
            geometric_tiles(),
            noise_field(),
            voronoi_cells(),
            kaleido_bloom(),
            glow_rings(),
            feedback_tunnel(),
            shader_plasma(),
        ]
    });
    &*PRESETS
}

fn node(id: &str, kind: NodeKind, x: f32, y: f32, values: &[(&str, f32)]) -> Node {
    Node {
        id: id.into(),
        kind,
        x,
        y,
        values: values
            .iter()
            .map(|&(key, value)| (key.into(), value))
            .collect(),
        code: None,
        media: None,
    }
}

fn edge(from: &str, to: &str, input: &str) -> Edge {
    Edge {
        from: from.into(),
        to: to.into(),
        input: input.into(),
    }
}

fn color(id: &str, y: f32, [red, green, blue]: [f32; 3]) -> Node {
    node(
        id,
        NodeKind::Color,
        48.0,
        y,
        &[("red", red), ("green", green), ("blue", blue)],
    )
}

fn cycling(
    id: &str,
    name: &str,
    duration: f32,
    mut nodes: Vec<Node>,
    mut edges: Vec<Edge>,
) -> Patch {
    nodes.extend([
        node("time", NodeKind::Time, 48.0, 48.0, &[]),
        node(
            "cycle",
            NodeKind::Multiply,
            256.0,
            48.0,
            &[("b", 1.0 / duration)],
        ),
    ]);
    edges.push(edge("time", "cycle", "a"));
    Patch {
        id: id.into(),
        name: name.into(),
        kind: PatchKind::Generator,
        duration,
        nodes,
        edges,
        output: "output".into(),
        comments: Vec::new(),
        groups: Vec::new(),
        exposed: Vec::new(),
    }
}

fn radial_rings() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/radial-rings",
        "Radial Rings",
        8.0,
        vec![
            color("ink", 250.0, [0.024, 0.009, 0.065]),
            color("gold", 445.0, [1.0, 0.49, 0.094]),
            color("rose", 640.0, [0.94, 0.13, 0.54]),
            node("light", Gradient, 256.0, 440.0, &[("angle", 35.0)]),
            node("output", Rings, 464.0, 250.0, &[("density", 11.0)]),
        ],
        vec![
            edge("gold", "light", "a"),
            edge("rose", "light", "b"),
            edge("ink", "output", "a"),
            edge("light", "output", "b"),
            edge("cycle", "output", "phase"),
        ],
    )
}

fn tilted_checkerboard() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/tilted-checkerboard",
        "Tilted Checkerboard",
        12.0,
        vec![
            color("claret", 250.0, [0.28, 0.04, 0.13]),
            color("peach", 445.0, [1.0, 0.68, 0.40]),
            node("checks", Checkerboard, 464.0, 250.0, &[("density", 5.0)]),
            node(
                "output",
                Transform,
                672.0,
                250.0,
                &[("rotation", -19.0), ("scale", 1.65)],
            ),
        ],
        vec![
            edge("claret", "checks", "a"),
            edge("peach", "checks", "b"),
            edge("cycle", "checks", "phase"),
            edge("checks", "output", "image"),
        ],
    )
}

fn line_landscape() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/line-landscape",
        "Line Landscape",
        20.0,
        vec![
            color("sky", 250.0, [0.014, 0.044, 0.12]),
            color("horizon", 445.0, [0.22, 0.079, 0.28]),
            color("ridge", 640.0, [0.23, 0.81, 0.76]),
            node("clear", Color, 48.0, 835.0, &[("alpha", 0.0)]),
            node("dusk", Gradient, 256.0, 250.0, &[("angle", 90.0)]),
            node("mist", Gradient, 256.0, 570.0, &[("angle", 90.0)]),
            node(
                "waves",
                Waves,
                464.0,
                250.0,
                &[("density", 8.0), ("amplitude", 0.105)],
            ),
            node("lines", Transform, 672.0, 250.0, &[("y", 0.48)]),
            node("output", Over, 880.0, 250.0, &[]),
        ],
        vec![
            edge("sky", "dusk", "a"),
            edge("horizon", "dusk", "b"),
            edge("clear", "mist", "a"),
            edge("ridge", "mist", "b"),
            edge("clear", "waves", "a"),
            edge("mist", "waves", "b"),
            edge("cycle", "waves", "phase"),
            edge("waves", "lines", "image"),
            edge("lines", "output", "a"),
            edge("dusk", "output", "b"),
        ],
    )
}

fn crossing_waves() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/crossing-waves",
        "Crossing Waves",
        10.0,
        vec![
            color("indigo", 250.0, [0.06, 0.034, 0.26]),
            color("ice", 445.0, [0.42, 0.91, 1.0]),
            color("violet", 640.0, [0.76, 0.53, 0.99]),
            node("clear", Color, 48.0, 835.0, &[("alpha", 0.0)]),
            node("reverse", Multiply, 464.0, 48.0, &[("b", -1.0)]),
            node(
                "blue",
                Waves,
                464.0,
                250.0,
                &[("density", 10.0), ("amplitude", 0.17)],
            ),
            node(
                "purple",
                Waves,
                672.0,
                490.0,
                &[("density", 12.0), ("amplitude", 0.11)],
            ),
            node(
                "diagonal",
                Transform,
                880.0,
                490.0,
                &[("rotation", 32.0), ("scale", 2.0)],
            ),
            node("output", Over, 1088.0, 250.0, &[]),
        ],
        vec![
            edge("indigo", "blue", "a"),
            edge("ice", "blue", "b"),
            edge("cycle", "blue", "phase"),
            edge("cycle", "reverse", "a"),
            edge("reverse", "purple", "phase"),
            edge("clear", "purple", "a"),
            edge("violet", "purple", "b"),
            edge("purple", "diagonal", "image"),
            edge("diagonal", "output", "a"),
            edge("blue", "output", "b"),
        ],
    )
}

fn spiral_bloom() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/spiral-bloom",
        "Spiral Bloom",
        14.0,
        vec![
            color("shadow", 250.0, [0.105, 0.015, 0.15]),
            color("pink", 445.0, [0.95, 0.14, 0.48]),
            color("lavender", 640.0, [0.66, 0.55, 1.0]),
            node("petals", Gradient, 256.0, 440.0, &[("angle", 70.0)]),
            node("output", Spiral, 464.0, 250.0, &[("density", 2.4)]),
        ],
        vec![
            edge("pink", "petals", "a"),
            edge("lavender", "petals", "b"),
            edge("petals", "output", "b"),
            edge("shadow", "output", "a"),
            edge("cycle", "output", "phase"),
        ],
    )
}

fn pulse_tunnel() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/pulse-tunnel",
        "Pulse Tunnel",
        9.0,
        vec![
            color("deep", 250.0, [0.008, 0.038, 0.032]),
            color("jade", 445.0, [0.015, 0.54, 0.40]),
            color("acid", 640.0, [0.62, 0.94, 0.22]),
            node("light", Gradient, 256.0, 440.0, &[("angle", -52.0)]),
            node("output", Tunnel, 464.0, 250.0, &[("density", 3.25)]),
        ],
        vec![
            edge("jade", "light", "a"),
            edge("acid", "light", "b"),
            edge("light", "output", "b"),
            edge("deep", "output", "a"),
            edge("cycle", "output", "phase"),
        ],
    )
}

fn geometric_tiles() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/geometric-tiles",
        "Geometric Tiles",
        16.0,
        vec![
            color("charcoal", 250.0, [0.034, 0.041, 0.054]),
            color("amber", 445.0, [0.94, 0.46, 0.17]),
            color("mint", 640.0, [0.44, 0.92, 0.68]),
            node("turn", Multiply, 464.0, 48.0, &[("b", 360.0)]),
            node(
                "square",
                Rectangle,
                256.0,
                430.0,
                &[("width", 0.31), ("height", 0.54)],
            ),
            node("spin", Transform, 672.0, 350.0, &[]),
            node("dot", Circle, 256.0, 650.0, &[("radius", 0.13)]),
            node("stamp", Over, 880.0, 350.0, &[]),
            node(
                "tiles",
                Instances,
                1088.0,
                350.0,
                &[("columns", 7.0), ("rows", 5.0)],
            ),
            node("output", Over, 1296.0, 350.0, &[]),
        ],
        vec![
            edge("cycle", "turn", "a"),
            edge("turn", "spin", "rotation"),
            edge("amber", "square", "image"),
            edge("square", "spin", "image"),
            edge("mint", "dot", "image"),
            edge("dot", "stamp", "a"),
            edge("spin", "stamp", "b"),
            edge("stamp", "tiles", "image"),
            edge("tiles", "output", "a"),
            edge("charcoal", "output", "b"),
        ],
    )
}

fn noise_field() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/noise-field",
        "Noise Field",
        20.0,
        vec![
            color("navy", 250.0, [0.013, 0.014, 0.12]),
            color("teal", 445.0, [0.012, 0.41, 0.38]),
            color("orchid", 640.0, [0.58, 0.04, 0.74]),
            color("coral", 835.0, [0.95, 0.23, 0.11]),
            node("depths", Gradient, 256.0, 350.0, &[("angle", 35.0)]),
            node("glow", Gradient, 256.0, 740.0, &[("angle", -50.0)]),
            node(
                "clouds",
                Fbm,
                464.0,
                540.0,
                &[("density", 2.6), ("octaves", 5.0)],
            ),
            node(
                "turn",
                Multiply,
                464.0,
                48.0,
                &[("b", std::f32::consts::TAU)],
            ),
            node("circle", Sine, 672.0, 48.0, &[]),
            node("sway", Multiply, 880.0, 48.0, &[("b", 40.0)]),
            node("breath", Lfo, 464.0, 150.0, &[("beats", 8.0)]),
            node("swell", Multiply, 672.0, 150.0, &[("b", 0.2)]),
            node("lift", Add, 880.0, 150.0, &[("b", 0.9)]),
            node("output", Hsv, 1088.0, 540.0, &[("saturation", 1.15)]),
        ],
        vec![
            edge("navy", "depths", "a"),
            edge("teal", "depths", "b"),
            edge("orchid", "glow", "a"),
            edge("coral", "glow", "b"),
            edge("depths", "clouds", "a"),
            edge("glow", "clouds", "b"),
            edge("cycle", "clouds", "phase"),
            edge("cycle", "turn", "a"),
            edge("turn", "circle", "value"),
            edge("circle", "sway", "a"),
            edge("breath", "swell", "a"),
            edge("swell", "lift", "a"),
            edge("clouds", "output", "image"),
            edge("sway", "output", "hue"),
            edge("lift", "output", "value"),
        ],
    )
}

fn voronoi_cells() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/voronoi-cells",
        "Voronoi Cells",
        12.0,
        vec![
            color("black", 250.0, [0.0, 0.0, 0.0]),
            color("white", 445.0, [1.0, 1.0, 1.0]),
            color("indigo", 640.0, [0.02, 0.01, 0.12]),
            color("violet", 835.0, [0.25, 0.06, 0.62]),
            color("rose", 1030.0, [0.94, 0.13, 0.54]),
            color("gold", 1225.0, [1.0, 0.72, 0.2]),
            node("shade", Gradient, 256.0, 740.0, &[("angle", 70.0)]),
            node("light", Gradient, 256.0, 1130.0, &[("angle", -35.0)]),
            node(
                "cells",
                Voronoi,
                464.0,
                350.0,
                &[("density", 4.0), ("edges", 0.5)],
            ),
            node("output", GradientMap, 672.0, 540.0, &[]),
        ],
        vec![
            edge("black", "cells", "a"),
            edge("white", "cells", "b"),
            edge("cycle", "cells", "phase"),
            edge("indigo", "shade", "a"),
            edge("violet", "shade", "b"),
            edge("rose", "light", "a"),
            edge("gold", "light", "b"),
            edge("cells", "output", "image"),
            edge("shade", "output", "a"),
            edge("light", "output", "b"),
        ],
    )
}

fn kaleido_bloom() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/kaleido-bloom",
        "Kaleido Bloom",
        15.0,
        vec![
            color("navy", 250.0, [0.01, 0.008, 0.1]),
            color("violet", 445.0, [0.2, 0.05, 0.6]),
            color("coral", 640.0, [0.98, 0.36, 0.28]),
            color("mint", 835.0, [0.44, 0.92, 0.68]),
            node("turn", Multiply, 464.0, 48.0, &[("b", 360.0)]),
            node(
                "breath",
                Lfo,
                464.0,
                150.0,
                &[("shape", 1.0), ("beats", 16.0)],
            ),
            node("swing", Multiply, 672.0, 150.0, &[("b", 24.0)]),
            node("backdrop", Gradient, 256.0, 440.0, &[("offset", -0.5)]),
            node(
                "star",
                Star,
                256.0,
                640.0,
                &[("points", 5.0), ("outer", 0.11), ("inner", 0.045)],
            ),
            node(
                "gem",
                Polygon,
                256.0,
                1030.0,
                &[("sides", 6.0), ("radius", 0.04)],
            ),
            node(
                "halo",
                Ring,
                256.0,
                1225.0,
                &[("radius", 0.42), ("width", 0.012)],
            ),
            node("bloom", Transform, 672.0, 640.0, &[("x", 0.3), ("y", 0.07)]),
            node(
                "seed",
                Transform,
                672.0,
                1030.0,
                &[("x", 0.15), ("y", 0.04)],
            ),
            node("petals", Over, 880.0, 640.0, &[]),
            node("flower", Over, 1088.0, 640.0, &[]),
            node("scene", Over, 1296.0, 640.0, &[]),
            node("output", Kaleidoscope, 1504.0, 640.0, &[("segments", 8.0)]),
        ],
        vec![
            edge("navy", "backdrop", "a"),
            edge("violet", "backdrop", "b"),
            edge("coral", "star", "image"),
            edge("mint", "gem", "image"),
            edge("mint", "halo", "image"),
            edge("cycle", "turn", "a"),
            edge("turn", "star", "rotation"),
            edge("turn", "gem", "rotation"),
            edge("star", "bloom", "image"),
            edge("gem", "seed", "image"),
            edge("bloom", "petals", "a"),
            edge("seed", "petals", "b"),
            edge("petals", "flower", "a"),
            edge("halo", "flower", "b"),
            edge("flower", "scene", "a"),
            edge("backdrop", "scene", "b"),
            edge("breath", "swing", "a"),
            edge("swing", "output", "rotation"),
            edge("scene", "output", "image"),
        ],
    )
}

fn line_weave() -> Patch {
    use NodeKind::*;
    let duration = 16.5;
    Patch {
        id: "builtin/line-weave".into(),
        name: "Line Weave".into(),
        kind: PatchKind::Generator,
        duration,
        output: "output".into(),
        comments: Vec::new(),
        groups: Vec::new(),
        exposed: Vec::new(),
        nodes: vec![
            node("time", Time, 48.0, 48.0, &[]),
            node("speed", Multiply, 256.0, 48.0, &[("b", TAU / duration)]),
            node("wave", Sine, 464.0, 48.0, &[]),
            node("amplitude", Multiply, 672.0, 48.0, &[("b", 32.0)]),
            node(
                "cyan",
                Color,
                48.0,
                250.0,
                &[("red", 0.035), ("green", 0.72), ("blue", 0.83)],
            ),
            node(
                "pink",
                Color,
                48.0,
                458.0,
                &[("red", 0.86), ("green", 0.035), ("blue", 0.39)],
            ),
            node("palette", Gradient, 256.0, 300.0, &[("angle", 30.0)]),
            node(
                "line",
                Rectangle,
                464.0,
                300.0,
                &[("width", 0.15), ("height", 2.0)],
            ),
            node(
                "lines",
                Instances,
                672.0,
                300.0,
                &[("columns", 16.0), ("rows", 1.0)],
            ),
            node("output", Transform, 880.0, 300.0, &[("scale", 2.0)]),
        ],
        edges: vec![
            edge("time", "speed", "a"),
            edge("speed", "wave", "value"),
            edge("wave", "amplitude", "a"),
            edge("amplitude", "output", "rotation"),
            edge("cyan", "palette", "a"),
            edge("pink", "palette", "b"),
            edge("palette", "line", "image"),
            edge("line", "lines", "image"),
            edge("lines", "output", "image"),
        ],
    }
}

fn chromatic_drift() -> Patch {
    use NodeKind::*;
    let duration = 24.0;
    Patch {
        id: "builtin/chromatic-drift".into(),
        name: "Chromatic Drift".into(),
        kind: PatchKind::Generator,
        duration,
        output: "output".into(),
        comments: Vec::new(),
        groups: Vec::new(),
        exposed: Vec::new(),
        nodes: vec![
            node("time", Time, 48.0, 48.0, &[]),
            node(
                "speed",
                Multiply,
                256.0,
                48.0,
                &[("b", 2.0 * TAU / duration)],
            ),
            node("wave", Sine, 464.0, 48.0, &[]),
            node("depth", Multiply, 672.0, 48.0, &[("b", 0.5)]),
            node("phase", Add, 880.0, 48.0, &[("b", 0.5)]),
            node("angle", Multiply, 464.0, 245.0, &[("b", 360.0 / duration)]),
            node(
                "navy",
                Color,
                48.0,
                245.0,
                &[("red", 0.013), ("green", 0.014), ("blue", 0.12)],
            ),
            node(
                "orchid",
                Color,
                48.0,
                453.0,
                &[("red", 0.58), ("green", 0.04), ("blue", 0.74)],
            ),
            node(
                "teal",
                Color,
                256.0,
                660.0,
                &[("red", 0.012), ("green", 0.41), ("blue", 0.38)],
            ),
            node(
                "coral",
                Color,
                256.0,
                868.0,
                &[("red", 0.95), ("green", 0.23), ("blue", 0.11)],
            ),
            node("twilight", Gradient, 672.0, 325.0, &[("offset", -0.08)]),
            node(
                "daybreak",
                Gradient,
                672.0,
                570.0,
                &[("angle", 145.0), ("offset", 0.11)],
            ),
            node("output", Mix, 1088.0, 325.0, &[]),
        ],
        edges: vec![
            edge("time", "speed", "a"),
            edge("speed", "wave", "value"),
            edge("wave", "depth", "a"),
            edge("depth", "phase", "a"),
            edge("phase", "output", "amount"),
            edge("time", "angle", "a"),
            edge("angle", "twilight", "angle"),
            edge("navy", "twilight", "a"),
            edge("orchid", "twilight", "b"),
            edge("teal", "daybreak", "a"),
            edge("coral", "daybreak", "b"),
            edge("twilight", "output", "a"),
            edge("daybreak", "output", "b"),
        ],
    }
}

fn glow_rings() -> Patch {
    use NodeKind::*;
    cycling(
        "builtin/glow-rings",
        "Glow Rings",
        8.0,
        vec![
            color("ink", 250.0, [0.004, 0.012, 0.05]),
            color("cyan", 445.0, [0.05, 0.75, 1.0]),
            color("magenta", 640.0, [1.0, 0.12, 0.62]),
            node("light", Gradient, 256.0, 540.0, &[("angle", 35.0)]),
            node("rings", Rings, 464.0, 250.0, &[("density", 8.0)]),
            node(
                "output",
                Bloom,
                672.0,
                250.0,
                &[("threshold", 0.35), ("radius", 4.0), ("intensity", 1.4)],
            ),
        ],
        vec![
            edge("cyan", "light", "a"),
            edge("magenta", "light", "b"),
            edge("ink", "rings", "a"),
            edge("light", "rings", "b"),
            edge("cycle", "rings", "phase"),
            edge("rings", "output", "image"),
        ],
    )
}

fn feedback_tunnel() -> Patch {
    use NodeKind::*;
    let duration = 20.0;
    Patch {
        id: "builtin/feedback-tunnel".into(),
        name: "Feedback Tunnel".into(),
        kind: PatchKind::Generator,
        duration,
        output: "output".into(),
        comments: Vec::new(),
        groups: Vec::new(),
        exposed: Vec::new(),
        nodes: vec![
            node("time", Time, 48.0, 48.0, &[]),
            node(
                "cycle",
                Multiply,
                256.0,
                48.0,
                &[("b", TAU / duration * 2.0)],
            ),
            node("wave", Sine, 464.0, 48.0, &[]),
            node("drift", Multiply, 672.0, 48.0, &[("b", 0.4)]),
            node("spin", Multiply, 464.0, 245.0, &[("b", 36.0)]),
            color("magenta", 453.0, [1.0, 0.1, 0.5]),
            color("cyan", 660.0, [0.1, 0.8, 1.0]),
            color("ink", 868.0, [0.01, 0.005, 0.04]),
            node("paint", Gradient, 672.0, 540.0, &[]),
            node(
                "star",
                Star,
                880.0,
                400.0,
                &[("points", 5.0), ("outer", 0.14), ("inner", 0.06)],
            ),
            node("beat", Lfo, 880.0, 600.0, &[("shape", 3.0)]),
            node("snap", Power, 1088.0, 600.0, &[("exponent", 6.0)]),
            node("flash", Tint, 1088.0, 400.0, &[]),
            node(
                "echo",
                Feedback,
                1296.0,
                400.0,
                &[("amount", 0.98), ("zoom", 1.014), ("rotation", 25.0)],
            ),
            node("output", Over, 1504.0, 400.0, &[]),
        ],
        edges: vec![
            edge("time", "cycle", "a"),
            edge("cycle", "wave", "value"),
            edge("wave", "drift", "a"),
            edge("drift", "paint", "offset"),
            edge("time", "spin", "a"),
            edge("spin", "star", "rotation"),
            edge("magenta", "paint", "a"),
            edge("cyan", "paint", "b"),
            edge("paint", "star", "image"),
            edge("star", "flash", "image"),
            edge("beat", "snap", "base"),
            edge("snap", "flash", "alpha"),
            edge("flash", "echo", "image"),
            edge("echo", "output", "a"),
            edge("ink", "output", "b"),
        ],
    }
}

const PLASMA: &str = "\
// Shader Plasma: four sine waves added into a field, coloured by a cosine palette.
// a shifts the colours round the wheel; b sets how fine the plasma is.
const TAU = 6.2831853;
// Every wave turns a whole number of times in this many seconds, so the clip loops.
const LOOP = 12.0;

fn palette(t: f32) -> vec3f {
    return 0.5 + 0.5 * cos(TAU * (vec3f(t) + vec3f(0.0, 0.33, 0.67)));
}

fn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {
    let p = (uv - 0.5) * vec2f(size.x / size.y, 1.0) * b;
    let t = TAU * time / LOOP;
    var v = sin(p.x * 3.0 + t);
    v += sin((p.y * 2.0 + p.x) * 2.0 - 2.0 * t);
    v += sin(length(p + vec2f(sin(t), cos(t))) * 4.0 + t);
    v += sin(length(p) * 3.0 - t);
    return vec4f(palette(v * 0.25 + a), 1.0);
}
";

fn shader_plasma() -> Patch {
    let mut plasma = node(
        "output",
        NodeKind::Shader,
        48.0,
        48.0,
        &[("a", 0.0), ("b", 3.0)],
    );
    plasma.code = Some(PLASMA.into());
    let number = |input: &str, name: &str, min, max| ExposedInput {
        node: "output".into(),
        input: input.into(),
        name: name.into(),
        control: Control::Number { min, max },
    };
    Patch {
        id: "builtin/shader-plasma".into(),
        name: "Shader Plasma".into(),
        kind: PatchKind::Generator,
        duration: 12.0,
        output: "output".into(),
        comments: Vec::new(),
        groups: Vec::new(),
        exposed: vec![
            number("a", "Colour shift", 0.0, 1.0),
            number("b", "Scale", 1.0, 8.0),
        ],
        nodes: vec![plasma],
        edges: Vec::new(),
    }
}

/// The effect graphs built in: each one takes the picture the effect is on (Input A) and gives it
/// back changed, to add from the effects list or to copy and edit.
pub fn effect_presets() -> &'static [Patch] {
    static PRESETS: LazyLock<[Patch; 4]> =
        LazyLock::new(|| [soft_glow(), echo_trails(), rgb_split(), kaleido_mirror()]);
    &*PRESETS
}

fn effect(id: &str, name: &str, nodes: Vec<Node>, edges: Vec<Edge>) -> Patch {
    Patch {
        id: id.into(),
        name: name.into(),
        kind: PatchKind::Effect,
        duration: crate::vj::DEFAULT_DURATION,
        nodes,
        edges,
        output: "output".into(),
        comments: Vec::new(),
        groups: Vec::new(),
        exposed: Vec::new(),
    }
}

fn soft_glow() -> Patch {
    effect(
        "builtin/soft-glow",
        "Soft Glow",
        vec![
            node("picture", NodeKind::InputA, 48.0, 48.0, &[]),
            node(
                "output",
                NodeKind::Bloom,
                256.0,
                48.0,
                &[("threshold", 0.45), ("radius", 5.0), ("intensity", 1.2)],
            ),
        ],
        vec![edge("picture", "output", "image")],
    )
}

fn echo_trails() -> Patch {
    effect(
        "builtin/echo-trails",
        "Echo Trails",
        vec![
            node("picture", NodeKind::InputA, 48.0, 48.0, &[]),
            node("output", NodeKind::Trails, 256.0, 48.0, &[("decay", 0.9)]),
        ],
        vec![edge("picture", "output", "image")],
    )
}

/// Red, green and blue of the picture, the red one shifted one way and the blue one the other, added
/// back together.
fn rgb_split() -> Patch {
    use NodeKind::*;
    let channel = |id: &str, y: f32, [red, green, blue]: [f32; 3]| {
        node(
            id,
            Tint,
            256.0,
            y,
            &[("red", red), ("green", green), ("blue", blue)],
        )
    };
    effect(
        "builtin/rgb-split",
        "RGB Split",
        vec![
            node("picture", InputA, 48.0, 250.0, &[]),
            channel("red", 48.0, [1.0, 0.0, 0.0]),
            channel("green", 250.0, [0.0, 1.0, 0.0]),
            channel("blue", 452.0, [0.0, 0.0, 1.0]),
            node("left", Transform, 464.0, 48.0, &[("x", -0.012)]),
            node("right", Transform, 464.0, 452.0, &[("x", 0.012)]),
            node("pair", Blend, 680.0, 120.0, &[("mode", 1.0)]),
            node("output", Blend, 896.0, 250.0, &[("mode", 1.0)]),
        ],
        vec![
            edge("picture", "red", "image"),
            edge("picture", "green", "image"),
            edge("picture", "blue", "image"),
            edge("red", "left", "image"),
            edge("blue", "right", "image"),
            edge("left", "pair", "top"),
            edge("green", "pair", "base"),
            edge("right", "output", "top"),
            edge("pair", "output", "base"),
        ],
    )
}

fn kaleido_mirror() -> Patch {
    use NodeKind::*;
    effect(
        "builtin/kaleido-mirror",
        "Kaleido Mirror",
        vec![
            node("picture", InputA, 48.0, 48.0, &[]),
            node("time", Time, 48.0, 250.0, &[]),
            node("turn", Multiply, 256.0, 250.0, &[("b", 6.0)]),
            node("mirror", Mirror, 256.0, 48.0, &[("axis", 2.0)]),
            node("output", Kaleidoscope, 464.0, 48.0, &[("segments", 6.0)]),
        ],
        vec![
            edge("picture", "mirror", "image"),
            edge("mirror", "output", "image"),
            edge("time", "turn", "a"),
            edge("turn", "output", "rotation"),
        ],
    )
}

/// The mixer graphs built in: they mix the clip leaving a layer with the one arriving, as the
/// transition of a layer, or a layer with what is below as its mixer (where the transition stays
/// at 1, so they show the layer whole). Each shows the incoming picture over the outgoing one
/// through a mask that the Transition node grows from nothing to everything.
pub fn mixer_presets() -> &'static [Patch] {
    static PRESETS: LazyLock<[Patch; 3]> =
        LazyLock::new(|| [wipe(), noise_dissolve(), circle_reveal()]);
    &*PRESETS
}

/// A reveal: the incoming picture, cut by the Shader node's mask, over the outgoing one. In the
/// shader `c` is the progress (wired from the Transition node), the other numbers are the preset's.
fn reveal(
    id: &str,
    name: &str,
    code: &str,
    exposed: Vec<ExposedInput>,
    values: &[(&str, f32)],
) -> Patch {
    let mut mask = node("mask", NodeKind::Shader, 464.0, 250.0, values);
    mask.code = Some(code.into());
    Patch {
        id: id.into(),
        name: name.into(),
        kind: PatchKind::Mixer,
        duration: 1.0,
        nodes: vec![
            node("from", NodeKind::InputA, 48.0, 48.0, &[]),
            node("to", NodeKind::InputB, 48.0, 250.0, &[]),
            node("progress", NodeKind::Transition, 48.0, 450.0, &[]),
            mask,
            node("output", NodeKind::Over, 680.0, 120.0, &[]),
        ],
        edges: vec![
            edge("to", "mask", "source"),
            edge("progress", "mask", "c"),
            edge("mask", "output", "a"),
            edge("from", "output", "b"),
        ],
        output: "output".into(),
        comments: Vec::new(),
        groups: Vec::new(),
        exposed,
    }
}

fn mask_control(input: &str, name: &str, min: f32, max: f32) -> ExposedInput {
    ExposedInput {
        node: "mask".into(),
        input: input.into(),
        name: name.into(),
        control: Control::Number { min, max },
    }
}

const FRONT: &str = "
// The mask is 1 behind the front and 0 ahead of it; the front runs from before the picture to
// past it as the progress goes from 0 to 1, whatever the softness.
fn front_mask(at: f32, progress: f32, soft: f32) -> f32 {
    let s = max(soft, 0.001);
    let front = progress * (1.0 + s) - s;
    return 1.0 - smoothstep(front, front + s, at);
}
";

fn wipe() -> Patch {
    let code = format!(
        "{FRONT}
fn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {{
    let r = radians(a);
    let dir = vec2f(cos(r), sin(r));
    let at = 0.5 + dot(uv - 0.5, dir) / (abs(dir.x) + abs(dir.y));
    return source(uv) * front_mask(at, c, b);
}}
"
    );
    reveal(
        "builtin/wipe",
        "Wipe",
        &code,
        vec![
            mask_control("a", "Angle", 0.0, 360.0),
            mask_control("b", "Softness", 0.0, 1.0),
        ],
        &[("a", 0.0), ("b", 0.1)],
    )
}

fn noise_dissolve() -> Patch {
    let code = format!(
        "{FRONT}
fn hash(p: vec2f) -> f32 {{
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}}

fn value_noise(p: vec2f) -> f32 {{
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x),
        mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x),
        u.y);
}}

fn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {{
    let at = value_noise(uv * vec2f(size.x / size.y, 1.0) * a);
    return source(uv) * front_mask(at, c, b);
}}
"
    );
    reveal(
        "builtin/noise-dissolve",
        "Noise Dissolve",
        &code,
        vec![
            mask_control("a", "Scale", 1.0, 64.0),
            mask_control("b", "Softness", 0.0, 1.0),
        ],
        &[("a", 8.0), ("b", 0.15)],
    )
}

fn circle_reveal() -> Patch {
    let code = format!(
        "{FRONT}
fn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {{
    let shape = vec2f(size.x / size.y, 1.0);
    let at = length((uv - vec2f(b, d)) * shape) / length(shape);
    return source(uv) * front_mask(at, c, a);
}}
"
    );
    reveal(
        "builtin/circle-reveal",
        "Circle Reveal",
        &code,
        vec![
            mask_control("a", "Softness", 0.0, 1.0),
            mask_control("b", "Centre X", 0.0, 1.0),
            mask_control("d", "Centre Y", 0.0, 1.0),
        ],
        &[("a", 0.1), ("b", 0.5), ("d", 0.5)],
    )
}
