import type { Project, VideoAsset } from "../project/types";

/** The smallest part of the shared project changed by an Advanced Output command. */
export type OutputChange =
  | { kind: "screens"; before: Project["output"]["screens"]; after: Project["output"]["screens"] }
  | { kind: "composition"; before: Project["output"]["composition"]; after: Project["output"]["composition"] }
  | { kind: "media"; asset: VideoAsset; index: number };

export const sameValue = (a: unknown, b: unknown): boolean => a === b || JSON.stringify(a) === JSON.stringify(b);

/** Rewrite only the affected scope in a main-editor history snapshot. */
export function withOutputChange(project: Project, change: OutputChange, forward: boolean): Project {
  if (change.kind === "media") {
    const videos = project.videos ?? [];
    const exists = videos.some((video) => video.id === change.asset.id);
    if (forward === exists) return project;
    const next = forward
      ? [...videos.slice(0, change.index), change.asset, ...videos.slice(change.index)]
      : videos.filter((video) => video.id !== change.asset.id);
    return { ...project, videos: next.length ? next : undefined };
  }
  const value = forward ? change.after : change.before;
  if (project.output[change.kind] === value) return project;
  return { ...project, output: { ...project.output, [change.kind]: value } };
}

/** A media entry can disappear only when all live and historical project states still work without it. */
export function usesOutputMedia(project: Project, id: string): boolean {
  const graphs = project.vj?.graphs;
  const graphUsesMedia = (graph: { nodes: import("../graph/api").GraphNode[] }) =>
    graph.nodes.some(({ media }) => media?.type === "asset" && media.asset === id);
  return !!(
    project.output.screens?.some((screen) => screen.slices?.some((slice) => slice.testCard.logo === id))
    || project.timelines.some((timeline) => timeline.tracks.some(({ kind }) =>
      kind.type === "video" && kind.clips.some((clip) => clip.asset === id)))
    || project.vj?.layers?.some((layer) => layer.clips?.some((clip) => clip.asset === id))
    || graphs?.patches.some(graphUsesMedia)
    || graphs?.macros?.some(graphUsesMedia)
  );
}

export function unchangedOutputMedia(change: Extract<OutputChange, { kind: "media" }>, before: Project, after: Project): boolean {
  if (before.videos === after.videos) return true;
  const find = (project: Project) => project.videos?.find((video) => video.id === change.asset.id);
  return sameValue(find(before), find(after));
}
