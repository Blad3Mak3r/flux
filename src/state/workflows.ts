// What the File menu and the keyboard do to the open document. They read the latest state when
// they run, so none of them closes over a project that has since changed.

import { emitTo } from "@tauri-apps/api/event";
import { hasNativeWindow } from "../components/WindowControls";
import { closeGraphWindow } from "../graph/api";
import { closeAdvancedOutput } from "../video/outputWindow";
import { protectGraphWork } from "../graph/protect";
import { fail } from "./fail";
import { protectVoiceWork } from "../voice/store";
import type { Translate } from "../i18n/messages";
import {
  importAudio,
  importVideo,
  pickVideoPaths,
  newProject,
  openProjectAt,
  pickProjectPath,
  pickSavePath,
  projectDocument,
  saveProject,
} from "../project/api";
import type { BackendDocument } from "../project/api";
import type { Project, ProjectMode, ProjectState } from "../project/types";
import { closeEditor } from "../welcome/api";
import { vjTemplateNew } from "../vj/api";
import { flushDocumentSync } from "./persist";
import { currentFrame } from "../transport/store";
import { seek, startTransport } from "../transport/playback";
import { analyse, detectTempos, forgetAnalyses } from "./audio";
import { probeVideos } from "./video";
import { loadEffectCatalog } from "../vj/effects";
import { loadPresets } from "../vj/presets";
import { loadLayout } from "../vj/store";
import { activeTimeline, isDirty } from "./doc";
import { editItem } from "./items";
import { dispatch, useDoc } from "./store";
import { ask, resetView, say, select } from "./ui";
import { showProjectRoute } from "../routes";
import { beginLoading, endLoading, setPhase } from "./loading";

const basename = (path: string) => path.split(/[\\/]/).pop() ?? path;
let documentEpoch = 0;

/** Replace the document, asking first when there is work to lose. */
const replaceDoc = async (action: () => Promise<void> | void) => {
  if (!await protectVoiceWork() || !await protectGraphWork()) return;
  if (isDirty(useDoc.getState())) ask(action); else await action();
};

function showDocument(project: Project): void {
  showProjectRoute(project.mode ?? "timeline");
  if (hasNativeWindow()) {
    void emitTo("graph", "graph-project-loaded", project.mode === "vj" ? project.meta.id : null)
      .catch(() => undefined);
  }
}

function load({ project, active }: ProjectState, path: string | null): void {
  documentEpoch++;
  forgetAnalyses();
  dispatch({ type: "load", project, path, active });
  if (hasNativeWindow()) {
    void closeGraphWindow().catch(fail);
    void closeAdvancedOutput().catch(fail);
  }
  showDocument(project);
  resetView();
  seek(activeTimeline(useDoc.getState()).timecode.start);
}

/** The same content, whether or not it is the same object: what unsaved work is told by identity. */
const sameProject = (a: Project, b: Project) => a === b || JSON.stringify(a) === JSON.stringify(b);

function restore({ project, path, baseline, active }: BackendDocument): Project {
  documentEpoch++;
  forgetAnalyses();
  dispatch({ type: "restore", project, path, active, saved: sameProject(project, baseline) ? project : baseline });
  showDocument(project);
  resetView();
  say("status.restored", { name: project.name });
  return project;
}

let started: Promise<void> | null = null;

/**
 * Opens the window on a document: the one the backend kept while the window was reloaded, else the
 * show the welcome window asked for (`?open=` in the address), else a new one. The address keeps
 * its `?open=` on a reload, which is why the backend's copy, with the edits made since, comes
 * first. The editor window is built once per run, so a document the backend already holds is
 * always this window's own. Outside the desktop app there is no backend and the window keeps its
 * own. Once only.
 */
export function startDocument(t: Translate): Promise<void> {
  beginLoading();
  started ??= (async () => {
    let found: BackendDocument | null;
    try {
      found = await projectDocument();
    } catch (err) {
      fail(err);
      return;
    }
    let project: Project | undefined;
    if (found) {
      project = restore(found);
    } else {
      const query = new URLSearchParams(window.location.search);
      const path = query.get("open");
      if (path) project = await openAt(path);
      else {
        const mode = window.location.pathname === "/vj" ? "vj" : "timeline";
        const template = query.get("template");
        const fresh = template
          ? await vjTemplateNew(template, t("project.untitled"))
          : await newProject(t("project.untitled"), "fps25", mode);
        load(fresh, null);
      }
    }
    if (project) await prepareDocument(project);
  })().catch(fail).then(() => {
    setPhase("outputs");
    return startTransport();
  }).catch(fail).finally(endLoading);
  return started;
}

/** A new show of the kind `mode`: a cue show with a timeline, or a VJ show with a grid. */
export const newDocument = (t: Translate, mode: ProjectMode = "timeline") =>
  replaceDoc(() => switchDocument(async () => {
    await flushDocumentSync();
    const fresh = await newProject(t("project.untitled"), "fps25", mode);
    load(fresh, null);
    say("status.ready");
    return fresh.project;
  }));

/** A new VJ show with the structure of the template `id` (see `vj_presets`). */
export const newFromTemplate = (t: Translate, id: string) =>
  replaceDoc(() => switchDocument(async () => {
    await flushDocumentSync();
    const fresh = await vjTemplateNew(id, t("project.untitled"));
    load(fresh, null);
    say("status.ready");
    return fresh.project;
  }));

async function openAt(path: string): Promise<Project | undefined> {
  try {
    await flushDocumentSync();
    const opened = await openProjectAt(path);
    load(opened, path);
    say("status.opened", { name: basename(path) });
    return opened.project;
  } catch (err) {
    fail(err);
  }
}

async function prepareAudio(project: Project, videos = true): Promise<void> {
  if (videos) void probeVideos(project.videos ?? []);
  await analyse(project.assets);
  await detectTempos(project.assets, true);
}

/** What a project needs before the editor shows it, behind the loading screen: a VJ show reads its clips, a cue show its waveforms and tempos. */
async function prepareDocument(project: Project): Promise<void> {
  if (project.mode === "vj") {
    setPhase("clips");
    await Promise.all([
      probeVideos(project.videos ?? [], (done, total) => setPhase("clips", { done, total })),
      loadEffectCatalog(),
      loadPresets(),
      loadLayout(),
    ]);
    if (project.assets.length) {
      setPhase("audio");
      await prepareAudio(project, false);
    }
  } else if (project.assets.length || project.videos?.length) {
    setPhase("audio");
    await prepareAudio(project);
  }
}

/** Switches the open project behind the loading screen: `open` loads the new one, which is then prepared. */
async function switchDocument(open: () => Promise<Project | undefined>): Promise<void> {
  beginLoading();
  try {
    const project = await open();
    if (project) await prepareDocument(project);
  } catch (err) {
    fail(err);
  } finally {
    endLoading();
  }
}

export const openDocument = () =>
  replaceDoc(async () => {
    try {
      const path = await pickProjectPath();
      if (path) await switchDocument(() => openAt(path));
    } catch (err) {
      fail(err);
    }
  });

/** Returns to the welcome window after the shared unsaved-changes flow has finished. */
export const closeDocument = () => replaceDoc(async () => {
  await flushDocumentSync();
  await closeEditor();
});

let saveQueue: Promise<boolean> = Promise.resolve(true);

export function saveDocument(asNew: boolean): Promise<boolean> {
  const epoch = documentEpoch;
  saveQueue = saveQueue.then(() => saveCurrentDocument(asNew, epoch));
  return saveQueue;
}

async function saveCurrentDocument(asNew: boolean, epoch: number): Promise<boolean> {
  try {
    if (epoch !== documentEpoch) return false;
    const { project: initial, path: current } = useDoc.getState();
    const path = (!asNew && current) || await pickSavePath(initial.name);
    if (path === null) return false;
    await flushDocumentSync();
    if (epoch !== documentEpoch) return false;
    const { project } = useDoc.getState();
    const saved = await saveProject(project, path);
    if (epoch !== documentEpoch) return false;
    dispatch({ type: "saved", path, meta: saved.meta, links: { assets: saved.assets, videos: saved.videos },
      graphs: saved.vj?.graphs ?? null, snapshot: project });
    say("status.saved", { name: basename(path) });
    return !isDirty(useDoc.getState());
  } catch (err) {
    fail(err);
    return false;
  }
}

export async function importAudioFiles(): Promise<void> {
  try {
    const assets = await importAudio();
    if (assets.length === 0) return;
    const { timecode } = activeTimeline(useDoc.getState());
    const last = await editItem({ op: "addAudioClips", assets, at: currentFrame() - timecode.start });
    if (last === null) return;
    for (const asset of assets) say("status.imported", { name: asset.name });
    // The tempo is read from the decoded audio, which the analysis leaves in the backend's cache.
    void analyse(assets).then(() => detectTempos(assets));
    select({ kind: "clip", id: last });
  } catch (err) {
    fail(err);
  }
}

/** Asks for video files and adds each on a new track at the playhead; the backend reads and places them. */
export async function importVideoFiles(): Promise<void> {
  try {
    for (const path of await pickVideoPaths()) {
      const doc = useDoc.getState();
      const at = Math.max(0, currentFrame() - activeTimeline(doc).timecode.start);
      const { project, active } = await importVideo(doc.project, path, at);
      dispatch({ type: "apply", project, active });
      const added = (project.videos ?? []).filter((video) => !doc.project.videos?.some((old) => old.id === video.id));
      for (const video of added) say("status.imported", { name: video.name });
      void probeVideos(added);
    }
  } catch (err) {
    fail(err);
  }
}

/** Adds an empty note at the playhead, or at `frame` (absolute) when given, and selects it to be written. */
export async function addNoteAt(t: Translate, frame = currentFrame(), trackId?: string): Promise<void> {
  const { timecode } = activeTimeline(useDoc.getState());
  const id = await editItem({ op: "addNote", trackId, at: frame - timecode.start, trackName: t("track.kind.notes") });
  if (id === null) return;
  select({ kind: "note", id });
  say("status.noteAdded");
}
