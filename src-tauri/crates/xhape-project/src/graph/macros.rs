//! Macros: reusable subgraphs of the project's graph library. A patch holds a linked copy of one as
//! a subgraph whose nodes stand for the macro's: the member for macro node `L` has the id `L` (the
//! subgraph the macro was made from) or `{group}~{L}` (a copy inserted later), so an update keeps
//! the ids and with them every control, clip value and mapping that names them.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::edit::wireable;
use super::groups::{Group, kind_name};
use super::{
    BTreeMap, BTreeSet, Edge, ExposedInput, Library, MAX_GROUPS, MAX_MACROS, MAX_NODES, Node,
    Patch, invalid, valid_text,
};
use crate::Result;

/// A reusable subgraph of the project's graph library.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Macro {
    pub id: String,
    pub name: String,
    /// Its nodes, with ids of its own.
    pub nodes: Vec<Node>,
    /// The wires between its nodes.
    pub edges: Vec<Edge>,
    /// The inputs it takes from outside.
    pub inputs: Vec<MacroInput>,
    /// The node whose picture or number leaves it.
    pub output: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct MacroInput {
    pub node: String,
    pub input: String,
    pub name: String,
}

/// The member of `group` that stands for the macro node `local`.
pub(super) fn member_for<'a>(group: &'a Group, local: &str) -> Option<&'a str> {
    let linked = format!("{}~{local}", group.id);
    group
        .nodes
        .iter()
        .find(|member| **member == linked)
        .or_else(|| group.nodes.iter().find(|member| *member == local))
        .map(String::as_str)
}

impl Macro {
    /// The macro node that `member` of `group` stands for.
    fn local_of(&self, group: &Group, member: &str) -> Option<&str> {
        self.nodes
            .iter()
            .find(|n| member_for(group, &n.id) == Some(member))
            .map(|n| n.id.as_str())
    }

    pub(super) fn check(&self) -> Result<()> {
        let bad = |why: &str| invalid(format!("invalid graph macro {}: {why}", self.name));
        if !valid_text(&self.id)
            || !valid_text(&self.name)
            || self.nodes.is_empty()
            || self.nodes.len() > MAX_NODES
            || self.edges.len() > MAX_NODES * 5
            || self.inputs.len() > MAX_NODES * 5
        {
            return Err(bad("identity or size"));
        }
        let mut nodes = BTreeMap::new();
        for node in &self.nodes {
            if !node.is_sound() || nodes.insert(node.id.as_str(), node).is_some() {
                return Err(bad(&format!("node {}", node.id)));
            }
            node.check_content()?;
        }
        let mut fed = BTreeSet::new();
        let mut order = BTreeMap::new();
        for edge in &self.edges {
            let (from, to) = (nodes.get(edge.from.as_str()), nodes.get(edge.to.as_str()));
            let dest =
                to.and_then(|to| to.kind.spec().inputs.iter().find(|p| p.name == edge.input));
            let fits = from.zip(to).zip(dest).is_some_and(|((from, to), dest)| {
                from.kind.spec().output == dest.ty && wireable(to.kind, dest.name)
            });
            if !fits || !fed.insert((edge.to.as_str(), edge.input.as_str())) {
                return Err(bad("a wire"));
            }
            order
                .entry(edge.to.as_str())
                .or_insert_with(Vec::new)
                .push(edge.from.as_str());
        }
        // Loops: a node is done once everything it reads is.
        let mut done = BTreeSet::new();
        while done.len() < nodes.len() {
            let before = done.len();
            for id in nodes.keys() {
                if order
                    .get(id)
                    .is_none_or(|from| from.iter().all(|from| done.contains(from)))
                {
                    done.insert(*id);
                }
            }
            if done.len() == before {
                return Err(bad("it loops"));
            }
        }
        if !nodes.contains_key(self.output.as_str()) {
            return Err(bad("its output"));
        }
        let mut taken = BTreeSet::new();
        let mut names = BTreeSet::new();
        for input in &self.inputs {
            let exists = nodes.get(input.node.as_str()).is_some_and(|node| {
                node.kind
                    .spec()
                    .inputs
                    .iter()
                    .any(|p| p.name == input.input && wireable(node.kind, p.name))
            });
            if !exists
                || fed.contains(&(input.node.as_str(), input.input.as_str()))
                || !taken.insert((input.node.as_str(), input.input.as_str()))
                || !valid_text(&input.name)
                || !names.insert(input.name.as_str())
            {
                return Err(bad(&format!("input {}", input.name)));
            }
        }
        Ok(())
    }

    /// Whether the copy `group` of this macro in `patch` differs from it in its nodes, values or
    /// wires. The values of the copy's exposed inputs are its own and do not count.
    pub(super) fn differs(&self, patch: &Patch, group: &Group) -> bool {
        if group.nodes.len() != self.nodes.len() {
            return true;
        }
        for local in &self.nodes {
            let node = member_for(group, &local.id)
                .and_then(|member| patch.nodes.iter().find(|n| n.id == member));
            let Some(node) = node else {
                return true;
            };
            let exposed = |name: &String| {
                patch
                    .exposed
                    .iter()
                    .any(|f| f.node == node.id && f.input == *name)
            };
            let values = |node: &Node| -> Vec<(String, u32)> {
                node.values
                    .iter()
                    .filter(|(name, _)| !exposed(name))
                    .map(|(name, value)| (name.clone(), value.to_bits()))
                    .collect()
            };
            if node.kind != local.kind
                || node.code != local.code
                || node.media != local.media
                || values(node) != values(local)
            {
                return true;
            }
        }
        let copy: BTreeSet<_> = patch
            .edges
            .iter()
            .filter(|e| group.nodes.contains(&e.from) && group.nodes.contains(&e.to))
            .filter_map(|e| {
                Some((
                    self.local_of(group, &e.from)?,
                    self.local_of(group, &e.to)?,
                    e.input.as_str(),
                ))
            })
            .collect();
        let own: BTreeSet<_> = self
            .edges
            .iter()
            .map(|e| (e.from.as_str(), e.to.as_str(), e.input.as_str()))
            .collect();
        copy != own
    }

    /// The macro that the subgraph `group` of `patch` makes, or updates when `existing`.
    fn from_group(
        patch: &Patch,
        group: &Group,
        existing: Option<&Macro>,
        id: String,
        name: String,
    ) -> Result<Macro> {
        let local = |member: &str| -> String {
            match existing {
                Some(_) => member
                    .strip_prefix(&format!("{}~", group.id))
                    .unwrap_or(member)
                    .to_owned(),
                None => member.to_owned(),
            }
        };
        let inside = |id: &str| group.nodes.contains(&id.to_owned());
        let mut nodes = Vec::new();
        for member in &group.nodes {
            let mut node = patch
                .nodes
                .iter()
                .find(|n| n.id == *member)
                .cloned()
                .ok_or_else(|| invalid("the subgraph has a missing node"))?;
            node.id = local(member);
            nodes.push(node);
        }
        let edges: Vec<Edge> = patch
            .edges
            .iter()
            .filter(|e| inside(&e.from) && inside(&e.to))
            .map(|e| Edge {
                from: local(&e.from),
                to: local(&e.to),
                input: e.input.clone(),
            })
            .collect();
        let mut inputs: Vec<MacroInput> = existing
            .map(|m| m.inputs.clone())
            .unwrap_or_default()
            .into_iter()
            .filter(|input| {
                nodes.iter().any(|n| n.id == input.node)
                    && !edges
                        .iter()
                        .any(|e| e.to == input.node && e.input == input.input)
            })
            .collect();
        for edge in patch
            .edges
            .iter()
            .filter(|e| inside(&e.to) && !inside(&e.from))
        {
            let node = local(&edge.to);
            if inputs
                .iter()
                .any(|i| i.node == node && i.input == edge.input)
            {
                continue;
            }
            let mut name = edge.input.clone();
            let mut number = 2;
            while inputs.iter().any(|i| i.name == name) {
                name = format!("{}{number}", edge.input);
                number += 1;
            }
            inputs.push(MacroInput {
                node,
                input: edge.input.clone(),
                name,
            });
        }
        let outputs: Vec<&String> = group
            .nodes
            .iter()
            .filter(|member| {
                **member == patch.output
                    || patch
                        .edges
                        .iter()
                        .any(|e| e.from == **member && !inside(&e.to))
            })
            .collect();
        let output = match (outputs.as_slice(), existing) {
            ([one], _) => local(one),
            ([], Some(m)) if nodes.iter().any(|n| n.id == m.output) => m.output.clone(),
            _ => return Err(invalid("a macro has one output")),
        };
        let made = Macro {
            id,
            name,
            nodes,
            edges,
            inputs,
            output,
        };
        made.check()?;
        Ok(made)
    }
}

impl Patch {
    /// Whether this patch's kind takes every node of `m`.
    fn takes(&self, m: &Macro) -> Result<()> {
        match m.nodes.iter().find(|node| {
            let kinds = node.kind.spec().patch_kinds;
            !kinds.is_empty() && !kinds.contains(&self.kind)
        }) {
            Some(node) => Err(invalid(format!(
                "this graph cannot use the {} node of the macro",
                kind_name(node.kind)
            ))),
            None => Ok(()),
        }
    }

    /// Adds a linked copy of `m` as a new subgraph with its box at the point; returns its id.
    pub(super) fn insert_macro(&mut self, m: &Macro, x: f32, y: f32) -> Result<String> {
        self.takes(m)?;
        if self.nodes.len() + m.nodes.len() > MAX_NODES || self.groups.len() >= MAX_GROUPS {
            return Err(invalid("too many nodes in the graph"));
        }
        let id = Uuid::new_v4().to_string();
        let own = |local: &str| format!("{id}~{local}");
        let mut members = Vec::new();
        for node in &m.nodes {
            members.push(own(&node.id));
            self.nodes.push(Node {
                id: own(&node.id),
                ..node.clone()
            });
        }
        self.edges.extend(m.edges.iter().map(|e| Edge {
            from: own(&e.from),
            to: own(&e.to),
            input: e.input.clone(),
        }));
        self.groups.push(Group {
            id: id.clone(),
            name: m.name.clone(),
            x,
            y,
            nodes: members,
            macro_id: Some(m.id.clone()),
        });
        Ok(id)
    }

    /// Brings every linked copy of `m` in this patch up to date with it, keeping what it can of
    /// the copy's wires to the rest of the graph and of its exposed inputs. The patch is left as
    /// it was when this fails.
    pub fn sync_macro(&mut self, m: &Macro) -> Result<()> {
        let linked: Vec<String> = self
            .groups
            .iter()
            .filter(|g| g.macro_id.as_deref() == Some(&m.id))
            .map(|g| g.id.clone())
            .collect();
        if linked.is_empty() {
            return Ok(());
        }
        self.takes(m)?;
        let mut work = self.clone();
        for group in linked {
            work.sync_group(&group, m)?;
        }
        *self = work;
        Ok(())
    }

    fn sync_group(&mut self, group: &str, m: &Macro) -> Result<()> {
        let at = self
            .groups
            .iter()
            .position(|g| g.id == group)
            .ok_or_else(|| invalid("the subgraph is missing"))?;
        let group = self.groups[at].clone();
        // The id each macro node has here: the member that stands for it, or a new one.
        let ids: BTreeMap<&str, String> = m
            .nodes
            .iter()
            .map(|n| {
                let id = member_for(&group, &n.id)
                    .map_or_else(|| format!("{}~{}", group.id, n.id), str::to_owned);
                (n.id.as_str(), id)
            })
            .collect();
        let old: BTreeSet<&str> = group.nodes.iter().map(String::as_str).collect();
        let new: BTreeSet<&str> = ids.values().map(String::as_str).collect();
        let output = &ids[m.output.as_str()];
        let boundary: Vec<Edge> = self
            .edges
            .iter()
            .filter(|e| old.contains(e.from.as_str()) != old.contains(e.to.as_str()))
            .cloned()
            .collect();
        let values: BTreeMap<(String, String), f32> = self
            .nodes
            .iter()
            .filter(|n| old.contains(n.id.as_str()))
            .flat_map(|n| {
                n.values
                    .iter()
                    .map(|(input, value)| ((n.id.clone(), input.clone()), *value))
            })
            .collect();
        let fields: Vec<ExposedInput> = self
            .exposed
            .iter()
            .filter(|f| old.contains(f.node.as_str()))
            .cloned()
            .collect();
        let was_output = old.contains(self.output.as_str());
        self.edges
            .retain(|e| !old.contains(e.from.as_str()) && !old.contains(e.to.as_str()));
        self.nodes.retain(|n| !old.contains(n.id.as_str()));
        self.exposed.retain(|f| !old.contains(f.node.as_str()));
        for local in &m.nodes {
            self.nodes.push(Node {
                id: ids[local.id.as_str()].clone(),
                ..local.clone()
            });
        }
        self.edges.extend(m.edges.iter().map(|e| Edge {
            from: ids[e.from.as_str()].clone(),
            to: ids[e.to.as_str()].clone(),
            input: e.input.clone(),
        }));
        // The wires to the rest of the graph that still have a port to go to.
        for edge in boundary {
            let incoming = new.contains(edge.to.as_str()) && !old.contains(edge.from.as_str());
            let outgoing = edge.from == *output && !old.contains(edge.to.as_str());
            let kept = if incoming {
                m.inputs
                    .iter()
                    .any(|i| ids[i.node.as_str()] == edge.to && i.input == edge.input)
                    && self.wire_fits(&edge)
            } else {
                outgoing && self.wire_fits(&edge)
            };
            if kept {
                self.edges.push(edge);
            }
        }
        for field in fields {
            let fed = self
                .edges
                .iter()
                .any(|e| e.to == field.node && e.input == field.input);
            let Some(node) = self.nodes.iter_mut().find(|n| n.id == field.node) else {
                continue;
            };
            let numeric = node
                .kind
                .spec()
                .inputs
                .iter()
                .any(|p| p.name == field.input && p.default.is_some());
            if fed || !numeric {
                continue;
            }
            let value = values
                .get(&(field.node.clone(), field.input.clone()))
                .copied()
                .or_else(|| node.values.get(&field.input).copied())
                .unwrap_or_default();
            node.values.insert(field.input.clone(), field.fit(value));
            self.exposed.push(field);
        }
        if was_output && !new.contains(self.output.as_str()) {
            self.output.clone_from(output);
        }
        self.groups[at].nodes = m.nodes.iter().map(|n| ids[n.id.as_str()].clone()).collect();
        if self.nodes.len() > MAX_NODES {
            return Err(invalid("too many nodes in the graph"));
        }
        Ok(())
    }

    /// Whether the wire joins two nodes of this patch through an input of the type it carries.
    fn wire_fits(&self, edge: &Edge) -> bool {
        let from = self.nodes.iter().find(|n| n.id == edge.from);
        let to = self.nodes.iter().find(|n| n.id == edge.to);
        from.zip(to).is_some_and(|(from, to)| {
            to.kind
                .spec()
                .inputs
                .iter()
                .find(|p| p.name == edge.input)
                .is_some_and(|p| p.ty == from.kind.spec().output && wireable(to.kind, p.name))
        })
    }
}

impl Library {
    /// Makes the subgraph `group` of the draft a linked copy of a macro: a new one named `name`,
    /// or the one it is linked to, which is then updated. Every linked copy, in the draft and in
    /// the saved graphs, is brought up to date; that is refused when it would break a saved graph.
    pub fn save_macro(&mut self, draft: &mut Patch, group: &str, name: String) -> Result<()> {
        let found = draft
            .groups
            .iter()
            .find(|g| g.id == group)
            .ok_or_else(|| invalid("the subgraph is missing"))?;
        let existing = found
            .macro_id
            .as_ref()
            .and_then(|id| self.macros.iter().find(|m| m.id == *id));
        let (id, name) = existing.map_or_else(
            || (Uuid::new_v4().to_string(), name),
            |m| (m.id.clone(), m.name.clone()),
        );
        if existing.is_none() && self.macros.len() >= MAX_MACROS {
            return Err(invalid("too many graph macros"));
        }
        let made = Macro::from_group(draft, found, existing, id.clone(), name)?;
        match self.macros.iter_mut().find(|m| m.id == id) {
            Some(slot) => *slot = made.clone(),
            None => self.macros.push(made.clone()),
        }
        if let Some(found) = draft.groups.iter_mut().find(|g| g.id == group) {
            found.macro_id = Some(id);
        }
        draft.sync_macro(&made)?;
        self.sync_patches(&made)
    }

    /// Brings the copies of `m` in the saved graphs up to date.
    fn sync_patches(&mut self, m: &Macro) -> Result<()> {
        for patch in &mut self.patches {
            let mut synced = patch.clone();
            let named = |why| {
                invalid(format!(
                    "the macro would break the graph {}: {why}",
                    patch.name
                ))
            };
            synced.sync_macro(m).map_err(named)?;
            if synced == *patch {
                continue;
            }
            synced.order().map_err(named)?;
            *patch = synced;
        }
        Ok(())
    }

    pub fn rename_macro(&mut self, id: &str, name: String) -> Result<()> {
        if !valid_text(&name) {
            return Err(invalid("invalid graph macro name"));
        }
        self.macros
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or_else(|| invalid("the macro is missing"))?
            .name = name;
        Ok(())
    }

    /// Removes a macro; its copies stay as plain subgraphs.
    pub fn remove_macro(&mut self, id: &str) -> Result<()> {
        if !self.macros.iter().any(|m| m.id == id) {
            return Err(invalid("the macro is missing"));
        }
        self.macros.retain(|m| m.id != id);
        for group in self.patches.iter_mut().flat_map(|p| &mut p.groups) {
            if group.macro_id.as_deref() == Some(id) {
                group.macro_id = None;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::groups::tests::{edge, fixture, flat, grouped, ids, node};
    use super::super::{CanvasEdit, Control, NodeKind, PatchKind};
    use super::*;

    /// The grouped fixture saved as a macro.
    fn saved() -> (Library, Patch, String) {
        let (mut draft, group) = grouped();
        let mut library = Library::default();
        library
            .save_macro(&mut draft, &group, "Pair".into())
            .unwrap();
        (library, draft, group)
    }

    /// A graph of its own that holds a copy of the macro, wired to a source and to the output.
    fn with_copy(library: &Library, kind: PatchKind, source: NodeKind) -> (Patch, String) {
        let mut patch = Patch {
            nodes: vec![node("src", source), node("tail", NodeKind::Tint)],
            edges: Vec::new(),
            output: "tail".into(),
            id: "other".into(),
            name: "Other".into(),
            ..flat(kind, source)
        };
        let result = patch
            .clone()
            .edit_canvas_with(
                vec![],
                CanvasEdit::InsertMacro {
                    r#macro: library.macros[0].id.clone(),
                    x: 40.0,
                    y: 50.0,
                },
                &library.macros,
            )
            .unwrap();
        patch = result.patch.unwrap();
        let group = result.selected[0].clone();
        patch
            .edges
            .push(edge("src", &format!("{group}~a"), "image"));
        patch
            .edges
            .push(edge(&format!("{group}~b"), "tail", "image"));
        (patch, group)
    }

    #[test]
    fn a_macro_from_a_group_takes_its_inputs_and_its_one_output() {
        let (library, draft, group) = saved();
        let made = &library.macros[0];
        assert_eq!(made.name, "Pair");
        assert_eq!(made.output, "b");
        let inputs: Vec<_> = made
            .inputs
            .iter()
            .map(|i| (&i.node[..], &i.input[..], &i.name[..]))
            .collect();
        assert_eq!(inputs, [("a", "image", "image"), ("a", "radius", "radius")]);
        assert_eq!(made.edges, [edge("a", "b", "image")]);
        let ids: Vec<_> = made.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        // The group became a linked copy without renaming anything.
        assert_eq!(draft.groups[0].macro_id.as_deref(), Some(made.id.as_str()));
        assert_eq!(draft.groups[0].nodes, ["a", "b"]);
        assert_eq!(draft.groups[0].id, group);
        library.validate().unwrap();
        let view = draft.view(None, &library.macros).unwrap();
        let tag = view.groups[0].macro_tag.as_ref().unwrap();
        assert_eq!((tag.name.as_str(), tag.changed), ("Pair", false));
    }

    #[test]
    fn a_macro_has_one_output_and_a_name_per_input() {
        let (mut draft, group) = grouped();
        draft.edges.push(edge("a", "tail", "image"));
        // `a` and `b` both leave the group now.
        draft.edges.retain(|e| !(e.from == "b" && e.to == "tail"));
        draft.edges.push(edge("b", "tail", "image"));
        let error = Library::default()
            .save_macro(&mut draft, &group, "Pair".into())
            .unwrap_err();
        assert!(error.to_string().contains("one output"), "{error}");
        let (mut draft, group) = grouped();
        draft.edges.retain(|e| e.to != "tail");
        draft.output = "src".into();
        assert!(
            Library::default()
                .save_macro(&mut draft, &group, "x".into())
                .is_err()
        );
        // Two inputs of one name get a number.
        let (mut draft, group) = grouped();
        draft.nodes.push(node("c", NodeKind::Rings));
        draft.edges.push(edge("src", "c", "a"));
        draft.nodes.push(node("src2", NodeKind::Color));
        draft.edges.push(edge("src2", "b", "image"));
        draft.edges.retain(|e| !(e.from == "a" && e.to == "b"));
        draft.groups[0].nodes.push("c".into());
        draft.edges.push(edge("c", "tail", "image"));
        draft.edges.retain(|e| !(e.from == "b" && e.to == "tail"));
        draft.nodes.push(node("sink", NodeKind::Circle));
        draft.edges.push(edge("b", "sink", "image"));
        // Outputs are `c` and `b` now: refused; unwire `b` to leave a single output.
        draft.edges.retain(|e| e.from != "b");
        let mut library = Library::default();
        library
            .save_macro(&mut draft, &group, "Wide".into())
            .unwrap();
        let names: Vec<_> = library.macros[0]
            .inputs
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(names, ["image", "radius", "a", "image2"]);
    }

    #[test]
    fn an_inserted_copy_keeps_ids_that_tie_it_to_the_macro_and_obeys_the_node_limit() {
        let (library, _, _) = saved();
        let (patch, group) = with_copy(&library, PatchKind::Generator, NodeKind::Color);
        let copy = patch.groups.iter().find(|g| g.id == group).unwrap();
        assert_eq!(copy.nodes, [format!("{group}~a"), format!("{group}~b")]);
        assert_eq!(
            copy.macro_id.as_deref(),
            Some(library.macros[0].id.as_str())
        );
        assert_eq!((copy.x, copy.y), (40.0, 50.0));
        assert!(
            patch
                .edges
                .contains(&edge(&format!("{group}~a"), &format!("{group}~b"), "image"))
        );
        patch.order().unwrap();
        let view = patch.view(None, &library.macros).unwrap();
        assert_eq!(
            view.groups[0].inputs.len(),
            2,
            "the macro's inputs, wired or not"
        );
        assert_eq!(view.groups[0].outputs[0].node, format!("{group}~b"));
        // A graph that cannot take two more nodes refuses it.
        let mut full = fixture();
        for at in 0..MAX_NODES - 5 + 1 {
            full.nodes.push(node(&format!("pad{at}"), NodeKind::Scalar));
        }
        let insert = CanvasEdit::InsertMacro {
            r#macro: library.macros[0].id.clone(),
            x: 0.0,
            y: 0.0,
        };
        let error = full
            .edit_canvas_with(vec![], insert, &library.macros)
            .unwrap_err();
        assert!(error.to_string().contains("too many nodes"), "{error}");
        let insert = CanvasEdit::InsertMacro {
            r#macro: "nope".into(),
            x: 0.0,
            y: 0.0,
        };
        assert!(
            fixture()
                .edit_canvas_with(vec![], insert, &library.macros)
                .is_err()
        );
    }

    #[test]
    fn updating_a_macro_resyncs_copies_keeping_ids_exposed_inputs_and_boundary_wires() {
        let (mut library, mut draft, group) = saved();
        let (mut other, copy) = with_copy(&library, PatchKind::Generator, NodeKind::Color);
        let (a, b) = (format!("{copy}~a"), format!("{copy}~b"));
        other
            .nodes
            .iter_mut()
            .find(|n| n.id == a)
            .unwrap()
            .values
            .insert("radius".into(), 0.3);
        other.exposed.push(ExposedInput {
            node: a.clone(),
            input: "radius".into(),
            name: "Size".into(),
            control: Control::Number { min: 0.0, max: 1.0 },
        });
        library.patches.push(other);
        library.validate().unwrap();
        assert!(
            !draft.view(None, &library.macros).unwrap().groups[0]
                .macro_tag
                .as_ref()
                .unwrap()
                .changed
        );
        // Change the macro from its source copy: a value, and a node more inside the group.
        draft
            .nodes
            .iter_mut()
            .find(|n| n.id == "b")
            .unwrap()
            .values
            .insert("width".into(), 0.9);
        draft.nodes.push(node("extra", NodeKind::Over));
        draft.edges.push(edge("a", "extra", "a"));
        draft.groups[0].nodes.push("extra".into());
        assert!(
            draft.view(None, &library.macros).unwrap().groups[0]
                .macro_tag
                .as_ref()
                .unwrap()
                .changed
        );
        let before = library.macros[0].id.clone();
        library
            .save_macro(&mut draft, &group, "ignored".into())
            .unwrap();
        assert_eq!(library.macros.len(), 1);
        assert_eq!(
            (
                library.macros[0].id.as_str(),
                library.macros[0].name.as_str()
            ),
            (before.as_str(), "Pair")
        );
        assert_eq!(library.macros[0].nodes.len(), 3);
        assert!(
            !draft.view(None, &library.macros).unwrap().groups[0]
                .macro_tag
                .as_ref()
                .unwrap()
                .changed
        );
        let synced = &library.patches[0];
        synced.order().unwrap();
        let ids: Vec<_> = synced.nodes.iter().map(|n| n.id.clone()).collect();
        assert!(ids.contains(&a) && ids.contains(&b) && ids.contains(&format!("{copy}~extra")));
        let value = |id: &str, input: &str| {
            synced
                .nodes
                .iter()
                .find(|n| n.id == id)
                .unwrap()
                .values
                .get(input)
                .copied()
        };
        assert_eq!(value(&b, "width"), Some(0.9));
        assert_eq!(
            value(&a, "radius"),
            Some(0.3),
            "an exposed input keeps the copy's own value"
        );
        assert_eq!(synced.exposed.len(), 1);
        assert_eq!(synced.exposed[0].key(), format!("{a}.radius"));
        assert!(synced.edges.contains(&edge("src", &a, "image")));
        assert!(synced.edges.contains(&edge(&b, "tail", "image")));
        assert!(
            synced
                .edges
                .contains(&edge(&a, &format!("{copy}~extra"), "a"))
        );
        assert_eq!(synced.groups[0].nodes.len(), 3);
        // The draft is the same copy as before, with its ids untouched.
        assert_eq!(ids_of(&draft), ["a", "b", "extra"]);
        assert!(draft.edges.contains(&edge("src", "a", "image")));
        assert!(draft.edges.contains(&edge("b", "tail", "image")));
    }

    fn ids_of(patch: &Patch) -> Vec<&str> {
        patch.groups[0].nodes.iter().map(String::as_str).collect()
    }

    #[test]
    fn an_update_that_would_break_a_graph_is_refused_naming_it() {
        let (mut library, mut draft, group) = saved();
        let (other, _) = with_copy(&library, PatchKind::Effect, NodeKind::InputA);
        library.patches.push(other);
        library.validate().unwrap();
        // A media node is fine in the macro, but not in an effect graph.
        draft.nodes.push(node("media", NodeKind::Media));
        draft.groups[0].nodes.push("media".into());
        let error = library
            .save_macro(&mut draft, &group, "x".into())
            .unwrap_err();
        let error = error.to_string();
        assert!(
            error.contains("Other") && error.contains("media"),
            "{error}"
        );
        // Inserting it into that kind of graph fails the same way.
        let mut copy = library.clone();
        copy.macros[0] = Macro::from_group(
            &draft,
            &draft.groups[0],
            Some(&library.macros[0]),
            library.macros[0].id.clone(),
            "Pair".into(),
        )
        .unwrap();
        let insert = CanvasEdit::InsertMacro {
            r#macro: copy.macros[0].id.clone(),
            x: 0.0,
            y: 0.0,
        };
        let effect = flat(PatchKind::Effect, NodeKind::InputA);
        assert!(
            effect
                .edit_canvas_with(vec![], insert, &copy.macros)
                .is_err()
        );
    }

    #[test]
    fn removing_a_macro_unlinks_its_copies_and_a_dangling_link_is_stripped() {
        let (mut library, _, _) = saved();
        let (other, _) = with_copy(&library, PatchKind::Generator, NodeKind::Color);
        let macros = library.macros.clone();
        let mut dangling = other.clone();
        dangling.strip_dangling_links(&[]);
        assert_eq!(dangling.groups[0].macro_id, None);
        let mut kept = other.clone();
        kept.strip_dangling_links(&macros);
        assert!(kept.groups[0].macro_id.is_some());
        library.patches.push(other);
        library.remove_macro(&macros[0].id).unwrap();
        assert!(library.macros.is_empty());
        assert_eq!(library.patches[0].groups[0].macro_id, None);
        assert_eq!(library.patches[0].groups[0].nodes.len(), 2);
        assert!(library.remove_macro("nope").is_err());
        library.validate().unwrap();
    }

    #[test]
    fn macros_are_validated_with_the_library() {
        let (library, _, _) = saved();
        library.validate().unwrap();
        let broken = |change: &dyn Fn(&mut Macro)| {
            let mut library = library.clone();
            change(&mut library.macros[0]);
            assert!(library.validate().is_err());
        };
        broken(&|m| m.output = "nope".into());
        broken(&|m| m.edges.push(edge("a", "b", "image")));
        broken(&|m| m.edges.push(edge("b", "a", "image")));
        broken(&|m| m.edges.push(edge("a", "a", "image")));
        broken(&|m| m.edges[0].input = "nope".into());
        broken(&|m| m.inputs[1].name = "image".into());
        broken(&|m| m.inputs[1].name.clear());
        broken(&|m| m.inputs.push(m.inputs[0].clone()));
        broken(&|m| {
            m.inputs[0] = MacroInput {
                node: "b".into(),
                input: "image".into(),
                name: "fed".into(),
            }
        });
        broken(&|m| m.nodes.clear());
        broken(&|m| m.nodes[0].code = Some("fn x() {}".into()));
        broken(&|m| {
            m.nodes[0].values.insert("nope".into(), 1.0);
        });
        broken(&|m| m.nodes.push(m.nodes[0].clone()));
        let mut twice = library.clone();
        twice.macros.push(library.macros[0].clone());
        assert!(twice.validate().is_err());
        // A macro in an otherwise empty library keeps it from being "empty".
        assert!(!library.is_empty());
        let json = serde_json::to_value(Library::default()).unwrap();
        assert!(json.get("macros").is_none());
        let back: Library =
            serde_json::from_value(serde_json::to_value(&library).unwrap()).unwrap();
        assert_eq!(back, library);
        assert_eq!(ids(&grouped().0).len(), 5);
    }

    fn scoped(
        patch: Patch,
        group: &str,
        selected: &[&str],
        edit: CanvasEdit,
    ) -> (Patch, Vec<String>) {
        let result = patch
            .edit_canvas_in(
                selected.iter().map(|s| (*s).into()).collect(),
                edit,
                &[],
                Some(group),
            )
            .unwrap();
        (result.patch.unwrap(), result.selected)
    }

    #[test]
    fn nodes_created_in_a_scope_join_its_subgraph() {
        let (draft, group) = grouped();
        let members = |p: &Patch| p.groups[0].nodes.clone();
        let (draft, added) = scoped(
            draft,
            &group,
            &[],
            CanvasEdit::Add {
                kind: NodeKind::Time,
                x: 1.0,
                y: 2.0,
            },
        );
        assert_eq!(members(&draft).last(), added.first());
        assert_eq!(members(&draft).len(), 3);
        let (draft, connected) = scoped(
            draft,
            &group,
            &[],
            CanvasEdit::AddConnected {
                kind: NodeKind::Tint,
                from: "b".into(),
                x: 0.0,
                y: 0.0,
            },
        );
        assert!(members(&draft).contains(&connected[0]));
        let (draft, pasted) = scoped(draft, &group, &["a"], CanvasEdit::Duplicate);
        assert!(members(&draft).contains(&pasted[0]));
        assert_eq!(draft.groups.len(), 1);
        // At the top level a new node stays out, and a macro is not inserted in a subgraph.
        let top = draft
            .clone()
            .edit_canvas(
                vec![],
                CanvasEdit::Add {
                    kind: NodeKind::Time,
                    x: 0.0,
                    y: 0.0,
                },
            )
            .unwrap();
        assert_eq!(top.patch.unwrap().groups[0].nodes.len(), 5);
        let insert = CanvasEdit::InsertMacro {
            r#macro: "m".into(),
            x: 0.0,
            y: 0.0,
        };
        assert!(
            draft
                .edit_canvas_in(vec![], insert, &[], Some(&group))
                .is_err()
        );
    }

    #[test]
    fn a_node_added_to_a_linked_copy_makes_it_changed_and_an_update_adds_it_to_the_macro() {
        let (mut library, draft, group) = saved();
        let (draft, added) = scoped(
            draft,
            &group,
            &[],
            CanvasEdit::Add {
                kind: NodeKind::Time,
                x: 0.0,
                y: 0.0,
            },
        );
        let tag = |p: &Patch, l: &Library| {
            p.view(None, &l.macros).unwrap().groups[0]
                .macro_tag
                .as_ref()
                .unwrap()
                .changed
        };
        assert!(tag(&draft, &library));
        let mut draft = draft;
        library
            .save_macro(&mut draft, &group, "Pair".into())
            .unwrap();
        assert!(library.macros[0].nodes.iter().any(|n| n.id == added[0]));
        assert!(!tag(&draft, &library));
        library.validate().unwrap();
    }
}
