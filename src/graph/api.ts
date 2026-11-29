import { invoke } from "@tauri-apps/api/core";

export const graphKinds = ["generator", "effect", "mixer"] as const;
export type GraphKind = typeof graphKinds[number];
export type PortType = "scalar" | "image";

export interface GraphInput {
  name: string;
  type: PortType;
  default?: number | null;
}

export interface GraphNodeType {
  kind: string;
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
}

export interface GraphEdge {
  from: string;
  to: string;
  input: string;
}

export interface GraphPatch {
  id: string;
  name: string;
  kind: GraphKind;
  duration: number;
  nodes: GraphNode[];
  edges: GraphEdge[];
  output: string;
}

export interface GraphLibrary {
  patches: GraphPatch[];
  active: Partial<Record<GraphKind, string>>;
}

export const openGraphWindow = () => invoke<void>("window_open_graph");
export const closeGraphWindow = () => invoke<void>("window_close_graph");
export const graphCatalog = () => invoke<{ nodes: GraphNodeType[]; presets: GraphPatch[] }>("graph_catalog");
export const graphCopyPreset = (id: string) => invoke<GraphPatch>("graph_copy_preset", { id });
export const graphProject = () => invoke<string | null>("graph_project");
export const graphPatches = () => invoke<GraphPatch[]>("graph_patches");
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
export const graphPreview = (patch: GraphPatch) => invoke<ArrayBuffer>("graph_preview", { patch });
