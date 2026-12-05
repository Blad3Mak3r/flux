// The open document: the project, where it lives on disk, and the undo history.

import type { Project, Timeline } from "../project/types";
import { DEFAULT_TEMPO } from "../project/types.ts";
import type { VideoProbe, VideoStrip } from "../video/api";
import type { GraphLibrary } from "../graph/api";
import { sameValue, unchangedOutputMedia, usesOutputMedia, withOutputChange } from "./outputHistory.ts";
import type { OutputChange } from "./outputHistory";

/** The waveform the backend decoded: `[min, max]` byte pairs, `perSecond` of them per second. */
export interface Peaks {
  values: number[];
  perSecond: number;
}

/** What is known about an imported audio file. */
export interface AssetAudio {
  seconds: number;
  /** Kept as one object, so what draws it can tell by identity whether the waveform changed. */
  peaks?: Peaks;
  /** The tempo the backend found in a video's sound. An audio file keeps its tempo in the project. */
  bpm?: number;
}

export interface Doc {
  project: Project;
  /** Id of the timeline being edited and played. The backend chooses it; this only shows it. */
  active: string;
  /** Path of the project file on disk, or `null` for a project that was never saved. */
  path: string | null;
  past: Project[];
  future: Project[];
  outputPast: OutputChange[];
  outputFuture: OutputChange[];
  /** Advanced Output has rewritten scoped values in the main editor's snapshots. */
  outputRebased?: boolean;
  /** Mapping and media in a newly created document, independently of either undo history. */
  initialOutput?: Pick<Project["output"], "screens" | "composition"> & Pick<Project, "videos">;
  /** The project as last saved or opened; `null` for a new one. Dirty means "differs from this". */
  saved: Project | null;
  /** Graph library as the new document started, before it has a saved copy. */
  initialGraphs?: GraphLibrary;
  /** Real length and waveform of the assets the backend has decoded, by asset id. */
  audio: Record<string, AssetAudio>;
  /** What FFmpeg read from the videos, by asset id. */
  video: Record<string, VideoProbe>;
  /** The thumbnails the backend made of the videos, by asset id. */
  thumbs: Record<string, VideoStrip>;
  /**
   * While a controller moves a value, the project as it was before the first move: the history
   * takes it when the gesture ends (or when anything else is done), so a sweep is one undo step.
   */
  gesture?: Project;
}

export type DocAction =
  | { type: "load"; project: Project; path: string | null; active: string }
  /** A document the backend kept while the window was reloaded; `saved` is what it is compared to. */
  | { type: "restore"; project: Project; path: string | null; saved: Project; active: string }
  /** The backend changed the project (a timeline was added, removed, retimed): it goes in the undo history. */
  | { type: "apply"; project: Project; active: string }
  | { type: "outputEdit"; change: OutputChange }
  | { type: "outputUndo" | "outputRedo" }
  | { type: "graphs"; projectId: string; graphs?: GraphLibrary }
  /**
   * A MIDI controller or an OSC message changed the project in the backend. Until `commit` the moves
   * replace the project without a history entry; the one that commits closes the gesture as a single step.
   */
  | { type: "controlled"; project: Project; active: string; commit: boolean }
  /** The backend says which timeline is active, e.g. after an undo took one away. */
  | { type: "active"; id: string }
  | { type: "audio"; id: string; info: AssetAudio }
  | { type: "video"; id: string; info: VideoProbe }
  | { type: "thumbs"; id: string; strip: VideoStrip }
  /** A tempo read from the audio of a file opened with none: derived data, so it is no edit (no history, not unsaved work). */
  | { type: "derivedBpm"; id: string; bpm: number }
  | { type: "undo" }
  | { type: "redo" }
  /** `meta` is the one the backend wrote with the save. */
  | { type: "saved"; path: string; meta: Project["meta"]; links?: Pick<Project, "assets" | "videos">; graphs?: GraphLibrary | null; snapshot?: Project };

const HISTORY_LIMIT = 200;

/**
 * A project to fill the store until the backend answers with the real one (`startDocument` loads
 * it): it is never edited or saved. New projects are made by the backend.
 */
export function placeholderProject(name: string): Project {
  return {
    formatVersion: 12,
    autosave: { enabled: true, intervalSeconds: 30 },
    name,
    meta: { id: "placeholder", createdAt: "", modifiedAt: "", createdWith: "", savedWith: "" },
    assets: [],
    output: { ltc: [], mtc: [] },
    timelines: [{ id: "placeholder", name, timecode: { frameRate: "fps25", start: 0 }, tempo: DEFAULT_TEMPO, tracks: [] }],
  };
}

export function initialDoc(project: Project): Doc {
  return {
    project, active: project.timelines[0]?.id ?? "", path: null,
    past: [], future: [], outputPast: [], outputFuture: [], saved: null,
    initialGraphs: project.vj?.graphs, initialOutput: outputBaseline(project), audio: {}, video: {}, thumbs: {},
  };
}

function outputBaseline(project: Project) {
  return { screens: project.output.screens, composition: project.output.composition, videos: project.videos };
}

function outputDiffers(doc: Doc): boolean {
  const initial = doc.initialOutput;
  const { output, videos } = doc.project;
  return !!initial && (!sameValue(output.screens ?? [], initial.screens ?? [])
    || !sameValue(output.composition, initial.composition)
    || !sameValue(videos ?? [], initial.videos ?? []));
}

/** The active timeline. A project always has one; the first stands in while the backend catches up. */
export function activeTimeline(doc: Pick<Doc, "project" | "active">): Timeline {
  return doc.project.timelines.find((timeline) => timeline.id === doc.active) ?? doc.project.timelines[0];
}

export function isDirty(doc: Doc): boolean {
  return doc.saved === null
    ? doc.past.length > 0 || !sameGraphs(doc.project.vj?.graphs, doc.initialGraphs) || outputDiffers(doc)
    : doc.project !== doc.saved;
}

function sameGraphs(a?: GraphLibrary, b?: GraphLibrary): boolean {
  return a === b || JSON.stringify(nonemptyGraphs(a)) === JSON.stringify(nonemptyGraphs(b));
}

function nonemptyGraphs(graphs?: GraphLibrary): GraphLibrary | undefined {
  return graphs && (graphs.patches.length || Object.keys(graphs.active).length || graphs.macros?.length) ? graphs : undefined;
}

function withGraphs(project: Project, graphs?: GraphLibrary): Project {
  return !project.vj || sameGraphs(project.vj.graphs, graphs)
    ? project
    : { ...project, vj: { ...project.vj, graphs } };
}

/** The kinds of action that can arrive while a controller is moving a value without closing the gesture. */
const KEEPS_GESTURE = new Set<DocAction["type"]>(["controlled", "audio", "video", "thumbs", "derivedBpm", "active", "graphs", "outputEdit", "outputUndo", "outputRedo"]);

export function docReducer(doc: Doc, action: DocAction): Doc {
  // Anything else done meanwhile (an edit, an undo) is a step after the gesture, which is closed first.
  if (doc.gesture && !KEEPS_GESTURE.has(action.type)) {
    doc = { ...doc, gesture: undefined, past: [...doc.past, doc.gesture].slice(-HISTORY_LIMIT), future: [] };
  }
  const result = reduce(doc, action);
  if ((action.type !== "apply" && action.type !== "controlled" && action.type !== "undo" && action.type !== "redo")
    || result.project === doc.project || (!doc.outputPast.length && !doc.outputFuture.length)) return result;

  // If a main-editor edit changed one of the mapping scopes, older snapshots of that
  // scope can no longer be replayed safely. The other Advanced Output steps still work.
  const sameScreens = sameValue(doc.project.output.screens, result.project.output.screens);
  const sameComposition = sameValue(doc.project.output.composition, result.project.output.composition);
  const relevant = (change: OutputChange) => {
    if (change.kind === "screens") return sameScreens;
    if (change.kind === "composition") return sameComposition;
    return unchangedOutputMedia(change, doc.project, result.project);
  };
  return { ...result, outputPast: doc.outputPast.filter(relevant), outputFuture: doc.outputFuture.filter(relevant) };
}

function reduce(doc: Doc, action: DocAction): Doc {
  switch (action.type) {
    case "load":
      return {
        project: action.project,
        active: action.active,
        path: action.path,
        past: [],
        future: [],
        outputPast: [],
        outputFuture: [],
        saved: action.path === null ? null : action.project,
        initialGraphs: action.project.vj?.graphs,
        initialOutput: outputBaseline(action.project),
        audio: {},
        video: {},
        thumbs: {},
      };
    case "restore":
      return {
        project: action.project,
        active: action.active,
        path: action.path,
        past: [],
        future: [],
        outputPast: [],
        outputFuture: [],
        saved: action.saved,
        audio: {},
        video: {},
        thumbs: {},
      };
    case "audio":
      return { ...doc, audio: { ...doc.audio, [action.id]: action.info } };
    case "video":
      return { ...doc, video: { ...doc.video, [action.id]: action.info } };
    case "thumbs":
      return { ...doc, thumbs: { ...doc.thumbs, [action.id]: action.strip } };
    case "derivedBpm": {
      const withBpm = (project: Project): Project => ({
        ...project,
        assets: project.assets.map((asset) => (asset.id === action.id ? { ...asset, bpm: action.bpm } : asset)),
      });
      const target = doc.project.assets.find((asset) => asset.id === action.id);
      if (!target || target.bpm !== undefined) return doc;
      const project = withBpm(doc.project);
      // The saved copy gets it too, so finding it does not make the document look edited.
      return { ...doc, project, saved: doc.saved === doc.project ? project : doc.saved && withBpm(doc.saved) };
    }
    case "apply":
      if (action.project === doc.project) return action.active === doc.active ? doc : { ...doc, active: action.active };
      return {
        ...doc,
        project: action.project,
        active: action.active,
        past: [...doc.past, doc.project].slice(-HISTORY_LIMIT),
        future: [],
      };
    case "outputEdit": {
      if (action.change.kind !== "media" && sameValue(action.change.before, action.change.after)) return doc;
      const updated = applyOutputStep(doc, action.change, true);
      if (updated === doc) return doc;
      return { ...updated, outputPast: [...doc.outputPast, action.change].slice(-HISTORY_LIMIT), outputFuture: [] };
    }
    case "outputUndo": {
      const change = doc.outputPast[doc.outputPast.length - 1];
      if (!change) return doc;
      const remaining = doc.outputPast.slice(0, -1);
      const videos = doc.project.videos ?? [];
      const index = change.kind === "media" ? videos.findIndex(({ id }) => id === change.asset.id) : -1;
      const asset = videos[index];
      if (asset && [doc.project, doc.gesture, ...doc.past, ...doc.future].some((project) => project && usesOutputMedia(project, asset.id))) {
        return { ...doc, outputPast: remaining };
      }
      const updated = applyOutputStep(doc, change, false);
      const redo = asset ? { kind: "media" as const, asset, index } : change;
      return { ...updated, outputPast: remaining, outputFuture: [redo, ...doc.outputFuture] };
    }
    case "outputRedo": {
      const [change, ...remaining] = doc.outputFuture;
      if (!change) return doc;
      const updated = applyOutputStep(doc, change, true);
      return { ...updated, outputPast: [...doc.outputPast, change], outputFuture: remaining };
    }
    case "graphs": {
      if (action.projectId !== doc.project.meta.id) return doc;
      const project = withGraphs(doc.project, action.graphs);
      if (project === doc.project) return doc;
      if (doc.saved && sameGraphs(project.vj?.graphs, doc.saved.vj?.graphs)
        && JSON.stringify(project) === JSON.stringify(doc.saved)) {
        return { ...doc, project: doc.saved };
      }
      return { ...doc, project };
    }
    case "controlled": {
      const before = doc.gesture ?? doc.project;
      if (!action.commit) return { ...doc, project: action.project, active: action.active, gesture: before };
      return { ...doc, gesture: undefined, project: action.project, active: action.active, past: [...doc.past, before].slice(-HISTORY_LIMIT), future: [] };
    }
    case "active":
      return action.id === doc.active ? doc : { ...doc, active: action.id };
    case "undo":
    case "redo": {
      const undo = action.type === "undo";
      const stack = undo ? doc.past : doc.future;
      for (let count = 1; count <= stack.length; count++) {
        const candidate = stack[undo ? stack.length - count : count - 1];
        const project = withGraphs(candidate, doc.project.vj?.graphs);
        // Rebasing an overlapping field can leave an older main-editor step with no other changes.
        if (doc.outputRebased && sameValue(project, doc.project)) continue;
        return {
          ...doc,
          project: doc.outputRebased ? savedOrProject(doc, project) : project,
          past: undo ? stack.slice(0, -count) : [...doc.past, doc.project],
          future: undo ? [doc.project, ...doc.future] : stack.slice(count),
        };
      }
      return stack.length ? { ...doc, [undo ? "past" : "future"]: [] } : doc;
    }
    case "saved": {
      const snapshot = action.snapshot ?? doc.project;
      // The links as the save wrote them, so the window and the backend hold the same project.
      const baseline = action.graphs === undefined ? snapshot : withGraphs(snapshot, action.graphs ?? undefined);
      const saved = { ...baseline, ...action.links, meta: action.meta };
      const project = doc.project === snapshot ? saved : { ...doc.project, meta: action.meta };
      return { ...doc, path: action.path, project, saved };
    }
  }
}

function savedOrProject(doc: Doc, project: Project): Project {
  return doc.saved && sameValue(project, doc.saved) ? doc.saved : project;
}

/** Independent edits must also survive undoing or redoing older main-editor snapshots. */
function applyOutputStep(doc: Doc, change: OutputChange, forward: boolean): Doc {
  const rebase = (project: Project) => withOutputChange(project, change, forward);
  const project = rebase(doc.project);
  if (project === doc.project) return doc;
  return {
    ...doc,
    project: savedOrProject(doc, project),
    outputRebased: true,
    past: doc.past.map(rebase),
    future: doc.future.map(rebase),
    gesture: doc.gesture && rebase(doc.gesture),
  };
}
