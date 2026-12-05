// Keeps the backend's copy of the document current, so that reloading the window does not lose it.

import { listen } from "@tauri-apps/api/event";
import { hasNativeWindow } from "../components/WindowControls";
import { syncProject } from "../project/api";
import type { Project, ProjectState } from "../project/types";
import { dispatch, useDoc } from "./store";

/**
 * An edit can follow another faster than the backend writes it down: the newest state wins. The
 * backend answers with the active timeline, which an undo in the window can have changed.
 */
let waiting: Project | null = null;
/** The project object the backend is known to hold, which needs no sending. */
let synced: Project | null = null;

export const backendHolds = (project: Project): boolean => project === synced;
/** The backend holds `project` already, because it is the one that answered with it. */
export const markSynced = (project: Project, mark = generation): void => { if (mark === generation) synced = project; };
/** The backend changed its document without the window knowing (a fader preview). */
export const markUnsynced = (): void => { synced = null; generation++; };
/** Taken before a call that answers with the project: a preview meanwhile makes `markSynced` ignore the answer. */
export const syncMark = (): number => generation;
let generation = 0;
let running: Promise<void> | null = null;

function send(project: Project): void {
  waiting = project;
  running ??= (async () => {
    while (waiting) {
      const next = waiting;
      waiting = null;
      try {
        const mark = generation;
        const id = await syncProject(next);
        markSynced(next, mark);
        if (id && useDoc.getState().project.meta.id === next.meta.id) dispatch({ type: "active", id });
      } catch { /* A document may have closed while its last sync was in flight. */ }
    }
  })().finally(() => { running = null; });
}

/** Drain queued edits before saving, replacing or closing the document. */
export async function flushDocumentSync(): Promise<void> {
  while (running) await running;
}

let edits = Promise.resolve();

/** Project mutations from the VJ grid and its tools share the same document. */
export function queueProjectEdit<T>(edit: () => T | Promise<T>): Promise<T> {
  const result = edits.then(edit);
  edits = result.then(() => undefined, () => undefined);
  return result;
}

export function bindGraphProject(): () => void {
  if (!hasNativeWindow()) return () => {};
  const listening = listen<ProjectState>("graph-project-changed", ({ payload: { project } }) => {
    dispatch({ type: "graphs", projectId: project.meta.id, graphs: project.vj?.graphs });
  });
  return () => void listening.then((off) => off()).catch(() => undefined);
}

export function changeHistory(type: "undo" | "redo"): void {
  const { project } = useDoc.getState();
  if (project.mode !== "vj") {
    dispatch({ type });
    return;
  }
  void queueProjectEdit(() => {
    if (useDoc.getState().project.meta.id === project.meta.id) dispatch({ type });
  });
}

/** Sends every new state of the project to the backend. Call once from the root; call the result to stop. */
export function bindDocumentSync(): () => void {
  return useDoc.subscribe((doc, before) => {
    if (doc.project !== before.project && doc.project !== synced) send(doc.project);
  });
}
