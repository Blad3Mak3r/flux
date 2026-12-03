//! Subgraphs: nodes of a patch drawn as one box. They are metadata over a flat patch, so the
//! renderer, the exposed controls and the compiled order never see them.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::macros::member_for;
use super::{
    BTreeMap, BTreeSet, MAX_COORDINATE, MAX_GROUPS, Macro, Node, NodeKind, Patch, ValueType,
    invalid, valid_text,
};
use crate::Result;

/// A subgraph: nodes of the patch drawn as one box; it changes nothing in the picture.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Where the box sits on the top-level canvas; its members' own coordinates are inside it.
    pub x: f32,
    pub y: f32,
    /// The ids of the member nodes, real nodes of the patch.
    pub nodes: Vec<String>,
    /// The library macro this subgraph is a linked copy of.
    #[serde(default, rename = "macro", skip_serializing_if = "Option::is_none")]
    pub macro_id: Option<String>,
}

/// A port of a subgraph box: the member input or the member output it stands for.
#[derive(Debug, PartialEq, Serialize)]
pub struct Port {
    pub node: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    pub name: String,
    #[serde(rename = "type")]
    pub ty: ValueType,
}

/// The macro a box is a copy of, and whether the copy has been changed since.
#[derive(Debug, PartialEq, Serialize)]
pub struct MacroTag {
    pub id: String,
    pub name: String,
    pub changed: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupBox {
    pub id: String,
    pub name: String,
    pub x: f32,
    pub y: f32,
    #[serde(rename = "macro")]
    pub macro_tag: Option<MacroTag>,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    pub contains_output: bool,
}

/// Where a wire starts or ends on the canvas: `item` is what is drawn (a node, a box, an inlet or
/// an outlet), `node` the real node it stands for, and `port` the input name on a wire's `to`.
#[derive(Debug, PartialEq, Serialize)]
pub struct ViewEnd {
    pub item: String,
    pub node: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct ViewEdge {
    pub from: ViewEnd,
    pub to: ViewEnd,
}

/// Inside a subgraph, the stub of a node outside it that feeds a member.
#[derive(Debug, PartialEq, Serialize)]
pub struct Inlet {
    pub id: String,
    pub source: String,
    pub name: String,
    #[serde(rename = "type")]
    pub ty: ValueType,
}

/// Inside a subgraph, the stub of a member whose output leaves it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Outlet {
    pub id: String,
    pub node: String,
}

/// What the canvas draws at one level of a patch: the top level, or the inside of a subgraph.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct ScopeView {
    /// The nodes drawn at this level.
    pub nodes: Vec<String>,
    pub groups: Vec<GroupBox>,
    pub inlets: Vec<Inlet>,
    pub outlets: Vec<Outlet>,
    pub edges: Vec<ViewEdge>,
}

pub(super) fn kind_name(kind: NodeKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_default()
}

impl Patch {
    pub(super) fn validate_groups(&self, nodes: &BTreeMap<&str, &Node>) -> Result<()> {
        let comments: BTreeSet<&str> = self.comments.iter().map(|c| c.id.as_str()).collect();
        let mut ids = BTreeSet::new();
        let mut members = BTreeSet::new();
        let valid = self.groups.len() <= MAX_GROUPS
            && self.groups.iter().all(|group| {
                valid_text(&group.id)
                    && valid_text(&group.name)
                    && group.macro_id.as_deref().is_none_or(valid_text)
                    && group.x.is_finite()
                    && group.y.is_finite()
                    && group.x.abs() <= MAX_COORDINATE
                    && group.y.abs() <= MAX_COORDINATE
                    && !nodes.contains_key(group.id.as_str())
                    && !comments.contains(group.id.as_str())
                    && ids.insert(group.id.as_str())
                    && !group.nodes.is_empty()
                    && group
                        .nodes
                        .iter()
                        .all(|node| nodes.contains_key(node.as_str()) && members.insert(node))
            });
        if valid {
            Ok(())
        } else {
            Err(invalid("invalid graph subgraph"))
        }
    }

    pub(super) fn group_of(&self, node: &str) -> Option<&Group> {
        self.groups
            .iter()
            .find(|group| group.nodes.iter().any(|member| member == node))
    }

    /// The selected nodes and comments, and the members of the selected subgraphs.
    pub(super) fn with_members(&self, selection: &BTreeSet<&str>) -> BTreeSet<String> {
        let mut all: BTreeSet<String> = selection.iter().map(|id| (*id).to_owned()).collect();
        for group in &self.groups {
            if selection.contains(group.id.as_str()) {
                all.extend(group.nodes.iter().cloned());
            }
        }
        all
    }

    /// Where things sit on the top-level canvas: the nodes in no subgraph, the boxes and the comments.
    pub(super) fn canvas_points(&self) -> Vec<(f32, f32)> {
        self.nodes
            .iter()
            .filter(|node| self.group_of(&node.id).is_none())
            .map(|n| (n.x, n.y))
            .chain(self.groups.iter().map(|g| (g.x, g.y)))
            .chain(self.comments.iter().map(|c| (c.x, c.y)))
            .collect()
    }

    /// Takes `nodes` out of their subgraphs; one left empty is removed.
    pub(super) fn leave_groups(&mut self, nodes: &BTreeSet<String>) {
        for group in &mut self.groups {
            group.nodes.retain(|node| !nodes.contains(node));
        }
        self.groups.retain(|group| !group.nodes.is_empty());
    }

    /// Makes the selected nodes, and the members of the selected subgraphs (dissolved), one new
    /// subgraph, its box at their centre. Returns its id.
    pub(super) fn group_selection(
        &mut self,
        selection: &BTreeSet<&str>,
        name: String,
    ) -> Result<String> {
        if !valid_text(&name) || self.groups.len() >= MAX_GROUPS {
            return Err(invalid("this subgraph cannot be made"));
        }
        let all = self.with_members(selection);
        let members: Vec<&Node> = self.nodes.iter().filter(|n| all.contains(&n.id)).collect();
        if members.is_empty() {
            return Err(invalid("select nodes to group"));
        }
        let count = members.len() as f32;
        let x = members.iter().map(|n| n.x).sum::<f32>() / count;
        let y = members.iter().map(|n| n.y).sum::<f32>() / count;
        let ids: Vec<String> = members.iter().map(|n| n.id.clone()).collect();
        self.groups
            .retain(|group| !selection.contains(group.id.as_str()));
        self.leave_groups(&all);
        let id = Uuid::new_v4().to_string();
        self.groups.push(Group {
            id: id.clone(),
            name,
            x,
            y,
            nodes: ids,
            macro_id: None,
        });
        Ok(id)
    }

    /// Dissolves the selected subgraphs; returns their members.
    pub(super) fn ungroup(&mut self, selection: &BTreeSet<&str>) -> Result<Vec<String>> {
        let members: Vec<String> = self
            .groups
            .iter()
            .filter(|group| selection.contains(group.id.as_str()))
            .flat_map(|group| group.nodes.iter().cloned())
            .collect();
        if members.is_empty() {
            return Err(invalid("select a subgraph to ungroup"));
        }
        self.groups
            .retain(|group| !selection.contains(group.id.as_str()));
        Ok(members)
    }

    /// Clears the macro link of the subgraphs of the macros not in `macros`.
    pub fn strip_dangling_links(&mut self, macros: &[Macro]) {
        for group in &mut self.groups {
            if group
                .macro_id
                .as_ref()
                .is_some_and(|id| !macros.iter().any(|m| m.id == *id))
            {
                group.macro_id = None;
            }
        }
    }

    /// What the canvas draws at the top level (`scope` is `None`), or inside the subgraph `scope`.
    pub fn view(&self, scope: Option<&str>, macros: &[Macro]) -> Result<ScopeView> {
        let Some(scope) = scope else {
            return Ok(self.top_view(macros));
        };
        let group = self
            .groups
            .iter()
            .find(|group| group.id == scope)
            .ok_or_else(|| invalid("the subgraph is missing"))?;
        let inside = |id: &str| group.nodes.iter().any(|member| member == id);
        let mut view = ScopeView {
            nodes: group.nodes.clone(),
            ..ScopeView::default()
        };
        let end = |item: &str, node: &str, port: Option<&str>| ViewEnd {
            item: item.to_owned(),
            node: node.to_owned(),
            port: port.map(str::to_owned),
        };
        for edge in &self.edges {
            if !inside(&edge.to) {
                continue;
            }
            let to = end(&edge.to, &edge.to, Some(&edge.input));
            if inside(&edge.from) {
                view.edges.push(ViewEdge {
                    from: end(&edge.from, &edge.from, None),
                    to,
                });
                continue;
            }
            let Some(source) = self.nodes.iter().find(|n| n.id == edge.from) else {
                continue;
            };
            let id = format!("inlet:{}", edge.from);
            if !view.inlets.iter().any(|inlet| inlet.id == id) {
                view.inlets.push(Inlet {
                    id: id.clone(),
                    source: edge.from.clone(),
                    name: kind_name(source.kind),
                    ty: source.kind.spec().output,
                });
            }
            view.edges.push(ViewEdge {
                from: end(&id, &edge.from, None),
                to,
            });
        }
        for member in &group.nodes {
            if self.leaves(group, member) {
                let id = format!("outlet:{member}");
                view.edges.push(ViewEdge {
                    from: end(member, member, None),
                    to: end(&id, member, None),
                });
                view.outlets.push(Outlet {
                    id,
                    node: member.clone(),
                });
            }
        }
        Ok(view)
    }

    /// Whether the output of the member `node` of `group` leaves it: it feeds a node outside, or
    /// is the output of the patch.
    fn leaves(&self, group: &Group, node: &str) -> bool {
        node == self.output
            || self
                .edges
                .iter()
                .any(|e| e.from == node && !group.nodes.contains(&e.to))
    }

    fn top_view(&self, macros: &[Macro]) -> ScopeView {
        let item_of = |node: &str| {
            self.group_of(node)
                .map_or_else(|| node.to_owned(), |group| group.id.clone())
        };
        let mut view = ScopeView {
            nodes: self
                .nodes
                .iter()
                .filter(|n| self.group_of(&n.id).is_none())
                .map(|n| n.id.clone())
                .collect(),
            ..ScopeView::default()
        };
        for edge in &self.edges {
            let (from, to) = (item_of(&edge.from), item_of(&edge.to));
            if from == to && self.group_of(&edge.from).is_some() {
                continue;
            }
            view.edges.push(ViewEdge {
                from: ViewEnd {
                    item: from,
                    node: edge.from.clone(),
                    port: None,
                },
                to: ViewEnd {
                    item: to,
                    node: edge.to.clone(),
                    port: Some(edge.input.clone()),
                },
            });
        }
        for group in &self.groups {
            view.groups.push(self.group_box(group, macros));
        }
        view
    }

    fn port(&self, node: &str, input: Option<&str>, name: &str) -> Option<Port> {
        let node = self.nodes.iter().find(|n| n.id == node)?;
        let ty = match input {
            Some(input) => node.kind.spec().inputs.iter().find(|p| p.name == input)?.ty,
            None => node.kind.spec().output,
        };
        Some(Port {
            node: node.id.clone(),
            input: input.map(str::to_owned),
            name: name.to_owned(),
            ty,
        })
    }

    fn group_box(&self, group: &Group, macros: &[Macro]) -> GroupBox {
        let inside = |id: &str| group.nodes.iter().any(|member| member == id);
        let linked = group
            .macro_id
            .as_ref()
            .and_then(|id| macros.iter().find(|m| m.id == *id));
        let (inputs, outputs) = if let Some(linked) = linked {
            let inputs: Vec<Port> = linked
                .inputs
                .iter()
                .filter_map(|input| {
                    let member = member_for(group, &input.node)?;
                    self.port(member, Some(&input.input), &input.name)
                })
                .collect();
            let output = member_for(group, &linked.output)
                .and_then(|member| self.port(member, None, &self.kind_name_of(member)));
            (inputs, output.into_iter().collect())
        } else {
            let mut inputs = Vec::new();
            for member in &group.nodes {
                let Some(node) = self.nodes.iter().find(|n| n.id == *member) else {
                    continue;
                };
                for input in node.kind.spec().inputs {
                    let wire = self
                        .edges
                        .iter()
                        .find(|e| e.to == *member && e.input == input.name);
                    let shown = match wire {
                        Some(wire) => !inside(&wire.from),
                        None => input.ty == ValueType::Image,
                    };
                    if shown {
                        inputs.extend(self.port(member, Some(input.name), input.name));
                    }
                }
            }
            let mut outputs: Vec<Port> = group
                .nodes
                .iter()
                .filter(|member| self.leaves(group, member))
                .filter_map(|member| self.port(member, None, &self.kind_name_of(member)))
                .collect();
            if outputs.is_empty() {
                outputs = group
                    .nodes
                    .iter()
                    .filter(|member| {
                        !self
                            .edges
                            .iter()
                            .any(|e| e.from == **member && inside(&e.to))
                    })
                    .filter_map(|member| self.port(member, None, &self.kind_name_of(member)))
                    .collect();
            }
            (inputs, outputs)
        };
        GroupBox {
            id: group.id.clone(),
            name: group.name.clone(),
            x: group.x,
            y: group.y,
            macro_tag: linked.map(|m| MacroTag {
                id: m.id.clone(),
                name: m.name.clone(),
                changed: m.differs(self, group),
            }),
            inputs,
            outputs,
            contains_output: inside(&self.output),
        }
    }

    fn kind_name_of(&self, node: &str) -> String {
        self.nodes
            .iter()
            .find(|n| n.id == node)
            .map(|n| kind_name(n.kind))
            .unwrap_or_default()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::{CanvasEdit, Edge, PatchKind};
    use super::*;

    pub fn node(id: &str, kind: NodeKind) -> Node {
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

    pub fn edge(from: &str, to: &str, input: &str) -> Edge {
        Edge {
            from: from.into(),
            to: to.into(),
            input: input.into(),
        }
    }

    /// `src -> a -> b -> tail`, with `t` into the radius of `a`; the output is `tail`.
    pub fn flat(kind: PatchKind, source: NodeKind) -> Patch {
        let mut nodes = vec![
            node("src", source),
            node("a", NodeKind::Circle),
            node("b", NodeKind::Rectangle),
            node("t", NodeKind::Time),
            node("tail", NodeKind::Tint),
        ];
        for (at, node) in nodes.iter_mut().enumerate() {
            node.x = at as f32 * 100.0;
        }
        Patch {
            id: "graph".into(),
            name: "Graph".into(),
            kind,
            duration: 10.0,
            nodes,
            edges: vec![
                edge("src", "a", "image"),
                edge("a", "b", "image"),
                edge("b", "tail", "image"),
                edge("t", "a", "radius"),
            ],
            output: "tail".into(),
            comments: Vec::new(),
            exposed: Vec::new(),
            groups: Vec::new(),
        }
    }

    pub fn fixture() -> Patch {
        flat(PatchKind::Generator, NodeKind::Color)
    }

    pub fn ids(patch: &Patch) -> Vec<String> {
        patch
            .order()
            .unwrap()
            .into_iter()
            .map(|n| n.id.clone())
            .collect()
    }

    /// The fixture with `a` and `b` grouped; returns it and the group's id.
    pub fn grouped() -> (Patch, String) {
        let result = fixture()
            .edit_canvas(
                vec!["a".into(), "b".into()],
                CanvasEdit::Group {
                    name: "Pair".into(),
                },
            )
            .unwrap();
        (result.patch.unwrap(), result.selected[0].clone())
    }

    #[test]
    fn grouping_and_ungrouping_keep_the_nodes_and_the_compiled_order() {
        let before = ids(&fixture());
        let (patch, group) = grouped();
        assert_eq!(ids(&patch), before);
        assert_eq!(patch.groups.len(), 1);
        assert_eq!(patch.groups[0].nodes, ["a", "b"]);
        assert_eq!((patch.groups[0].x, patch.groups[0].y), (150.0, 0.0));
        let result = patch.edit_canvas(vec![group], CanvasEdit::Ungroup).unwrap();
        assert_eq!(result.selected, ["a", "b"]);
        let patch = result.patch.unwrap();
        assert!(patch.groups.is_empty());
        assert_eq!(ids(&patch), before);
        assert_eq!(patch, fixture());
    }

    #[test]
    fn a_node_joins_one_group_and_an_emptied_group_goes() {
        let (patch, _) = grouped();
        let result = patch
            .edit_canvas(
                vec!["b".into(), "tail".into()],
                CanvasEdit::Group {
                    name: "Other".into(),
                },
            )
            .unwrap();
        let patch = result.patch.unwrap();
        assert_eq!(patch.groups[0].nodes, ["a"]);
        assert_eq!(patch.groups[1].nodes, ["b", "tail"]);
        let patch = patch
            .edit_canvas(
                vec!["a".into(), "b".into(), "tail".into()],
                CanvasEdit::Group { name: "All".into() },
            )
            .unwrap()
            .patch
            .unwrap();
        assert_eq!(patch.groups.len(), 1);
        assert!(
            fixture()
                .edit_canvas(vec![], CanvasEdit::Group { name: "x".into() })
                .is_err()
        );
    }

    #[test]
    fn validation_refuses_overlapping_empty_nested_and_clashing_groups() {
        let (patch, group) = grouped();
        patch.order().unwrap();
        let broken = |change: &dyn Fn(&mut Patch)| {
            let mut patch = patch.clone();
            change(&mut patch);
            patch.order().unwrap_err().to_string()
        };
        let copy = |patch: &mut Patch, id: &str, nodes: &[&str]| {
            let mut again = patch.groups[0].clone();
            again.id = id.into();
            again.nodes = nodes.iter().map(|n| (*n).into()).collect();
            patch.groups.push(again);
        };
        for error in [
            broken(&|p| copy(p, "g2", &["b", "tail"])),
            broken(&|p| copy(p, "g2", &[])),
            broken(&|p| copy(p, "g2", &["missing"])),
            broken(&|p| copy(p, "tail", &["tail"])),
            broken(&|p| copy(p, &group, &["tail"])),
            broken(&|p| p.groups[0].name = " ".into()),
            broken(&|p| p.groups[0].x = f32::NAN),
            broken(&|p| p.groups[0].id = "src".into()),
            broken(&|p| {
                p.comments.push(super::super::Comment {
                    id: group.clone(),
                    text: String::new(),
                    x: 0.0,
                    y: 0.0,
                });
            }),
            broken(&|p| {
                for at in 0..=MAX_GROUPS {
                    p.groups.push(Group {
                        id: format!("extra{at}"),
                        ..p.groups[0].clone()
                    });
                }
            }),
        ] {
            assert!(
                error.contains("subgraph") || error.contains("comment"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_group_moves_as_a_box_and_deleting_it_deletes_its_members() {
        let (patch, group) = grouped();
        let moved = patch
            .clone()
            .edit_canvas(
                vec![group.clone(), "src".into()],
                CanvasEdit::Move { dx: 10.0, dy: 5.0 },
            )
            .unwrap()
            .patch
            .unwrap();
        assert_eq!((moved.groups[0].x, moved.groups[0].y), (160.0, 5.0));
        let member = |p: &Patch, id: &str| p.nodes.iter().find(|n| n.id == id).map(|n| n.x);
        assert_eq!(member(&moved, "a"), member(&patch, "a"));
        assert_eq!(member(&moved, "src"), Some(10.0));
        let mut exposed = patch.clone();
        exposed.nodes.iter_mut().for_each(|n| {
            if n.id == "b" {
                n.values.insert("width".into(), 0.5);
            }
        });
        exposed.exposed.push(super::super::ExposedInput {
            node: "b".into(),
            input: "width".into(),
            name: "Width".into(),
            control: super::super::Control::Toggle,
        });
        let result = exposed
            .edit_canvas(vec![group], CanvasEdit::Delete)
            .unwrap()
            .patch
            .unwrap();
        assert!(result.groups.is_empty() && result.exposed.is_empty());
        assert_eq!(result.nodes.len(), 3);
        assert!(result.edges.is_empty());
        // A node deleted on its own leaves its group; the last one takes the group with it.
        let result = patch
            .edit_canvas(vec!["a".into()], CanvasEdit::Delete)
            .unwrap()
            .patch
            .unwrap();
        assert_eq!(result.groups[0].nodes, ["b"]);
        let result = result
            .edit_canvas(vec!["b".into()], CanvasEdit::Delete)
            .unwrap()
            .patch
            .unwrap();
        assert!(result.groups.is_empty());
    }

    #[test]
    fn copy_paste_and_duplicate_carry_the_group_under_new_ids() {
        let (patch, group) = grouped();
        let copied = patch
            .clone()
            .edit_canvas(vec![group.clone()], CanvasEdit::Copy)
            .unwrap()
            .clipboard
            .unwrap();
        let pasted = patch
            .clone()
            .edit_canvas(
                vec![],
                CanvasEdit::Paste {
                    clipboard: copied,
                    x: 500.0,
                    y: 300.0,
                },
            )
            .unwrap();
        let [new] = &pasted.selected[..] else {
            panic!("the box is selected");
        };
        let result = pasted.patch.unwrap();
        assert_eq!(result.groups.len(), 2);
        let copy = &result.groups[1];
        assert_eq!((&copy.id, copy.x, copy.y), (new, 500.0, 300.0));
        assert!(copy.nodes.iter().all(|n| !["a", "b"].contains(&n.as_str())));
        let inner = |p: &Patch, id: &str| p.nodes.iter().find(|n| n.id == id).map(|n| n.x);
        assert_eq!(inner(&result, &copy.nodes[0]), inner(&result, "a"));
        // The wire between the two members came along; the wires to outside did not.
        assert!(
            result
                .edges
                .contains(&edge(&copy.nodes[0], &copy.nodes[1], "image"))
        );
        assert_eq!(result.edges.len(), patch.edges.len() + 1);
        let twice = patch
            .edit_canvas(vec![group], CanvasEdit::Duplicate)
            .unwrap();
        assert_eq!(twice.patch.unwrap().groups.len(), 2);
    }

    #[test]
    fn rename_and_unlink_change_only_the_box() {
        let (patch, group) = grouped();
        let patch = patch
            .edit_canvas(
                vec![],
                CanvasEdit::RenameGroup {
                    group: group.clone(),
                    name: "Renamed".into(),
                },
            )
            .unwrap()
            .patch
            .unwrap();
        assert_eq!(patch.groups[0].name, "Renamed");
        assert!(
            patch
                .clone()
                .edit_canvas(
                    vec![],
                    CanvasEdit::RenameGroup {
                        group: group.clone(),
                        name: String::new()
                    }
                )
                .is_err()
        );
        let mut linked = patch;
        linked.groups[0].macro_id = Some("m".into());
        let linked = linked
            .edit_canvas(vec![], CanvasEdit::Unlink { group })
            .unwrap()
            .patch
            .unwrap();
        assert_eq!(linked.groups[0].macro_id, None);
    }

    #[test]
    fn the_top_level_view_shows_boxes_with_ports_and_remapped_wires() {
        let (patch, group) = grouped();
        let view = patch.view(None, &[]).unwrap();
        assert_eq!(view.nodes, ["src", "t", "tail"]);
        let [boxed] = &view.groups[..] else {
            panic!("one box");
        };
        assert_eq!(
            (boxed.id.as_str(), boxed.contains_output),
            (group.as_str(), false)
        );
        let inputs: Vec<_> = boxed
            .inputs
            .iter()
            .map(|p| (p.node.as_str(), p.input.as_deref().unwrap()))
            .collect();
        assert_eq!(inputs, [("a", "image"), ("a", "radius")]);
        let outputs: Vec<_> = boxed.outputs.iter().map(|p| p.node.as_str()).collect();
        assert_eq!(outputs, ["b"]);
        assert_eq!(view.edges.len(), 3, "the wire inside the box is left out");
        let into = view
            .edges
            .iter()
            .find(|e| e.to.node == "a" && e.to.port.as_deref() == Some("image"))
            .unwrap();
        assert_eq!(
            (into.from.item.as_str(), into.to.item.as_str()),
            ("src", group.as_str())
        );
        let out = view.edges.iter().find(|e| e.to.item == "tail").unwrap();
        assert_eq!(
            (out.from.item.as_str(), out.from.node.as_str()),
            (group.as_str(), "b")
        );
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["groups"][0]["containsOutput"], false);
        assert!(json["groups"][0]["macro"].is_null());
    }

    #[test]
    fn a_plain_box_lists_unwired_image_inputs_and_sink_outputs() {
        let mut patch = fixture();
        patch.edges.retain(|e| e.from != "src");
        patch.groups.push(Group {
            id: "g".into(),
            name: "Tail".into(),
            x: 0.0,
            y: 0.0,
            nodes: vec!["a".into(), "tail".into(), "b".into()],
            macro_id: None,
        });
        let boxed = &patch.view(None, &[]).unwrap().groups[0];
        let inputs: Vec<_> = boxed
            .inputs
            .iter()
            .map(|p| (p.node.as_str(), p.input.as_deref().unwrap()))
            .collect();
        assert_eq!(inputs, [("a", "image"), ("a", "radius")]);
        // The patch output is a member, so it is the output; with no output, the sinks.
        assert!(boxed.contains_output);
        assert_eq!(boxed.outputs.len(), 1);
        patch.groups[0].nodes.retain(|n| n != "tail");
        patch.output = "src".into();
        assert_eq!(patch.view(None, &[]).unwrap().groups[0].outputs.len(), 1);
        patch.edges.retain(|e| e.to != "tail");
        assert_eq!(
            patch.view(None, &[]).unwrap().groups[0].outputs[0].node,
            "b"
        );
    }

    #[test]
    fn the_view_inside_a_group_has_inlets_outlets_and_the_wires_to_them() {
        let (patch, group) = grouped();
        let view = patch.view(Some(&group), &[]).unwrap();
        assert_eq!(view.nodes, ["a", "b"]);
        let inlets: Vec<_> = view
            .inlets
            .iter()
            .map(|i| (i.id.as_str(), i.source.as_str()))
            .collect();
        assert_eq!(inlets, [("inlet:src", "src"), ("inlet:t", "t")]);
        assert_eq!(view.inlets[0].name, "color");
        assert_eq!(view.inlets[1].ty, ValueType::Scalar);
        let outlets: Vec<_> = view
            .outlets
            .iter()
            .map(|o| (o.id.as_str(), o.node.as_str()))
            .collect();
        assert_eq!(outlets, [("outlet:b", "b")]);
        assert_eq!(view.edges.len(), 4);
        assert!(view.edges.iter().any(|e| e.from.item == "inlet:t"
            && e.to.item == "a"
            && e.to.port.as_deref() == Some("radius")));
        assert!(
            view.edges
                .iter()
                .any(|e| e.from.item == "a" && e.to.item == "b")
        );
        assert!(
            view.edges
                .iter()
                .any(|e| e.from.item == "b" && e.to.item == "outlet:b")
        );
        assert!(patch.view(Some("missing"), &[]).is_err());
    }

    #[test]
    fn old_files_have_no_groups_and_a_patch_without_any_writes_none() {
        let json = serde_json::to_string(&fixture()).unwrap();
        assert!(!json.contains("groups"));
        let patch: Patch = serde_json::from_str(&json).unwrap();
        assert!(patch.groups.is_empty());
        let (grouped, _) = grouped();
        let back: Patch = serde_json::from_str(&serde_json::to_string(&grouped).unwrap()).unwrap();
        assert_eq!(back, grouped);
    }
}
