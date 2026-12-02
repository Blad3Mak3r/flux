//! The WGSL of a Shader node: checked when a graph is validated, and renamed when it is drawn so
//! that any number of Shader nodes can share one module.

/// The most bytes of code a Shader node holds.
pub const MAX_CODE_BYTES: usize = 32 * 1024;

/// What a Shader node runs until it is given code: a moving gradient.
pub const DEFAULT_SHADER: &str = "\
// Shader: write the picture of each pixel yourself, in WGSL.
//   uv     the place in the picture, 0 to 1 from the top left
//   size   the picture in pixels      time   seconds of playback
//   a to h the node's numbers: wire them, or expose them to the VJ window
//   source(uv) reads the Source image (transparent when it is unwired)
// Return light with its transparency multiplied in: vec4f(rgb * alpha, alpha).
// Helper fn, const and var<private> declarations are welcome; @attributes are not.
// A loop that never ends hangs the GPU: keep every loop bounded.
fn shade(uv: vec2f, size: vec2f, time: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f {
    let wave = 0.5 + 0.5 * sin(6.2831853 * (uv.x + uv.y + 0.25 * time + a));
    let colour = vec3f(0.2 + 0.8 * uv.x, 0.45 * wave, 1.0 - 0.7 * uv.y) * wave;
    return over_image(source(uv), vec4f(colour, 1.0));
}
";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Number,
    /// White space and comments.
    Space,
    Punct,
}

struct Token<'a> {
    kind: Kind,
    text: &'a str,
}

fn lex(code: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let rest = &code[at..];
        let first = rest.chars().next().unwrap_or(' ');
        let (kind, len) = if rest.starts_with("//") {
            (Kind::Space, rest.find('\n').unwrap_or(rest.len()))
        } else if rest.starts_with("/*") {
            let (mut depth, mut end) = (0, 0);
            while end < rest.len() {
                if rest[end..].starts_with("/*") {
                    depth += 1;
                    end += 2;
                } else if rest[end..].starts_with("*/") {
                    depth -= 1;
                    end += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    end += rest[end..].chars().next().map_or(1, char::len_utf8);
                }
            }
            (Kind::Space, end)
        } else if first.is_whitespace() {
            let end = rest.find(|c: char| !c.is_whitespace());
            (Kind::Space, end.unwrap_or(rest.len()))
        } else if first.is_alphabetic() || first == '_' {
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'));
            (Kind::Word, end.unwrap_or(rest.len()))
        } else if first.is_ascii_digit()
            || (first == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit()))
        {
            let hex = rest.starts_with("0x") || rest.starts_with("0X");
            let mut end = 0;
            let mut last = ' ';
            for c in rest.chars() {
                let sign = (c == '+' || c == '-') && !hex && "eEpP".contains(last);
                if !(c.is_alphanumeric() || c == '_' || c == '.' || sign) {
                    break;
                }
                last = c;
                end += c.len_utf8();
            }
            (Kind::Number, end)
        } else {
            (Kind::Punct, first.len_utf8())
        };
        tokens.push(Token {
            kind,
            text: &rest[..len],
        });
        at += len;
    }
    tokens
}

/// The names `code` declares at the top level, with the keyword that declares each.
fn declared<'a>(tokens: &[Token<'a>]) -> Vec<(&'a str, &'a str)> {
    let significant: Vec<&Token<'a>> = tokens.iter().filter(|t| t.kind != Kind::Space).collect();
    let mut found = Vec::new();
    let mut depth = 0usize;
    for (at, token) in significant.iter().enumerate() {
        match (token.kind, token.text) {
            (Kind::Punct, "{" | "(" | "[") => depth += 1,
            (Kind::Punct, "}" | ")" | "]") => depth = depth.saturating_sub(1),
            (Kind::Word, word @ ("fn" | "const" | "alias" | "struct" | "var")) if depth == 0 => {
                let mut next = at + 1;
                if word == "var" && significant.get(next).is_some_and(|t| t.text == "<") {
                    while significant.get(next).is_some_and(|t| t.text != ">") {
                        next += 1;
                    }
                    next += 1;
                }
                if let Some(name) = significant.get(next).filter(|t| t.kind == Kind::Word) {
                    found.push((word, name.text));
                }
            }
            _ => {}
        }
    }
    found
}

/// Why `code` cannot be a Shader node's, or `Ok`.
pub fn check(code: &str) -> Result<(), String> {
    if code.len() > MAX_CODE_BYTES {
        return Err(format!("the code is longer than {MAX_CODE_BYTES} bytes"));
    }
    if code
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("the code has a control character".into());
    }
    let tokens = lex(code);
    if tokens
        .iter()
        .any(|t| t.kind == Kind::Punct && t.text == "@")
    {
        return Err("attributes (@...) are not allowed in shader code".into());
    }
    if tokens
        .iter()
        .any(|t| t.kind == Kind::Word && t.text == "override")
    {
        return Err("override declarations are not allowed in shader code".into());
    }
    let names = declared(&tokens);
    if names.iter().any(|(_, name)| *name == "source") {
        return Err("`source` is the node's image input; use another name".into());
    }
    if !names
        .iter()
        .any(|(keyword, name)| *keyword == "fn" && *name == "shade")
    {
        return Err(
            "the code must define `fn shade(uv, size, time, a, b, c, d, e, f, g, h) -> vec4f`"
                .into(),
        );
    }
    Ok(())
}

/// `code` with every name it declares at the top level, and `source`, made unique to one node:
/// the first get `prefix`, and `source` becomes the function `source` that reads the image input.
pub fn rename(code: &str, prefix: &str, source: &str) -> String {
    let tokens = lex(code);
    let names: Vec<&str> = declared(&tokens)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    let mut out = String::with_capacity(code.len() + 64);
    let mut after_dot = false;
    for token in &tokens {
        match token.kind {
            Kind::Space => {}
            Kind::Word if !after_dot && token.text == "source" => {
                after_dot = false;
                out.push_str(source);
                continue;
            }
            Kind::Word if !after_dot && names.contains(&token.text) => {
                after_dot = false;
                out.push_str(prefix);
                out.push_str(token.text);
                continue;
            }
            _ => after_dot = token.kind == Kind::Punct && token.text == ".",
        }
        out.push_str(token.text);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_shader_is_valid_code() {
        check(DEFAULT_SHADER).unwrap();
    }

    #[test]
    fn code_needs_shade_and_no_attributes_or_overrides() {
        assert!(check("fn other() {}").unwrap_err().contains("shade"));
        assert!(check("@fragment fn shade() {}").unwrap_err().contains("@"));
        assert!(
            check("override k = 1.0; fn shade() {}")
                .unwrap_err()
                .contains("override")
        );
        assert!(
            check("fn source() {} fn shade() {}")
                .unwrap_err()
                .contains("source")
        );
        // Only a comment mentions them.
        check("// @fragment, override\n/* @ */ fn shade() {}").unwrap();
    }

    #[test]
    fn rename_touches_declared_names_and_source_only() {
        let code = "const k = 1e-3; var<private> n: f32; struct S { k2: f32 }\n\
            fn helper(x: f32) -> f32 { return x * k + n; } // helper\n\
            fn shade(uv: vec2f) -> vec4f { let s = S(1.0); let v = uv.x + s.k2; return source(uv) * helper(v); }";
        let renamed = rename(code, "p_", "src");
        assert!(renamed.contains("const p_k = 1e-3;"));
        assert!(renamed.contains("var<private> p_n: f32;"));
        assert!(renamed.contains("struct p_S { k2: f32 }"));
        assert!(renamed.contains("return x * p_k + p_n;"));
        assert!(renamed.contains("// helper"));
        assert!(renamed.contains("fn p_shade(uv: vec2f)"));
        assert!(renamed.contains("src(uv) * p_helper(v)"));
        assert!(renamed.contains("uv.x + s.k2"));
    }
}
