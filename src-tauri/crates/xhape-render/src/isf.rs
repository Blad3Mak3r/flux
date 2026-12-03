//! Interactive Shader Format (ISF) files, imported as graphs: a single-pass `.fs` becomes a graph
//! of one Shader node, with the file's inputs as the node's numbers and as controls. The GLSL is
//! turned into WGSL by naga; nothing of ISF runs at draw time.

use std::fmt::Write as _;

use serde_json::Value;
use xhape_project::graph::shader;
use xhape_project::graph::{Control, Edge, ExposedInput, Node, NodeKind, Patch, PatchKind};

/// The numbers a Shader node has.
const SLOTS: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];

/// How an ISF input is read from the Shader node's numbers.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Float,
    Bool,
    Long,
    Color,
    Point,
}

impl Shape {
    fn width(self) -> usize {
        match self {
            Self::Color => 4,
            Self::Point => 2,
            _ => 1,
        }
    }

    fn glsl(self) -> &'static str {
        match self {
            Self::Float => "float",
            Self::Bool => "bool",
            Self::Long => "int",
            Self::Color => "vec4",
            Self::Point => "vec2",
        }
    }
}

struct Input {
    name: String,
    shape: Shape,
    /// The first of its numbers.
    slot: usize,
    label: String,
    /// The default, range and control of each of its numbers.
    parts: Vec<(f32, f32, f32)>,
}

/// Imports the single-pass ISF `source` of the file `file_stem` as a graph.
pub fn import(source: &str, file_stem: &str) -> Result<Patch, String> {
    let (header, body) = split(source)?;
    let header: Value =
        serde_json::from_str(header).map_err(|err| format!("the ISF header is not JSON: {err}"))?;
    refuse(&header)?;
    let (inputs, image) = inputs(&header)?;
    let code = convert(&inputs, body)?;
    shader::check(&code).map_err(|why| format!("the converted shader is not usable: {why}"))?;

    let description = header["DESCRIPTION"].as_str().map(str::trim);
    let name = description
        .filter(|text| !text.is_empty() && text.len() <= 60 && !text.contains(['\n', '\r']))
        .unwrap_or(file_stem);
    let effect = image.is_some();
    let at = if effect { 256.0 } else { 48.0 };
    let mut node = Node {
        id: "shader".into(),
        kind: NodeKind::Shader,
        x: at,
        y: 48.0,
        values: Default::default(),
        code: Some(code),
        media: None,
    };
    let mut exposed = Vec::new();
    for input in &inputs {
        for (part, &(value, min, max)) in input.parts.iter().enumerate() {
            let slot = SLOTS[input.slot + part];
            let (value, control) = if input.shape == Shape::Bool {
                (value, Control::Toggle)
            } else {
                (value.clamp(min, max), Control::Number { min, max })
            };
            node.values.insert(slot.into(), value);
            let suffix = match (input.shape, part) {
                (Shape::Color, 0) => " red",
                (Shape::Color, 1) => " green",
                (Shape::Color, 2) => " blue",
                (Shape::Color, _) => " alpha",
                (Shape::Point, 0) => " X",
                (Shape::Point, _) => " Y",
                _ => "",
            };
            exposed.push(ExposedInput {
                node: node.id.clone(),
                input: slot.into(),
                name: format!("{}{suffix}", input.label),
                control,
            });
        }
    }
    let mut nodes = vec![node];
    let mut edges = Vec::new();
    if effect {
        nodes.push(Node {
            id: "input".into(),
            kind: NodeKind::InputA,
            x: 48.0,
            y: 48.0,
            values: Default::default(),
            code: None,
            media: None,
        });
        edges.push(Edge {
            from: "input".into(),
            to: "shader".into(),
            input: "source".into(),
        });
    }
    let patch = Patch {
        id: format!("isf-{file_stem}"),
        name: name.into(),
        kind: if effect {
            PatchKind::Effect
        } else {
            PatchKind::Generator
        },
        duration: xhape_project::vj::DEFAULT_DURATION,
        nodes,
        edges,
        output: "shader".into(),
        comments: Vec::new(),
        groups: Vec::new(),
        exposed,
    };
    patch.order().map_err(|err| err.to_string())?;
    Ok(patch)
}

/// The JSON of the leading `/*{ ... }*/` comment, and the GLSL after it.
fn split(source: &str) -> Result<(&str, &str), String> {
    let text = source.trim_start_matches('\u{feff}').trim_start();
    let inner = text
        .strip_prefix("/*")
        .ok_or("an ISF file starts with a /*{ ... }*/ header")?;
    let end = inner.find("*/").ok_or("the ISF header is not closed")?;
    Ok((&inner[..end], &inner[end + 2..]))
}

/// What Xhape does not run: more than one pass, and buffers that persist.
fn refuse(header: &Value) -> Result<(), String> {
    let passes = header["PASSES"].as_array().map_or(&[][..], Vec::as_slice);
    if passes.len() > 1 {
        return Err("multi-pass ISF shaders are not supported; only a single pass is".into());
    }
    let persistent = |value: &Value| value.as_bool() == Some(true);
    if passes.iter().any(|pass| persistent(&pass["PERSISTENT"]))
        || header["PERSISTENT_BUFFERS"]
            .as_array()
            .is_some_and(|buffers| !buffers.is_empty())
    {
        return Err("ISF shaders with persistent buffers are not supported".into());
    }
    Ok(())
}

fn number(value: &Value) -> Option<f32> {
    match value {
        Value::Bool(on) => Some(f32::from(*on)),
        other => other.as_f64().map(|n| n as f32),
    }
}

fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !name.starts_with("isf_")
        && !name.starts_with("gl_")
}

/// The inputs that become numbers, and the name of the image input if there is one.
fn inputs(header: &Value) -> Result<(Vec<Input>, Option<String>), String> {
    let list = header["INPUTS"].as_array().map_or(&[][..], Vec::as_slice);
    let (mut found, mut image, mut used) = (Vec::new(), None, 0);
    for item in list {
        let name = item["NAME"].as_str().unwrap_or_default();
        if !valid_name(name) {
            return Err(format!("`{name}` is not a name the importer can use"));
        }
        let kind = item["TYPE"].as_str().unwrap_or_default();
        let label = item["LABEL"].as_str().filter(|l| !l.trim().is_empty());
        let label = label.unwrap_or(name).chars().take(100).collect::<String>();
        let at = |key: &str, part: usize| match &item[key] {
            Value::Array(list) => list.get(part).and_then(number),
            single => number(single),
        };
        let part = |part: usize, default: f32, (low, high): (f32, f32)| {
            let (min, max) = (
                at("MIN", part).unwrap_or(low),
                at("MAX", part).unwrap_or(high),
            );
            let max = if max > min { max } else { min + 1.0 };
            (at("DEFAULT", part).unwrap_or(default), min, max)
        };
        let (shape, parts) = match kind {
            "image" => {
                if image.replace(name.to_owned()).is_some() {
                    return Err(
                        "ISF shaders with more than one image input are not supported".into(),
                    );
                }
                continue;
            }
            "float" => (Shape::Float, vec![part(0, 0.0, (0.0, 1.0))]),
            "bool" => (
                Shape::Bool,
                vec![(at("DEFAULT", 0).unwrap_or(0.0), 0.0, 1.0)],
            ),
            "long" => {
                let values: Vec<f32> = item["VALUES"]
                    .as_array()
                    .map_or(Vec::new(), |list| list.iter().filter_map(number).collect());
                let low = values.iter().copied().reduce(f32::min).unwrap_or(0.0);
                let high = values.iter().copied().reduce(f32::max).unwrap_or(low + 1.0);
                (Shape::Long, vec![part(0, low, (low, high))])
            }
            "color" => (
                Shape::Color,
                (0..4).map(|n| part(n, 1.0, (0.0, 1.0))).collect(),
            ),
            "point2D" => (
                Shape::Point,
                (0..2).map(|n| part(n, 0.0, (0.0, 1.0))).collect(),
            ),
            "audio" | "audioFFT" => {
                return Err("ISF shaders with audio inputs are not supported".into());
            }
            other => return Err(format!("the ISF input type `{other}` is not supported")),
        };
        let slot = used;
        used += shape.width();
        if used > SLOTS.len() {
            return Err(format!(
                "the ISF inputs need more than {} numbers, which is all a Shader node has",
                SLOTS.len()
            ));
        }
        found.push(Input {
            name: name.to_owned(),
            shape,
            slot,
            label,
            parts,
        });
    }
    Ok((found, image))
}

/// `text` with each whole word of `names` swapped for what it maps to.
fn replace_words(text: &str, names: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii_alphanumeric() || c == '_') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let word = &rest[..end];
        out.push_str(
            names
                .iter()
                .find(|(from, _)| *from == word)
                .map_or(word, |(_, to)| to),
        );
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The GLSL of the file, as the WGSL of a Shader node.
fn convert(inputs: &[Input], body: &str) -> Result<String, String> {
    const RENAMED: [(&str, &str); 5] = [
        ("main", "isf_main"),
        ("gl_FragColor", "isf_FragColor"),
        ("gl_FragCoord", "isf_FragCoord"),
        ("source", "isf_user_source"),
        ("shade", "isf_user_shade"),
    ];
    let body: String = body
        .lines()
        .filter(|line| !line.trim_start().starts_with("#version"))
        .fold(String::new(), |mut all, line| {
            all.push_str(line);
            all.push('\n');
            all
        });
    let mut glsl = String::from(
        "#version 450\n\
         float TIME; float TIMEDELTA; int FRAMEINDEX; int PASSINDEX; vec2 RENDERSIZE;\n\
         vec2 isf_FragNormCoord; vec4 isf_FragCoord; vec4 isf_FragColor;\n\
         #define vv_FragNormCoord isf_FragNormCoord\n\
         vec4 isf_source(vec2 coord) { return vec4(0.0); }\n\
         #define IMG_NORM_PIXEL(img, coord) isf_source(coord)\n\
         #define IMG_PIXEL(img, coord) isf_source((coord) / RENDERSIZE)\n\
         #define IMG_THIS_NORM_PIXEL(img) isf_source(isf_FragNormCoord)\n\
         #define IMG_THIS_PIXEL(img) isf_source(isf_FragNormCoord)\n\
         #define IMG_SIZE(img) RENDERSIZE\n",
    );
    for (at, input) in inputs.iter().enumerate() {
        let name = replace_words(&input.name, &RENAMED);
        let _ = writeln!(
            glsl,
            "{} isf_in_{at}_x;\n#define {name} isf_in_{at}_x",
            input.shape.glsl()
        );
    }
    glsl.push_str(&replace_words(&body, &RENAMED));
    glsl.push_str("\nvoid main() {}\n");

    let mut module = naga::front::glsl::Frontend::default()
        .parse(
            &naga::front::glsl::Options::from(naga::ShaderStage::Fragment),
            &glsl,
        )
        .map_err(|err| format!("the GLSL did not compile: {err:?}"))?;
    module.entry_points.clear();
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|err| format!("the GLSL is not valid: {}", err.as_inner()))?;
    let wgsl =
        naga::back::wgsl::write_string(&module, &info, naga::back::wgsl::WriterFlags::empty())
            .map_err(|err| format!("the shader could not be written as WGSL: {err}"))?;
    let mut code = without_function(&without_function(&wgsl, "isf_source"), "main");

    // The numbers of the node become the inputs, and the picture the node's own.
    code.push_str(
        "\nfn isf_source(coord: vec2f) -> vec4f {\n\
         \x20   let s = source(vec2f(coord.x, 1.0 - coord.y));\n\
         \x20   return vec4f(s.rgb / max(s.a, 0.00001), s.a);\n}\n",
    );
    code.push_str(
        "\nfn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {\n\
         \x20   TIME = time;\n\x20   TIMEDELTA = 0.0;\n\x20   FRAMEINDEX = i32(time * 60.0);\n\
         \x20   PASSINDEX = 0;\n\x20   RENDERSIZE = size;\n\
         \x20   isf_FragNormCoord = vec2f(uv.x, 1.0 - uv.y);\n\
         \x20   isf_FragCoord = vec4f(isf_FragNormCoord * size, 0.0, 1.0);\n\
         \x20   isf_FragColor = vec4f(0.0);\n",
    );
    for (at, input) in inputs.iter().enumerate() {
        let n = |part: usize| SLOTS[input.slot + part];
        let value = match input.shape {
            Shape::Float => n(0).to_owned(),
            Shape::Bool => format!("{} >= 0.5", n(0)),
            Shape::Long => format!("i32(round({}))", n(0)),
            Shape::Color => format!("vec4f({}, {}, {}, {})", n(0), n(1), n(2), n(3)),
            Shape::Point => format!("vec2f({}, {})", n(0), n(1)),
        };
        let _ = writeln!(code, "    isf_in_{at}_x = {value};");
    }
    code.push_str(
        "    isf_main();\n\
         \x20   let out = clamp(isf_FragColor, vec4f(0.0), vec4f(1.0));\n\
         \x20   return vec4f(out.rgb * out.a, out.a);\n}\n",
    );
    Ok(code)
}

/// `wgsl` without the function `name`, which the converter wrote as a stub.
fn without_function(wgsl: &str, name: &str) -> String {
    let Some(start) = wgsl.find(&format!("fn {name}(")) else {
        return wgsl.to_owned();
    };
    let end = wgsl[start..]
        .find("\n}\n")
        .map_or(wgsl.len(), |end| start + end + 3);
    format!("{}{}", &wgsl[..start], &wgsl[end..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate_graph;

    const GENERATOR: &str = r#"/*{
        "DESCRIPTION": "Moving bars",
        "INPUTS": [ { "NAME": "speed", "TYPE": "float", "MIN": 0.0, "MAX": 4.0, "DEFAULT": 1.5, "LABEL": "Speed" } ]
    }*/
    void main() {
        float v = 0.5 + 0.5 * sin(isf_FragNormCoord.x * 20.0 + TIME * speed);
        gl_FragColor = vec4(v, v * 0.5, 1.0 - v, 1.0);
    }"#;

    const EFFECT: &str = r#"/*{
        "INPUTS": [
            { "NAME": "inputImage", "TYPE": "image" },
            { "NAME": "amount", "TYPE": "float", "MIN": 0.0, "MAX": 0.2, "DEFAULT": 0.05 }
        ]
    }*/
    vec2 wobble(vec2 p) { return p + vec2(sin(p.y * 10.0 + TIME), 0.0) * amount; }
    void main() {
        vec4 a = IMG_NORM_PIXEL(inputImage, wobble(isf_FragNormCoord));
        vec4 b = IMG_THIS_NORM_PIXEL(inputImage);
        vec4 c = IMG_PIXEL(inputImage, gl_FragCoord.xy);
        gl_FragColor = mix(a, b, 0.5) + c * 0.0;
    }"#;

    const CONTROLS: &str = r#"/*{
        "INPUTS": [
            { "NAME": "flash", "TYPE": "bool", "DEFAULT": true },
            { "NAME": "tint", "TYPE": "color", "DEFAULT": [1.0, 0.5, 0.25, 1.0] },
            { "NAME": "centre", "TYPE": "point2D", "MIN": [0.0, 0.0], "MAX": [1.0, 1.0], "DEFAULT": [0.5, 0.5] },
            { "NAME": "steps", "TYPE": "long", "VALUES": [2, 4, 8], "LABELS": ["a", "b", "c"], "DEFAULT": 4 }
        ]
    }*/
    void main() {
        float d = distance(isf_FragNormCoord, centre);
        float lit = flash ? 1.0 : 0.3;
        gl_FragColor = tint * lit * floor(d * float(steps)) / float(steps);
    }"#;

    fn imported(source: &str) -> Patch {
        let patch = import(source, "sample").unwrap();
        validate_graph(&patch).unwrap();
        patch
    }

    #[test]
    fn a_generator_becomes_a_shader_node_with_its_input_as_a_control() {
        let patch = imported(GENERATOR);
        assert_eq!(patch.kind, PatchKind::Generator);
        assert_eq!(patch.name, "Moving bars");
        assert_eq!(patch.nodes.len(), 1);
        assert_eq!(patch.nodes[0].values["a"], 1.5);
        let control = &patch.exposed[0];
        assert_eq!(
            (control.name.as_str(), control.range()),
            ("Speed", (0.0, 4.0))
        );
    }

    #[test]
    fn an_isf_loop_is_imported_with_its_guard_and_validates() {
        let patch = imported(
            "/*{}*/ void main() { float v = 0.0; for (int i = 0; i < 8; i++) { v += 0.1; } \
             gl_FragColor = vec4(v, v, v, 1.0); }",
        );
        let code = patch.nodes[0].code.as_deref().unwrap();
        // naga writes a `for` as a `loop` with a `continuing` block.
        assert!(code.contains("loop {"), "{code}");
        let drawn = xhape_project::graph::shader::rename(code, "p_", "src");
        assert!(drawn.contains("p_xhape_guard += 1u"), "{drawn}");
    }

    #[test]
    fn an_effect_reads_the_incoming_image() {
        let patch = imported(EFFECT);
        assert_eq!(patch.kind, PatchKind::Effect);
        assert_eq!(patch.name, "sample");
        assert_eq!(patch.edges[0].input, "source");
        assert_eq!(patch.edges[0].from, "input");
    }

    #[test]
    fn bool_color_point_and_long_inputs_take_numbers_in_order() {
        let patch = imported(CONTROLS);
        let node = &patch.nodes[0];
        let values: Vec<f32> = ["a", "b", "c", "d", "e", "f", "g", "h"]
            .iter()
            .filter_map(|slot| node.values.get(*slot).copied())
            .collect();
        assert_eq!(values, [1.0, 1.0, 0.5, 0.25, 1.0, 0.5, 0.5, 4.0]);
        assert!(patch.exposed[0].is_toggle());
        assert_eq!(patch.exposed[7].range(), (2.0, 8.0));
    }

    #[test]
    fn what_xhape_cannot_run_is_refused_with_a_reason() {
        let refused = |header: &str| {
            import(
                &format!("/*{header}*/ void main() {{ gl_FragColor = vec4(1.0); }}"),
                "x",
            )
            .unwrap_err()
        };
        assert!(refused(r#"{"PASSES": [{}, {}]}"#).contains("multi-pass"));
        assert!(
            refused(r#"{"PASSES": [{"TARGET": "b", "PERSISTENT": true}]}"#).contains("persistent")
        );
        assert!(refused(r#"{"INPUTS": [{"NAME": "s", "TYPE": "audio"}]}"#).contains("audio"));
        assert!(refused(r#"{"INPUTS": [{"NAME": "s", "TYPE": "audioFFT"}]}"#).contains("audio"));
        assert!(
            refused(
                r#"{"INPUTS": [{"NAME": "a", "TYPE": "image"}, {"NAME": "b", "TYPE": "image"}]}"#
            )
            .contains("more than one image")
        );
        let many: Vec<String> = (0..9)
            .map(|n| format!(r#"{{"NAME": "n{n}", "TYPE": "float"}}"#))
            .collect();
        assert!(refused(&format!(r#"{{"INPUTS": [{}]}}"#, many.join(","))).contains("more than 8"));
        assert!(
            import("void main() {}", "x")
                .unwrap_err()
                .contains("header")
        );
        assert!(
            import("/*{}*/ void main() { gl_FragColor = nope; }", "x")
                .unwrap_err()
                .contains("GLSL")
        );
    }

    const REALISTIC: &str = r#"/*{
        "ISFVSN": "2",
        "DESCRIPTION": "Everything real files do",
        "CREDIT": "somebody",
        "CATEGORIES": ["Color Effect", "Geometry"],
        "INPUTS": [
            { "NAME": "inputImage", "TYPE": "image" },
            { "NAME": "invertIt", "TYPE": "bool", "DEFAULT": false },
            { "NAME": "mode", "TYPE": "long", "VALUES": [0, 1, 2], "LABELS": ["a", "b", "c"], "DEFAULT": 1 },
            { "NAME": "colour", "TYPE": "color", "DEFAULT": [0.2, 0.4, 0.6, 1.0] },
            { "NAME": "origin", "TYPE": "point2D", "DEFAULT": [0.5, 0.5] }
        ]
    }*/
    #version 330
    #ifdef GL_ES
    precision mediump float;
    #endif
    const float PI = 3.14159265;
    const vec3 LUMA = vec3(0.299, 0.587, 0.114);
    #define SQ(x) ((x) * (x))
    #define WARP(p, k) ((p) + vec2(sin((p).y * k + TIME), 0.0) * 0.05)

    float ring(vec2 p) {
        float d = distance(p, origin);
        return smoothstep(0.2, 0.25, fract(d * 4.0 + TIME * 0.1));
    }

    void main() {
        vec2 uv = vv_FragNormCoord;
        vec2 frag = gl_FragCoord.xy / RENDERSIZE;
        vec2 size = IMG_SIZE(inputImage);
        vec4 px = IMG_THIS_PIXEL(inputImage);
        vec4 warped = IMG_NORM_PIXEL(inputImage, WARP(uv, 12.0));
        vec4 c = mix(px, warped, 0.5);
        if (invertIt) { c.rgb = 1.0 - c.rgb; }
        if (mode == 2) { c.rgb *= colour.rgb; }
        float g = dot(c.rgb, LUMA) * SQ(sin(PI * mod(frag.x * size.x, 2.0)));
        c = mix(c, vec4(vec3(g), 1.0) * colour, ring(uv) * 0.5);
        gl_FragColor = c;
    }"#;

    #[test]
    fn real_world_idioms_import_and_validate() {
        let patch = imported(REALISTIC);
        assert_eq!(patch.kind, PatchKind::Effect);
        assert_eq!(patch.exposed.len(), 8);
    }
}
