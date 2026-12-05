// Files dragged in from the file explorer. The webview reports them with their paths and the
// pointer's position in physical pixels; this finds what is under the pointer by the `data-drop-*`
// attributes of the page, lights it, and on the drop hands the paths and the place to the backend,
// which decides which files it takes and where they go.

import { fail } from "./fail";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { create } from "zustand";
import type { AudioAsset, ProjectState, VideoAsset } from "../project/types";
import { analyse, detectTempos } from "./audio";
import { snapFrame, snapTargets } from "./snap";
import { dispatch, useDoc } from "./store";
import { say, useUi } from "./ui";
import { NO_DROP, dropAtPoint, useGridDrop } from "../vj/gridDrop";
import { DROP_LIBRARY_FOLDERS } from "../vj/shared";
import { dropGridMedia } from "../vj/store";
import type { DropAt } from "../vj/api";
import { probeVideos } from "./video";

/** Where dropped paths go: the VJ library, a place on the grid, or a time and optional track on the timeline. */
interface Target {
  library: HTMLElement | null;
  cell: { layer: string; at: DropAt; zone: boolean } | null;
  timeline: { track: string | null; frame: number } | null;
}

/** What the timeline lights while files are dragged over it. */
export const useFileDrop = create<Pick<Target, "timeline">>(() => ({ timeline: null }));

const NONE: Target = { library: null, cell: null, timeline: null };

function targetAt(x: number, y: number): Target {
  const el = document.elementFromPoint(x, y);
  const library = el?.closest<HTMLElement>("[data-drop-library]");
  if (library) return { ...NONE, library };
  const place = dropAtPoint(x, y);
  if (place?.layer && place.at) return { ...NONE, cell: { layer: place.layer, at: place.at, zone: place.zone } };
  const timeline = el?.closest("[data-drop-timeline]");
  if (!el || !timeline) return NONE;
  const left = timeline.getBoundingClientRect().left;
  const frame = Math.max(0, snapFrame(Math.round((x - left) / useUi.getState().zoom), snapTargets()));
  const track = el.closest<HTMLElement>("[data-drop-track]")?.dataset.dropTrack ?? null;
  return { ...NONE, timeline: { track, frame } };
}

/** Lights the target: the grid's place, or the timeline's. */
function show(target: Target): void {
  useGridDrop.setState(target.cell ?? NO_DROP);
  useFileDrop.setState({ timeline: target.timeline });
}

type Placed = ProjectState & { skipped: number };

async function drop(paths: string[], target: Target): Promise<void> {
  if (target.library) {
    target.library.dispatchEvent(new CustomEvent(DROP_LIBRARY_FOLDERS, { detail: paths }));
    return;
  }
  if (target.cell) {
    await dropGridMedia(paths, target.cell.layer, target.cell.at);
    return;
  }
  if (!target.timeline) return;
  const { project } = useDoc.getState();
  try {
    const placed = await invoke<Placed>("project_drop_timeline", { project, paths, track: target.timeline.track, at: target.timeline.frame });
    dispatch({ type: "apply", project: placed.project, active: placed.active });
    const fresh = <T extends { id: string }>(now: T[] | undefined, before: T[] | undefined) =>
      (now ?? []).filter((item) => !before?.some((old) => old.id === item.id));
    const videos: VideoAsset[] = fresh(placed.project.videos, project.videos);
    const audio: AudioAsset[] = fresh(placed.project.assets, project.assets);
    if (placed.skipped > 0) say("status.dropSkipped", { count: placed.skipped });
    else if (videos.length + audio.length === 1) say("status.imported", { name: (videos[0] ?? audio[0]).name });
    else say("status.importedMany", { count: videos.length + audio.length });
    void probeVideos(videos);
    // The tempo is read from the decoded audio, which the analysis leaves in the backend's cache.
    if (audio.length > 0) void analyse(audio).then(() => detectTempos(audio));
  } catch (err) {
    fail(err);
  }
}

/** Starts listening to files dropped on the window; the answer stops it. Does nothing outside the desktop app. */
export async function watchFileDrops(): Promise<() => void> {
  if (!("__TAURI_INTERNALS__" in window)) return () => undefined;
  const ratio = () => window.devicePixelRatio || 1;
  return getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "leave") {
      show(NONE);
      return;
    }
    const target = targetAt(payload.position.x / ratio(), payload.position.y / ratio());
    if (payload.type === "drop") {
      show(NONE);
      void drop(payload.paths, target);
    } else show(target);
  });
}

