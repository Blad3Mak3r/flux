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

export interface GraphClipboard {
  nodes: GraphNode[];
  edges: GraphEdge[];
  comments: GraphComment[];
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
  | { type: "setControl"; node: string; input: string; control: GraphControl };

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

export const graphCanvasEdit = (patch: GraphPatch, selected: string[], edit: GraphCanvasEdit) =>
  invoke<{ patch: GraphPatch | null; selected: string[]; clipboard: GraphClipboard | null }>(
    "graph_canvas_edit", { patch, selected, edit });
