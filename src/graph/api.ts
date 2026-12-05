import { invoke } from "@tauri-apps/api/core";

export const graphKinds = ["generator", "effect", "mixer"] as const;
export type GraphKind = typeof graphKinds[number];
export type PortType = "scalar" | "image";

export interface GraphInput {
  name: string;
  type: PortType;
  default?: number | null;
  step?: number;
  range?: [number, number];
  /** Names of a choice: the input is then the number of one of them, from 0. */
  options?: string[];
}

export type GraphCategory = "signals" | "math" | "shapes" | "patterns" | "colour" | "uv" | "compose" | "filters" | "history" | "inputs";

export interface GraphNodeType {
  kind: string;
  category: GraphCategory;
  output: PortType;
  inputs: GraphInput[];
  patchKinds?: GraphKind[];
}

export interface GraphNode {
  id: string;
  kind: string;
  x: number;
  y: number;
  values: Record<string, number>;
  /** The WGSL of a Shader node; absent runs the default code the catalog gives. */
  code?: string;
  /** What a media node shows; absent shows nothing. */
  media?: GraphNodeMedia;
}

/** What a Media, Live input or Text node shows, by the kind of the node. */
export type GraphNodeMedia =
  | { type: "asset"; asset: string }
  | { type: "live"; device: string }
  | { type: "text"; text: string; font: string; size: number; colour: string; align: "left" | "center" | "right" };

/** A video or image of the project's media, which a Media node can show. */
export interface GraphMediaAsset {
  id: string;
  name: string;
}

export interface GraphEdge {
  from: string;
  to: string;
  input: string;
}

export interface GraphComment {
  id: string;
  text: string;
  x: number;
  y: number;
}

/** A subgraph: nodes of the patch drawn as one box. It changes nothing in the picture. */
export interface GraphGroup {
  id: string;
  name: string;
  /** Where the box sits on the top-level canvas; its members' own coordinates are inside it. */
  x: number;
  y: number;
  /** The ids of the member nodes, real nodes of the patch. */
  nodes: string[];
  /** The library macro this subgraph is a linked copy of. */
  macro?: string;
}

export interface GraphClipboard {
  nodes: GraphNode[];
  edges: GraphEdge[];
  comments: GraphComment[];
  groups?: GraphGroup[];
}

/** A reusable subgraph of the project's graph library. */
export interface GraphMacro {
  id: string;
  name: string;
  /** Its nodes, with ids of their own. */
  nodes: GraphNode[];
  edges: GraphEdge[];
  /** The inputs it takes from outside. */
  inputs: { node: string; input: string; name: string }[];
  /** The node whose picture or number leaves it. */
  output: string;
}

/** A port of a subgraph box: the member input (`input`) or the member output it stands for. */
export interface GraphPort {
  node: string;
  input?: string;
  name: string;
  type: PortType;
}

export interface GraphGroupBox {
  id: string;
  name: string;
  x: number;
  y: number;
  /** The macro this box is a copy of, and whether the copy differs from it. */
  macro: { id: string; name: string; changed: boolean } | null;
  inputs: GraphPort[];
  outputs: GraphPort[];
  containsOutput: boolean;
}

/** Where a wire starts or ends: `item` is what is drawn (node, box, inlet or outlet), `node` the real node, `port` the input name on a wire's `to`. */
export interface GraphViewEnd {
  item: string;
  node: string;
  port?: string;
}

/** What the canvas draws at one level of a patch: the top level, or the inside of a subgraph. */
export interface GraphScopeView {
  nodes: string[];
  groups: GraphGroupBox[];
  inlets: { id: string; source: string; name: string; type: PortType }[];
  outlets: { id: string; node: string }[];
  edges: { from: GraphViewEnd; to: GraphViewEnd }[];
}

export type GraphCanvasEdit =
  | { type: "copy" | "duplicate" | "delete" }
  | { type: "paste"; clipboard: GraphClipboard; x: number; y: number }
  | { type: "move"; dx: number; dy: number }
  | { type: "align"; vertical: boolean }
  | { type: "disconnect"; node: string; input: string }
  | { type: "reconnect"; node: string; input: string; toNode: string; toInput: string }
  | { type: "addConnected"; kind: string; from: string; x: number; y: number }
  | { type: "addComment"; x: number; y: number }
  | { type: "expose"; node: string; input: string; name: string }
  | { type: "setControl"; node: string; input: string; control: GraphControl }
  | { type: "add"; kind: string; x: number; y: number }
  | { type: "group"; name: string }
  | { type: "ungroup" }
  | { type: "renameGroup"; group: string; name: string }
  | { type: "unlink"; group: string }
  | { type: "insertMacro"; macro: string; x: number; y: number };

export interface GraphPatch {
  exposed?: GraphParameter[];
  id: string;
  name: string;
  kind: GraphKind;
  duration: number;
  nodes: GraphNode[];
  edges: GraphEdge[];
  output: string;
  comments?: GraphComment[];
  groups?: GraphGroup[];
}

/** How a graph's exposed input is controlled from the VJ window; the value on the patch node is its default. */
export type GraphControl = { type: "number"; min: number; max: number } | { type: "toggle" };

export interface GraphParameter {
  node: string;
  input: string;
  name: string;
  /** Absent only in a draft the backend has not answered yet. */
  control?: GraphControl;
}

/** The key a clip or an effect holds its own value of an exposed input under, and a mapping or modulation names it by. */
export const parameterKey = (field: GraphParameter) => `${field.node}.${field.input}`;

export interface GraphLibrary {
  patches: GraphPatch[];
  macros?: GraphMacro[];
  active: Partial<Record<GraphKind, string>>;
}

export const openGraphWindow = () => invoke<void>("window_open_graph");
export const closeGraphWindow = () => invoke<void>("window_close_graph");
export const graphCatalog = () => invoke<{ nodes: GraphNodeType[]; presets: GraphPatch[]; mixerPresets: GraphPatch[]; effectPresets: GraphPatch[]; defaultShader: string }>("graph_catalog");
export const graphCopyPreset = (id: string) => invoke<GraphPatch>("graph_copy_preset", { id });
export const graphProject = () => invoke<string | null>("graph_project");
export const graphPatches = () => invoke<GraphPatch[]>("graph_patches");
export const graphMediaAssets = () => invoke<GraphMediaAsset[]>("graph_media_assets");
export const graphActive = () => invoke<Partial<Record<GraphKind, string>>>("graph_active");
export const graphTemplate = (kind: GraphKind) => invoke<GraphPatch>("graph_template", { kind });
export const graphSave = (patch: GraphPatch, expected: GraphPatch | null, projectId: string) =>
  invoke<GraphPatch>("graph_save", { patch, expected, projectId });
export const graphRemove = (id: string, expected: GraphPatch, projectId: string) =>
  invoke<void>("graph_remove", { id, expected, projectId });
export const graphActivate = (id: string, projectId: string) =>
  invoke<void>("graph_activate", { id, projectId });
export const graphDeactivate = (kind: GraphKind, projectId: string) =>
  invoke<void>("graph_deactivate", { kind, projectId });
export const graphImport = (path: string) => invoke<GraphPatch>("graph_import", { path });
export const graphExport = (path: string, patch: GraphPatch) => invoke<void>("graph_export", { path, patch });
export const graphPreview = (patch: GraphPatch, showInput: boolean) =>
  invoke<ArrayBuffer>("graph_preview", { patch, showInput });

/** The kinds of node that can be added with the output of `from` wired into them, as the backend allows them in this graph. */
export const graphConnectable = (patch: GraphPatch, from: string) => invoke<string[]>("graph_connectable", { patch, from });
/** A small picture of `node` of the draft, drawn as if it were the output: as `graphPreview` gives it, empty or one byte when there is none. */
export const graphThumbnail = (patch: GraphPatch, node: string, showInput: boolean) =>
  invoke<ArrayBuffer>("graph_thumbnail", { patch, node, showInput });

/** `scope` is the subgraph the canvas shows: the nodes the edit creates join it. */
export const graphCanvasEdit = (patch: GraphPatch, selected: string[], edit: GraphCanvasEdit, scope: string | null = null) =>
  invoke<{ patch: GraphPatch | null; selected: string[]; clipboard: GraphClipboard | null }>(
    "graph_canvas_edit", { patch, selected, edit, scope });

/** What the canvas draws of the draft: its top level (`scope` null) or the inside of subgraph `scope`. */
export const graphView = (patch: GraphPatch, scope: string | null) =>
  invoke<GraphScopeView>("graph_view", { patch, scope });
export const graphMacros = () => invoke<GraphMacro[]>("graph_macros");
/** Makes subgraph `group` of the draft a macro, or updates the one it is linked to; answers the draft with every copy brought up to date. */
export const graphMacroSave = (patch: GraphPatch, group: string, name: string, projectId: string) =>
  invoke<{ patch: GraphPatch; macros: GraphMacro[] }>("graph_macro_save", { patch, group, name, projectId });
export const graphMacroRename = (id: string, name: string, projectId: string) =>
  invoke<GraphMacro[]>("graph_macro_rename", { id, name, projectId });
/** Removes a macro; its copies stay as plain subgraphs. */
export const graphMacroRemove = (id: string, projectId: string) =>
  invoke<GraphMacro[]>("graph_macro_remove", { id, projectId });
