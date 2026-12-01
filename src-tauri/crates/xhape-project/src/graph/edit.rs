use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    BTreeMap, BTreeSet, Comment, Control, Edge, ExposedInput, MAX_COORDINATE, MAX_EXPOSED_INPUTS,
    MAX_NODES, Node, Patch, invalid, valid_control, valid_text,
};
use crate::Result;

const MAX_COMMENTS: usize = 64;
const MAX_COMMENT_BYTES: usize = 4096;

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct CanvasClipboard {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    comments: Vec<Comment>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CanvasEdit {
    Copy,
    Paste {
        clipboard: CanvasClipboard,
        x: f32,
        y: f32,
    },
    Duplicate,
    Move {
        dx: f32,
        dy: f32,
    },
    Align {
        vertical: bool,
    },
    Delete,
    AddComment {
        x: f32,
        y: f32,
    },
    /// Exposes a number input of a node to the VJ window as a number control, its value the
    /// control's default.
    Expose {
        node: String,
        input: String,
        name: String,
    },
    /// Gives an exposed input another type, or range; its default is brought into it.
    SetControl {
        node: String,
        input: String,
        control: Control,
    },
}

#[derive(Debug, Default, Serialize)]
pub struct CanvasEditResult {
    pub(crate) patch: Option<Patch>,
    selected: Vec<String>,
    clipboard: Option<CanvasClipboard>,
}

fn valid_position(x: f32, y: f32) -> bool {
    x.abs() <= MAX_COORDINATE && y.abs() <= MAX_COORDINATE
}

impl Patch {
    pub(super) fn validate_comments(&self, nodes: &BTreeMap<&str, &Node>) -> Result<()> {
        let mut ids = BTreeSet::new();
        if self.comments.len() > MAX_COMMENTS
            || self.comments.iter().any(|comment| {
                !valid_text(&comment.id)
                    || nodes.contains_key(comment.id.as_str())
                    || !ids.insert(&comment.id)
                    || comment.text.len() > MAX_COMMENT_BYTES
                    || !valid_position(comment.x, comment.y)
            })
        {
            return Err(invalid("invalid graph comment"));
        }
        Ok(())
    }

    pub fn edit_canvas(
        mut self,
        selected: Vec<String>,
        edit: CanvasEdit,
    ) -> Result<CanvasEditResult> {
        let selection: BTreeSet<_> = selected.iter().map(String::as_str).collect();
        let has = |id: &str| selection.contains(id);
        let mut result = CanvasEditResult {
            selected: selected.clone(),
            ..CanvasEditResult::default()
        };
        match edit {
            CanvasEdit::Copy => {
                result.clipboard = Some(self.copy_canvas(&selection));
                return Ok(result);
            }
            CanvasEdit::Paste { clipboard, x, y } => {
                let points = clipboard
                    .nodes
                    .iter()
                    .map(|n| (n.x, n.y))
                    .chain(clipboard.comments.iter().map(|c| (c.x, c.y)));
                let (left, top) = points
                    .fold((f32::INFINITY, f32::INFINITY), |(left, top), (x, y)| {
                        (left.min(x), top.min(y))
                    });
                let mut dx = x - left;
                let mut dy = y - top;
                for _ in 0..MAX_NODES {
                    if !self.paste_overlaps(&clipboard, dx, dy) {
                        break;
                    }
                    dx += 32.0;
                    dy += 32.0;
                }
                result.selected = self.paste_canvas(clipboard, dx, dy)?;
            }
            CanvasEdit::Duplicate => {
                let clipboard = self.copy_canvas(&selection);
                result.selected = self.paste_canvas(clipboard, 32.0, 32.0)?;
            }
            CanvasEdit::Move { dx, dy } => {
                for (x, y) in self.selection_positions(&selection) {
                    *x += dx;
                    *y += dy;
                }
            }
            CanvasEdit::Align { vertical } => {
                let anchor = self
                    .selection_positions(&selection)
                    .map(|(x, y)| if vertical { *x } else { *y })
                    .fold(f32::INFINITY, f32::min);
                for (x, y) in self.selection_positions(&selection) {
                    if vertical {
                        *x = anchor;
                    } else {
                        *y = anchor;
                    }
                }
            }
            CanvasEdit::Delete => {
                self.nodes.retain(|node| !has(&node.id));
                self.edges.retain(|edge| !has(&edge.from) && !has(&edge.to));
                self.comments.retain(|comment| !has(&comment.id));
                self.exposed.retain(|input| !has(&input.node));
                if has(&self.output) {
                    self.output.clear();
                }
                result.selected.clear();
            }
            CanvasEdit::Expose { node, input, name } => self.expose(&node, &input, name)?,
            CanvasEdit::SetControl {
                node,
                input,
                control,
            } => {
                if !valid_control(control) {
                    return Err(invalid(
                        "a number control needs a minimum below its maximum",
                    ));
                }
                let field = self
                    .exposed
                    .iter_mut()
                    .find(|field| field.node == node && field.input == input)
                    .ok_or_else(|| invalid("the graph parameter is not exposed"))?;
                field.control = control;
                let field = field.clone();
                if let Some(value) = self
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == node)
                    .and_then(|n| n.values.get_mut(&input))
                {
                    *value = field.fit(*value);
                }
            }
            CanvasEdit::AddComment { x, y } => {
                let id = Uuid::new_v4().to_string();
                result.selected = vec![id.clone()];
                self.comments.push(Comment {
                    id,
                    text: String::new(),
                    x,
                    y,
                });
            }
        }
        let nodes = self
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        self.validate_comments(&nodes)?;
        if self
            .nodes
            .iter()
            .any(|node| !valid_position(node.x, node.y))
        {
            return Err(invalid("graph node position is out of range"));
        }
        result.patch = Some(self);
        Ok(result)
    }

    fn expose(&mut self, node: &str, input: &str, name: String) -> Result<()> {
        let wired = self.edges.iter().any(|e| e.to == node && e.input == input);
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n.id == node)
            .ok_or_else(|| invalid("the graph node is missing"))?;
        let spec = node
            .kind
            .spec()
            .inputs
            .iter()
            .find(|p| p.name == input && p.default.is_some())
            .ok_or_else(|| invalid("this input is not a number"))?;
        if wired
            || !valid_text(&name)
            || self.exposed.len() >= MAX_EXPOSED_INPUTS
            || self
                .exposed
                .iter()
                .any(|f| f.node == node.id && f.input == input)
        {
            return Err(invalid("this input cannot be exposed"));
        }
        let value = *node
            .values
            .entry(input.to_owned())
            .or_insert(spec.default.unwrap_or_default());
        self.exposed.push(ExposedInput {
            node: node.id.clone(),
            input: input.to_owned(),
            name,
            control: Control::starting(spec.range, value),
        });
        Ok(())
    }

    fn selection_positions<'a>(
        &'a mut self,
        selection: &'a BTreeSet<&str>,
    ) -> impl Iterator<Item = (&'a mut f32, &'a mut f32)> {
        self.nodes
            .iter_mut()
            .filter(|n| selection.contains(n.id.as_str()))
            .map(|n| (&mut n.x, &mut n.y))
            .chain(
                self.comments
                    .iter_mut()
                    .filter(|c| selection.contains(c.id.as_str()))
                    .map(|c| (&mut c.x, &mut c.y)),
            )
    }

    fn copy_canvas(&self, selection: &BTreeSet<&str>) -> CanvasClipboard {
        CanvasClipboard {
            nodes: self
                .nodes
                .iter()
                .filter(|node| selection.contains(node.id.as_str()))
                .cloned()
                .collect(),
            edges: self
                .edges
                .iter()
                .filter(|edge| {
                    selection.contains(edge.from.as_str()) && selection.contains(edge.to.as_str())
                })
                .cloned()
                .collect(),
            comments: self
                .comments
                .iter()
                .filter(|comment| selection.contains(comment.id.as_str()))
                .cloned()
                .collect(),
        }
    }

    fn paste_overlaps(&self, clipboard: &CanvasClipboard, dx: f32, dy: f32) -> bool {
        let positions = self
            .nodes
            .iter()
            .map(|n| (n.x, n.y))
            .chain(self.comments.iter().map(|c| (c.x, c.y)));
        positions.into_iter().any(|(x, y)| {
            clipboard
                .nodes
                .iter()
                .map(|n| (n.x, n.y))
                .chain(clipboard.comments.iter().map(|c| (c.x, c.y)))
                .any(|(cx, cy)| (x - cx - dx).abs() < 24.0 && (y - cy - dy).abs() < 24.0)
        })
    }

    fn paste_canvas(
        &mut self,
        clipboard: CanvasClipboard,
        dx: f32,
        dy: f32,
    ) -> Result<Vec<String>> {
        if self.nodes.len() + clipboard.nodes.len() > MAX_NODES
            || self.edges.len() + clipboard.edges.len() > MAX_NODES * 5
            || self.comments.len() + clipboard.comments.len() > MAX_COMMENTS
            || clipboard.nodes.iter().any(|node| {
                let spec = node.kind.spec();
                !spec.patch_kinds.is_empty() && !spec.patch_kinds.contains(&self.kind)
            })
        {
            return Err(invalid("selection cannot be pasted into this graph"));
        }
        let mut ids = BTreeMap::new();
        let mut selected = Vec::new();
        for mut node in clipboard.nodes {
            let id = Uuid::new_v4().to_string();
            if ids.insert(node.id, id.clone()).is_some() {
                return Err(invalid("duplicate node in graph clipboard"));
            }
            node.id = id.clone();
            node.x += dx;
            node.y += dy;
            selected.push(id);
            self.nodes.push(node);
        }
        for mut edge in clipboard.edges {
            let (Some(from), Some(to)) = (ids.get(&edge.from), ids.get(&edge.to)) else {
                return Err(invalid("graph clipboard wire is missing a node"));
            };
            edge.from.clone_from(from);
            edge.to.clone_from(to);
            self.edges.push(edge);
        }
        for mut comment in clipboard.comments {
            comment.id = Uuid::new_v4().to_string();
            comment.x += dx;
            comment.y += dy;
            selected.push(comment.id.clone());
            self.comments.push(comment);
        }
        Ok(selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{NodeKind, PatchKind};

    #[test]
    fn clipboard_keeps_only_internal_edges_and_rekeys_the_pasted_selection() {
        let node = |id: &str, kind, x| Node {
            id: id.into(),
            kind,
            x,
            y: 15.0,
            values: BTreeMap::new(),
            code: None,
            media: None,
        };
        let edge = |from: &str, to: &str, input: &str| Edge {
            from: from.into(),
            to: to.into(),
            input: input.into(),
        };
        let patch = Patch {
            id: "graph".into(),
            name: "Graph".into(),
            kind: PatchKind::Generator,
            duration: 10.0,
            nodes: vec![
                node("color", NodeKind::Color, 0.0),
                node("first", NodeKind::Circle, 30.0),
                node("second", NodeKind::Circle, 120.0),
            ],
            edges: vec![
                edge("color", "first", "image"),
                edge("first", "second", "image"),
            ],
            output: "color".into(),
            exposed: Vec::new(),
            comments: vec![Comment {
                id: "note".into(),
                text: "Check the masks".into(),
                x: 40.0,
                y: 70.0,
            }],
        };
        let selected = vec!["color".into(), "first".into(), "note".into()];
        let copied = patch
            .clone()
            .edit_canvas(selected, CanvasEdit::Copy)
            .unwrap();
        let clipboard = copied.clipboard.unwrap();
        assert_eq!(clipboard.edges, vec![edge("color", "first", "image")]);
        let pasted = patch
            .edit_canvas(
                Vec::new(),
                CanvasEdit::Paste {
                    clipboard,
                    x: 200.0,
                    y: 200.0,
                },
            )
            .unwrap();
        let [color, first, note] = &pasted.selected[..] else {
            panic!("expected pasted nodes and a comment");
        };
        let result = pasted.patch.unwrap();
        assert_eq!(result.edges.last(), Some(&edge(color, first, "image")));
        assert_eq!(result.output, "color");
        assert_eq!(result.nodes[4].x, 230.0);
        assert_eq!(result.comments[1].id, *note);
        assert_eq!(result.comments[1].text, "Check the masks");
    }
}
