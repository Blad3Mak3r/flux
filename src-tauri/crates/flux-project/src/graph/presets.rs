use std::f32::consts::TAU;
use std::sync::LazyLock;

use super::{Edge, Node, NodeKind, Patch, PatchKind};

pub fn generator_presets() -> &'static [Patch] {
    static PRESETS: LazyLock<[Patch; 2]> = LazyLock::new(|| [line_weave(), chromatic_drift()]);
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
    }
}

fn edge(from: &str, to: &str, input: &str) -> Edge {
    Edge {
        from: from.into(),
        to: to.into(),
        input: input.into(),
    }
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
