use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    BTreeMap, BTreeSet, Comment, Control, Edge, ExposedInput, Group, MAX_COORDINATE,
    MAX_EXPOSED_INPUTS, MAX_GROUPS, MAX_NODES, Macro, Node, NodeKind, NodeMedia, Patch, invalid,
    valid_control, valid_text,
};
use crate::Result;
use crate::generator::TextAlign;

const MAX_COMMENTS: usize = 64;
const MAX_COMMENT_BYTES: usize = 4096;

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct CanvasClipboard {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    comments: Vec<Comment>,
    #[serde(default)]
    groups: Vec<Group>,
}

impl CanvasClipboard {
    /// Where its items sit on the canvas: the nodes in no subgraph, the boxes and the comments.
    fn points(&self) -> Vec<(f32, f32)> {
        let grouped: BTreeSet<&String> = self.groups.iter().flat_map(|g| &g.nodes).collect();
        self.nodes
            .iter()
            .filter(|n| !grouped.contains(&n.id))
            .map(|n| (n.x, n.y))
            .chain(self.groups.iter().map(|g| (g.x, g.y)))
            .chain(self.comments.iter().map(|c| (c.x, c.y)))
            .collect()
    }
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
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
    /// Removes the wire into `input` of `node`.
    Disconnect {
        node: String,
        input: String,
    },
    /// Moves the wire into `input` of `node` to `to_input` of `to_node`, replacing the one there.
    Reconnect {
        node: String,
        input: String,
        to_node: String,
        to_input: String,
    },
    /// Adds a node of `kind` at the point and wires the output of `from` into its first input of
    /// the same type; the new node is selected.
    AddConnected {
        kind: NodeKind,
        from: String,
        x: f32,
        y: f32,
    },
    /// Adds a node of `kind` at the point; it is selected.
    Add {
        kind: NodeKind,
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
    /// Makes the selected nodes, and the members of the selected subgraphs, one new subgraph.
    Group {
        name: String,
    },
    /// Dissolves the selected subgraphs; their nodes stay and are selected.
    Ungroup,
    RenameGroup {
        group: String,
        name: String,
    },
    /// Clears the link of a subgraph to the macro it is a copy of.
    Unlink {
        group: String,
    },
    /// Adds a linked copy of a library macro as a subgraph; it is selected.
    InsertMacro {
        r#macro: String,
        x: f32,
        y: f32,
    },
}

impl CanvasEdit {
    /// The macro the edit needs from the project's library.
    pub fn macro_id(&self) -> Option<&str> {
        match self {
            Self::InsertMacro { r#macro, .. } => Some(r#macro),
            _ => None,
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct CanvasEditResult {
    pub(crate) patch: Option<Patch>,
    pub(crate) selected: Vec<String>,
    pub(crate) clipboard: Option<CanvasClipboard>,
}

/// The player reads a Media node's speed and offset before the graph is drawn, so they hold numbers.
pub(super) fn wireable(kind: NodeKind, input: &str) -> bool {
    kind != NodeKind::Media || !matches!(input, "speed" | "offset")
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

    pub fn edit_canvas(self, selected: Vec<String>, edit: CanvasEdit) -> Result<CanvasEditResult> {
        self.edit_canvas_with(selected, edit, &[])
    }

    /// As `edit_canvas`, with the macros of the project's library for an edit that inserts one.
    pub fn edit_canvas_with(
        self,
        selected: Vec<String>,
        edit: CanvasEdit,
        macros: &[Macro],
    ) -> Result<CanvasEditResult> {
        self.edit_canvas_in(selected, edit, macros, None)
    }

    /// As `edit_canvas_with`, for the canvas showing the inside of the subgraph `scope`: the nodes
    /// the edit creates join it.
    pub fn edit_canvas_in(
        mut self,
        selected: Vec<String>,
        edit: CanvasEdit,
        macros: &[Macro],
        scope: Option<&str>,
    ) -> Result<CanvasEditResult> {
        if scope.is_some() && matches!(edit, CanvasEdit::InsertMacro { .. }) {
            return Err(invalid(
                "a macro is inserted in the graph, not in a subgraph",
            ));
        }
        let before: BTreeSet<String> = self.nodes.iter().map(|n| n.id.clone()).collect();
        let groups_before = self.groups.len();
        let selection: BTreeSet<_> = selected.iter().map(String::as_str).collect();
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
                let (left, top) = clipboard
                    .points()
                    .into_iter()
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
                let doomed = self.with_members(&selection);
                self.nodes.retain(|node| !doomed.contains(&node.id));
                self.edges
                    .retain(|edge| !doomed.contains(&edge.from) && !doomed.contains(&edge.to));
                self.comments
                    .retain(|comment| !doomed.contains(&comment.id));
                self.exposed.retain(|input| !doomed.contains(&input.node));
                self.groups.retain(|group| !doomed.contains(&group.id));
                self.leave_groups(&doomed);
                if doomed.contains(&self.output) {
                    self.output.clear();
                }
                result.selected.clear();
            }
            CanvasEdit::Group { name } => {
                result.selected = vec![self.group_selection(&selection, name)?];
            }
            CanvasEdit::Ungroup => result.selected = self.ungroup(&selection)?,
            CanvasEdit::RenameGroup { group, name } => {
                if !valid_text(&name) {
                    return Err(invalid("invalid subgraph name"));
                }
                self.group_mut(&group)?.name = name;
            }
            CanvasEdit::Unlink { group } => self.group_mut(&group)?.macro_id = None,
            CanvasEdit::InsertMacro { r#macro, x, y } => {
                let found = macros
                    .iter()
                    .find(|m| m.id == r#macro)
                    .ok_or_else(|| invalid("the macro is missing"))?;
                result.selected = vec![self.insert_macro(found, x, y)?];
            }
            CanvasEdit::Disconnect { node, input } => {
                let before = self.edges.len();
                self.edges.retain(|e| e.to != node || e.input != input);
                if self.edges.len() == before {
                    return Err(invalid("the graph input has no wire"));
                }
            }
            CanvasEdit::Reconnect {
                node,
                input,
                to_node,
                to_input,
            } => {
                let at = self
                    .edges
                    .iter()
                    .position(|e| e.to == node && e.input == input)
                    .ok_or_else(|| invalid("the graph input has no wire"))?;
                let from = self.edges.remove(at).from;
                self.connect(from, to_node, to_input)?;
            }
            CanvasEdit::AddConnected { kind, from, x, y } => {
                let ty = self.kind_of(&from)?.spec().output;
                let port = self
                    .accepting(kind, ty)
                    .ok_or_else(|| invalid("this node has no input for that wire"))?;
                if self.nodes.len() >= MAX_NODES {
                    return Err(invalid("too many nodes in the graph"));
                }
                let id = Uuid::new_v4().to_string();
                self.nodes.push(Node {
                    id: id.clone(),
                    kind,
                    x,
                    y,
                    values: BTreeMap::new(),
                    code: None,
                    media: None,
                });
                self.connect(from, id.clone(), port.to_owned())?;
                result.selected = vec![id];
            }
            CanvasEdit::Add { kind, x, y } => {
                let spec = kind.spec();
                if !spec.patch_kinds.is_empty() && !spec.patch_kinds.contains(&self.kind) {
                    return Err(invalid("this node is not allowed in this graph"));
                }
                if self.nodes.len() >= MAX_NODES {
                    return Err(invalid("too many nodes in the graph"));
                }
                let id = Uuid::new_v4().to_string();
                self.nodes.push(Node {
                    id: id.clone(),
                    kind,
                    x,
                    y,
                    values: BTreeMap::new(),
                    code: None,
                    media: (kind == NodeKind::Text).then(|| NodeMedia::Text {
                        text: "Text".into(),
                        font: "Inter".into(),
                        size: 0.12,
                        colour: "#ffffff".into(),
                        align: TextAlign::Center,
                    }),
                });
                result.selected = vec![id];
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
        if let Some(scope) = scope {
            if self.groups.len() != groups_before {
                return Err(invalid("subgraphs do not nest"));
            }
            let grouped: BTreeSet<&String> = self.groups.iter().flat_map(|g| &g.nodes).collect();
            let joined: Vec<String> = self
                .nodes
                .iter()
                .map(|n| &n.id)
                .filter(|id| !before.contains(*id) && !grouped.contains(id))
                .cloned()
                .collect();
            self.group_mut(scope)?.nodes.extend(joined);
        }
        let nodes = self
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        self.validate_comments(&nodes)?;
        self.validate_groups(&nodes)?;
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

    fn group_mut(&mut self, group: &str) -> Result<&mut Group> {
        self.groups
            .iter_mut()
            .find(|g| g.id == group)
            .ok_or_else(|| invalid("the subgraph is missing"))
    }

    fn kind_of(&self, node: &str) -> Result<NodeKind> {
        self.nodes
            .iter()
            .find(|n| n.id == node)
            .map(|n| n.kind)
            .ok_or_else(|| invalid("the graph node is missing"))
    }

    /// The first input of a `kind` node that a wire of type `ty` can go into, in this graph.
    fn accepting(&self, kind: NodeKind, ty: super::ValueType) -> Option<&'static str> {
        let spec = kind.spec();
        let allowed = spec.patch_kinds.is_empty() || spec.patch_kinds.contains(&self.kind);
        spec.inputs
            .iter()
            .find(|p| allowed && p.ty == ty && wireable(kind, p.name))
            .map(|p| p.name)
    }

    /// The kinds of node that can be added with the output of `from` wired into them.
    pub fn connectable(&self, from: &str) -> Result<Vec<NodeKind>> {
        let ty = self.kind_of(from)?.spec().output;
        Ok(NodeKind::catalog()
            .map(|spec| spec.kind)
            .filter(|&kind| self.accepting(kind, ty).is_some())
            .collect())
    }

    /// Wires `from` into `input` of `to`, in place of the wire there, when `to` is another node and
    /// the input takes that type of value. The input stops being exposed to the VJ window.
    fn connect(&mut self, from: String, to: String, input: String) -> Result<()> {
        let ty = self.kind_of(&from)?.spec().output;
        let kind = self.kind_of(&to)?;
        if from == to || self.accepting_input(kind, &input) != Some(ty) {
            return Err(invalid("the wire does not fit that input"));
        }
        self.edges.retain(|e| e.to != to || e.input != input);
        self.exposed.retain(|f| f.node != to || f.input != input);
        self.edges.push(Edge { from, to, input });
        Ok(())
    }

    fn accepting_input(&self, kind: NodeKind, input: &str) -> Option<super::ValueType> {
        kind.spec()
            .inputs
            .iter()
            .find(|p| p.name == input && wireable(kind, p.name))
            .map(|p| p.ty)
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
                self.groups
                    .iter_mut()
                    .filter(|g| selection.contains(g.id.as_str()))
                    .map(|g| (&mut g.x, &mut g.y)),
            )
            .chain(
                self.comments
                    .iter_mut()
                    .filter(|c| selection.contains(c.id.as_str()))
                    .map(|c| (&mut c.x, &mut c.y)),
            )
    }

    fn copy_canvas(&self, selection: &BTreeSet<&str>) -> CanvasClipboard {
        let ids = self.with_members(selection);
        CanvasClipboard {
            nodes: self
                .nodes
                .iter()
                .filter(|node| ids.contains(&node.id))
                .cloned()
                .collect(),
            edges: self
                .edges
                .iter()
                .filter(|edge| ids.contains(&edge.from) && ids.contains(&edge.to))
                .cloned()
                .collect(),
            comments: self
                .comments
                .iter()
                .filter(|comment| selection.contains(comment.id.as_str()))
                .cloned()
                .collect(),
            groups: self
                .groups
                .iter()
                .filter(|group| selection.contains(group.id.as_str()))
                .cloned()
                .collect(),
        }
    }

    fn paste_overlaps(&self, clipboard: &CanvasClipboard, dx: f32, dy: f32) -> bool {
        let pasted = clipboard.points();
        self.canvas_points().into_iter().any(|(x, y)| {
            pasted
                .iter()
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
            || self.groups.len() + clipboard.groups.len() > MAX_GROUPS
            || clipboard.nodes.iter().any(|node| {
                let spec = node.kind.spec();
                !spec.patch_kinds.is_empty() && !spec.patch_kinds.contains(&self.kind)
            })
        {
            return Err(invalid("selection cannot be pasted into this graph"));
        }
        // A subgraph's members keep their coordinates, which are inside its box. A copy of a linked
        // subgraph keeps the ids that tie each member to the macro, under the new group's id.
        let groups: BTreeMap<String, (&Group, String)> = clipboard
            .groups
            .iter()
            .map(|group| (group.id.clone(), (group, Uuid::new_v4().to_string())))
            .collect();
        let mut owner = BTreeMap::new();
        for (group, id) in groups.values() {
            for node in &group.nodes {
                owner.insert(node.as_str(), (group, id));
            }
        }
        let mut ids = BTreeMap::new();
        let mut selected = Vec::new();
        for mut node in clipboard.nodes.clone() {
            let id = match owner.get(node.id.as_str()) {
                Some((group, new)) if group.macro_id.is_some() => {
                    let local = node.id.strip_prefix(&format!("{}~", group.id));
                    format!("{new}~{}", local.unwrap_or(&node.id))
                }
                _ => Uuid::new_v4().to_string(),
            };
            let grouped = owner.contains_key(node.id.as_str());
            if ids.insert(node.id, id.clone()).is_some() {
                return Err(invalid("duplicate node in graph clipboard"));
            }
            node.id = id.clone();
            if !grouped {
                node.x += dx;
                node.y += dy;
                selected.push(id);
            }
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
        for (group, id) in groups.values() {
            let nodes = group
                .nodes
                .iter()
                .map(|node| ids.get(node).cloned())
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| invalid("graph clipboard subgraph is missing a node"))?;
            selected.push(id.clone());
            self.groups.push(Group {
                id: id.clone(),
                x: group.x + dx,
                y: group.y + dy,
                nodes,
                ..(*group).clone()
            });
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
    use crate::graph::PatchKind;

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
            groups: Vec::new(),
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

    fn node(id: &str, kind: NodeKind) -> Node {
        Node {
            id: id.into(),
            kind,
            x: 0.0,
            y: 0.0,
            values: BTreeMap::new(),
            code: None,
            media: None,
        }
    }

    fn wired(kind: PatchKind) -> Patch {
        Patch {
            id: "graph".into(),
            name: "Graph".into(),
            kind,
            duration: 10.0,
            nodes: vec![
                node("color", NodeKind::Color),
                node("circle", NodeKind::Circle),
                node("other", NodeKind::Rectangle),
                node("time", NodeKind::Time),
            ],
            edges: vec![Edge {
                from: "color".into(),
                to: "circle".into(),
                input: "image".into(),
            }],
            output: "circle".into(),
            exposed: Vec::new(),
            comments: Vec::new(),
            groups: Vec::new(),
        }
    }

    fn edit(patch: Patch, edit: CanvasEdit) -> Result<CanvasEditResult> {
        patch.edit_canvas(Vec::new(), edit)
    }

    #[test]
    fn disconnect_removes_the_wire_into_an_input_and_refuses_an_empty_one() {
        let patch = edit(
            wired(PatchKind::Generator),
            CanvasEdit::Disconnect {
                node: "circle".into(),
                input: "image".into(),
            },
        )
        .unwrap()
        .patch
        .unwrap();
        assert!(patch.edges.is_empty());
        let again = CanvasEdit::Disconnect {
            node: "circle".into(),
            input: "image".into(),
        };
        assert!(edit(patch, again).is_err());
    }

    #[test]
    fn reconnect_moves_a_wire_to_a_compatible_input_and_keeps_the_rest_when_refused() {
        let reconnect = |to_node: &str, to_input: &str| CanvasEdit::Reconnect {
            node: "circle".into(),
            input: "image".into(),
            to_node: to_node.into(),
            to_input: to_input.into(),
        };
        let mut patch = wired(PatchKind::Generator);
        patch.edges.push(Edge {
            from: "time".into(),
            to: "other".into(),
            input: "width".into(),
        });
        let moved = edit(patch.clone(), reconnect("other", "image"))
            .unwrap()
            .patch
            .unwrap();
        assert_eq!(moved.edges.len(), 2);
        assert!(
            moved
                .edges
                .iter()
                .any(|e| e.from == "color" && e.to == "other" && e.input == "image")
        );
        assert!(!moved.edges.iter().any(|e| e.to == "circle"));
        // A number input, the node itself, a missing input and a wire-less one are refused.
        assert!(edit(patch.clone(), reconnect("other", "width")).is_err());
        assert!(edit(patch.clone(), reconnect("color", "image")).is_err());
        assert!(edit(patch.clone(), reconnect("circle", "image")).is_ok());
        assert!(edit(patch.clone(), reconnect("other", "nope")).is_err());
        patch.edges.remove(0);
        assert!(edit(patch, reconnect("other", "image")).is_err());
    }

    #[test]
    fn a_wire_into_an_exposed_input_ends_its_exposure() {
        let mut patch = wired(PatchKind::Generator);
        patch.edges.push(Edge {
            from: "time".into(),
            to: "circle".into(),
            input: "radius".into(),
        });
        patch.exposed.push(ExposedInput {
            node: "other".into(),
            input: "width".into(),
            name: "Width".into(),
            control: Control::Number { min: 0.0, max: 1.0 },
        });
        let wire = CanvasEdit::Reconnect {
            node: "circle".into(),
            input: "radius".into(),
            to_node: "other".into(),
            to_input: "width".into(),
        };
        assert!(edit(patch, wire).unwrap().patch.unwrap().exposed.is_empty());
    }

    #[test]
    fn connectable_lists_the_kinds_with_an_input_of_the_type_that_the_patch_allows() {
        let generator = wired(PatchKind::Generator);
        let from_image = generator.connectable("color").unwrap();
        assert!(from_image.contains(&NodeKind::Circle));
        assert!(!from_image.contains(&NodeKind::Time), "no inputs at all");
        assert!(
            !from_image.contains(&NodeKind::Media),
            "its inputs are numbers"
        );
        let from_number = generator.connectable("time").unwrap();
        assert!(
            from_number.contains(&NodeKind::Media),
            "its opacity can be wired"
        );
        assert!(!from_number.contains(&NodeKind::Transition));
        let effect = wired(PatchKind::Effect).connectable("time").unwrap();
        assert!(effect.contains(&NodeKind::Circle));
        assert!(
            !effect.contains(&NodeKind::Media),
            "media nodes are for generators"
        );
        assert!(generator.connectable("missing").is_err());
    }

    #[test]
    fn add_connected_places_a_node_wired_to_its_first_compatible_input() {
        let added = edit(
            wired(PatchKind::Generator),
            CanvasEdit::AddConnected {
                kind: NodeKind::Rectangle,
                from: "color".into(),
                x: 300.0,
                y: 40.0,
            },
        )
        .unwrap();
        let patch = added.patch.unwrap();
        let [id] = &added.selected[..] else {
            panic!("the new node is selected");
        };
        let new = patch.nodes.last().unwrap();
        assert_eq!(
            (&new.id, new.kind, new.x, new.y),
            (id, NodeKind::Rectangle, 300.0, 40.0)
        );
        assert_eq!(
            patch.edges.last(),
            Some(&Edge {
                from: "color".into(),
                to: id.clone(),
                input: "image".into()
            })
        );
        assert_eq!(patch.output, "circle");
        let add = |kind, from: &str, patch| {
            edit(
                patch,
                CanvasEdit::AddConnected {
                    kind,
                    from: from.into(),
                    x: 0.0,
                    y: 0.0,
                },
            )
        };
        // A number goes into a number input, and a kind with no such input is refused.
        let number = add(NodeKind::Circle, "time", wired(PatchKind::Generator)).unwrap();
        assert_eq!(number.patch.unwrap().edges.last().unwrap().input, "radius");
        assert!(add(NodeKind::Time, "color", wired(PatchKind::Generator)).is_err());
        assert!(add(NodeKind::Media, "time", wired(PatchKind::Effect)).is_err());
        assert!(add(NodeKind::Circle, "missing", wired(PatchKind::Generator)).is_err());
    }
}
