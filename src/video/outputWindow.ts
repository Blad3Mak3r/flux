import { invoke } from "@tauri-apps/api/core";
import { emitTo, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { hasNativeWindow } from "../components/WindowControls";
import { errorMessage, syncProject } from "../project/api";
import type { ProjectState } from "../project/types";
import { docReducer } from "../state/doc";
import { fail } from "../state/fail";
import { flushDocumentSync, queueProjectEdit } from "../state/persist";
import { dispatch, useDoc } from "../state/store";
import type { OutputChange } from "../state/outputHistory";

const LABEL = "advanced-video-output";
const REQUEST = "advanced-output-request";
const RESPONSE = "advanced-output-response";
const CLOSED = "advanced-output-closed";

type EditCommand =
  | "video_mapping_edit"
  | "video_mask_edit"
  | "video_mapping_transform"
  | "video_composition_set"
  | "video_screen_edit"
  | "project_import_image";

type Action = { command: EditCommand; args: Record<string, unknown> } | { history: "undo" | "redo" };
type Request = { id: string; projectId: string; action: Action } | { id: string };

let revision = Date.now();
function snapshot() {
  const { project, video } = useDoc.getState();
  const first = project.videos?.[0]?.id;
  return {
    revision: ++revision,
    projectId: project.meta.id,
    screens: project.output.screens,
    composition: project.output.composition,
    videos: project.videos,
    firstVideo: first ? video[first] : undefined,
  };
}

type Response = { id?: string; state: ReturnType<typeof snapshot>; error?: string };
type Pending = { resolve: () => void; reject: (error: unknown) => void };
const pending = new Map<string, Pending>();

function standalone() {
  return hasNativeWindow() && getCurrentWindow().label === LABEL;
}

async function request(action: Action): Promise<void> {
  const id = crypto.randomUUID();
  const answer = new Promise<void>((resolve, reject) => pending.set(id, { resolve, reject }));
  try {
    await emitTo("main", REQUEST, { id, action, projectId: useDoc.getState().project.meta.id });
    await answer;
  } finally {
    pending.delete(id);
  }
}

async function apply(action: Action, independent: boolean) {
  if ("history" in action) {
    const history = { type: action.history === "undo" ? "outputUndo" : "outputRedo" } as const;
    const before = useDoc.getState();
    const candidate = docReducer(before, history).project;
    if (candidate !== before.project) await syncProject(candidate);
    if (useDoc.getState().project.meta.id === before.project.meta.id) dispatch(history);
    await flushDocumentSync();
    return;
  }
  const { project } = useDoc.getState();
  const state = await invoke<ProjectState>(action.command, { ...action.args, project });
  const current = useDoc.getState();
  if (!independent && current.project === project) {
    dispatch({ type: "apply", ...state });
    return;
  }
  if (current.project.meta.id !== project.meta.id) return;
  // Keep the command's scope when a controller or another editor changed the project meanwhile.
  const change = outputChange(action.command, current.project, state.project);
  if (change && independent) {
    dispatch({ type: "outputEdit", change });
  } else if (change) {
    const next = { ...current.project };
    if (change.kind === "media") next.videos = [...(next.videos ?? []), change.asset];
    else next.output = { ...next.output, [change.kind]: change.after };
    dispatch({ type: "apply", project: next, active: current.active });
  }
}

function outputChange(command: EditCommand, before: ProjectState["project"], after: ProjectState["project"]): OutputChange | undefined {
  if (command === "project_import_image") {
    const videos = after.videos ?? [];
    const asset = videos[videos.length - 1];
    return asset && { kind: "media", asset, index: before.videos?.length ?? 0 };
  }
  if (command === "video_composition_set") {
    return { kind: "composition", before: before.output.composition, after: after.output.composition };
  }
  return { kind: "screens", before: before.output.screens, after: after.output.screens };
}

export function editOutputProject(command: EditCommand, args: Record<string, unknown>): Promise<void> {
  if (standalone()) return request({ command, args });
  return enqueue({ command, args }, useDoc.getState().project.meta.id);
}

export const outputHistory = (history: "undo" | "redo") => request({ history });

function enqueue(action: Action, projectId: string, independent = false): Promise<void> {
  return queueProjectEdit(async () => {
    await flushDocumentSync();
    if (useDoc.getState().project.meta.id === projectId) await apply(action, independent);
  });
}

let listening: Promise<() => void> | undefined;
export async function openAdvancedOutput() {
  try {
    await listening;
    await invoke("window_open_advanced_output");
  } catch (error) {
    fail(error);
  }
}

export const closeAdvancedOutput = () => invoke<void>("window_close_advanced_output");

/** The main editor owns project mutations and keeps both undo histories. */
export function bindAdvancedOutput() {
  if (!hasNativeWindow()) return;
  let connected = false;
  const send = (id?: string, error?: string) =>
    emitTo(LABEL, RESPONSE, { id, state: snapshot(), error } satisfies Response).catch(() => undefined);
  const listener = listen<Request>(REQUEST, async ({ payload }) => {
    connected = true;
    try {
      if ("action" in payload) await enqueue(payload.action, payload.projectId, true);
      await send(payload.id);
    } catch (error) {
      await send(payload.id, errorMessage(error));
    }
  });
  const closed = listen(CLOSED, () => { connected = false; });
  listening = listener;
  void listener.catch(fail);
  void closed.catch(fail);
  const unsubscribe = useDoc.subscribe((doc, previous) => {
    if (connected && (doc.project.output !== previous.project.output || doc.project.videos !== previous.project.videos || doc.video !== previous.video)) void send();
  });
  return () => {
    unsubscribe();
    if (listening === listener) listening = undefined;
    void listener.then((off) => off()).catch(() => undefined);
    void closed.then((off) => off()).catch(() => undefined);
  };
}

export function followAdvancedOutput(onReady: () => void) {
  if (!standalone()) return;
  let active = true;
  let latest = 0;
  let previousState: Response["state"] | undefined;
  const listener = listen<Response>(RESPONSE, ({ payload: { id, state, error } }) => {
    if (!active) return;
    if (state.revision > latest) {
      latest = state.revision;
      const projectId = state.projectId;
      const { project } = useDoc.getState();
      // Keep geometry stable across unrelated edits so an in-progress drag can still finish.
      const screens = JSON.stringify(previousState?.screens) === JSON.stringify(state.screens) ? project.output.screens : state.screens;
      const composition = JSON.stringify(previousState?.composition) === JSON.stringify(state.composition) ? project.output.composition : state.composition;
      const videos = JSON.stringify(previousState?.videos) === JSON.stringify(state.videos) ? project.videos : state.videos;
      if (projectId !== project.meta.id || screens !== project.output.screens || composition !== project.output.composition || videos !== project.videos) {
        useDoc.setState({ project: { ...project, meta: { ...project.meta, id: projectId }, output: { ...project.output, screens, composition }, videos } });
      }
      const first = state.videos?.[0]?.id;
      if (first && state.firstVideo && (first !== previousState?.videos?.[0]?.id || JSON.stringify(previousState.firstVideo) !== JSON.stringify(state.firstVideo))) {
        dispatch({ type: "video", id: first, info: state.firstVideo });
      }
      previousState = state;
      onReady();
    }
    const job = id && pending.get(id);
    if (job) {
      if (error) job.reject(error);
      else job.resolve();
    }
  });
  void listener.then(() => {
    if (active) return emitTo("main", REQUEST, { id: crypto.randomUUID() });
  }).catch(fail);
  return () => {
    active = false;
    void listener.then((off) => off()).catch(() => undefined);
  };
}
