import { openMedia } from "../media/store";
import { openShowCheck } from "../voice/ShowCheckDialog";
import { addOperator, addOrder, selectedOperatorTrack, operatorEdit } from "../voice/store";
// The items of every menu: the menu bar's and the ones a right click opens. They are built when the
// menu opens, from the latest state, and call the same functions the keyboard does.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { MessageKey, Translate } from "../i18n/messages";
import type { Cue } from "../live/api";
import type { AudioClip, Note, Track } from "../project/types";
import { addCueEvent, addCueTrack, removeCueEvent } from "../state/cues";
import { deleteSelection, deleteTrack, muteTrack, renameSelectedTrack, reorderTrack, setGain } from "../state/actions";
import { activeTimeline } from "../state/doc";
import { splitAtPlayhead } from "../state/clips";
import { zoomToFit } from "../state/items";
import { addMarkerAtPlayhead, addRegionFromSelection, stepMarker } from "../state/marks";
import { selectAll } from "../state/selection";
import { findItem } from "../state/selection";
import { useDoc } from "../state/store";
import { changeHistory } from "../state/persist";
import { isPlaying } from "../transport/store";
import {
  addTimeline,
  nudgeTimeline,
  openTimelineSettings,
  selectTimeline,
  stepTimeline,
} from "../state/timelines";
import {
  GRID_STEPS,
  RIPPLES,
  askRemoveTimeline,
  openAbout,
  openSetlists,
  openSetup,
  openTimelineEditor,
  rename,
  select,
  setGridStep,
  setRipple,
  setSnapSource,
  setView,
  toggleFollow,
  toggleInspector,
  toggleSnap,
  useUi,
  zoomBy,
} from "../state/ui";
import type { MenuItem } from "../state/ui";
import {
  addNoteAt,
  closeDocument,
  importAudioFiles,
  importVideoFiles,
  newDocument,
  openDocument,
  saveDocument,
} from "../state/workflows";
import { nominalFps } from "../timecode";
import { exportDiagnosticsFile, openLogFolder } from "../state/diagnostics";
import { exportCueSheetFile } from "../state/export";
import { openLtcDialog } from "../export/LtcDialog";
import { keyHint } from "../keymap/keys";
import { isShowLocked } from "../live/lockStore";
import { panic } from "../live/panic";
import { seek, stop, toggle } from "../transport/playback";
import { currentFrame } from "../transport/store";
import { DOCS_URL, ISSUES_URL } from "./links";
import { hasNativeWindow } from "./WindowControls";

/** The modifier key as this platform prints it, for shortcut hints. */
export const MOD_KEY = /Mac|iPhone|iPad/.test(navigator.platform) ? "⌘" : "Ctrl";

const ZOOM_STEP = 1.25;
const state = () => ({ doc: useDoc.getState(), ui: useUi.getState() });

/** The track of the selected clip or note, if anything is selected. */
function selectedTrack(): Track | null {
  const { doc, ui } = state();
  return (ui.selection && findItem(doc.project, ui.selection.id)?.track) || selectedOperatorTrack();
}

/** The magnet, ticked while it is on. Every menu of the timeline offers it. */
const snapItem = (t: Translate): MenuItem => ({
  label: t("context.snap"),
  shortcut: keyHint("toggleSnap"),
  checked: useUi.getState().snap,
  run: toggleSnap,
});

/** What the magnet pulls onto and how fine its grid is: the menu of the Snap control. */
export function snapMenu(t: Translate): MenuItem[] {
  const { snapSources, gridStep } = useUi.getState();
  const source = (key: keyof typeof snapSources): MenuItem => ({
    label: t(`snap.source.${key}`),
    checked: snapSources[key],
    run: () => setSnapSource(key, !snapSources[key]),
  });
  return [
    snapItem(t),
    "-",
    { heading: t("snap.to") },
    source("grid"),
    source("items"),
    source("playhead"),
    source("markers"),
    "-",
    { heading: t("snap.grid") },
    ...GRID_STEPS.map((step): MenuItem => ({
      label: t(`snap.step.${step}`),
      checked: gridStep === step,
      run: () => setGridStep(step),
    })),
  ];
}

/** What moving or deleting items shifts: the menu of the Ripple control. */
export function rippleMenu(t: Translate): MenuItem[] {
  const { ripple } = useUi.getState();
  return RIPPLES.map((mode): MenuItem => ({
    label: t(`ripple.mode.${mode}`),
    shortcut: mode === "off" ? keyHint("cycleRipple") : undefined,
    checked: ripple === mode,
    run: () => setRipple(mode),
  }));
}

/** Where a menu reads its shortcut hints from: the timeline's keymap or the VJ screen's fixed keys. */
export type ShortcutOf = (action: "save" | "saveAs" | "undo" | "redo") => string | undefined;

/** Save and Save as, the same in the menu bar of a cue show and of a VJ show. */
export const saveItems = (t: Translate, shortcut: ShortcutOf): MenuItem[] => [
  { label: t("menu.save"), shortcut: shortcut("save"), run: () => void saveDocument(false) },
  { label: t("menu.saveAs"), shortcut: shortcut("saveAs"), run: () => void saveDocument(true) },
];

/** Undo and Redo; both wait while the show is locked. */
export const undoRedoItems = (t: Translate, shortcut: ShortcutOf, locked = false): MenuItem[] => {
  const { past, future } = useDoc.getState();
  return [
    { label: t("menu.undo"), shortcut: shortcut("undo"), disabled: locked || past.length === 0, run: () => changeHistory("undo") },
    { label: t("menu.redo"), shortcut: shortcut("redo"), disabled: locked || future.length === 0, run: () => changeHistory("redo") },
  ];
};

/** The Exit row, after a rule, in a window that can close itself. */
export const exitItems = (t: Translate, disabled = false): MenuItem[] =>
  hasNativeWindow() ? ["-", { label: t("menu.exit"), disabled, run: () => void getCurrentWindow().close() }] : [];

const renameTrackItem = (t: Translate, track: Track): MenuItem => ({
  label: t("menu.renameTrack"),
  run: () => rename({ kind: "track", id: track.id }),
});

const muteItem = (t: Translate, track: Track): MenuItem => ({
  label: t(track.muted ? "menu.unmuteTrack" : "menu.muteTrack"),
  run: () => muteTrack(track.id),
});

// ---- Menu bar ----

function fileMenu(t: Translate): MenuItem[] {
  // A locked show cannot be replaced, closed or imported into; saving it is harmless.
  const locked = isShowLocked();
  return [
    { label: t("menu.new"), shortcut: keyHint("new"), disabled: locked, run: () => newDocument(t) },
    { label: t("menu.open"), shortcut: keyHint("open"), disabled: locked, run: openDocument },
    "-",
    ...saveItems(t, keyHint),
    { label: t("menu.close"), shortcut: keyHint("close"), disabled: locked, run: closeDocument },
    "-",
    {
      label: t("menu.import"),
      disabled: locked,
      submenu: [
        { label: t("menu.audio"), shortcut: keyHint("importAudio"), run: () => void importAudioFiles() },
        { label: t("menu.video"), run: () => void importVideoFiles() },
      ],
    },
    { label: t("menu.media"), run: openMedia },
    {
      label: t("menu.export"),
      submenu: [
        { label: t("menu.cueSheetActive"), run: () => void exportCueSheetFile("active", t) },
        { label: t("menu.cueSheetAll"), run: () => void exportCueSheetFile("all", t) },
        { label: t("menu.ltcWav"), run: () => openLtcDialog() },
      ],
    },
    "-",
    { label: t("menu.setup"), shortcut: keyHint("setup"), run: () => openSetup() },
    ...exitItems(t, locked),
  ];
}

function editMenu(t: Translate): MenuItem[] {
  const { ui } = state();
  return [
    ...undoRedoItems(t, keyHint, isShowLocked()),
    "-",
    { label: t("menu.split"), shortcut: keyHint("split"), disabled: ui.view !== "edit" || (ui.selection?.kind !== "clip" && ui.selection?.kind !== "video"), run: () => void splitAtPlayhead() },
    { label: t("menu.delete"), shortcut: keyHint("delete"), disabled: !ui.selection, run: deleteSelection },
    { label: t("menu.selectAll"), shortcut: keyHint("selectAll"), disabled: ui.view !== "edit", run: selectAll },
    { label: t("menu.deselect"), shortcut: keyHint("deselect"), disabled: !ui.selection, run: () => select(null) },
    "-",
    { label: t("ripple.label"), submenu: rippleMenu(t) },
  ];
}

/** Track creation shared by the menu bar and the empty header area. */
export function addTracksMenu(t: Translate): MenuItem[] {
  const editing = state().ui.view === "edit";
  return [
    { label: t("menu.addSong"), shortcut: keyHint("importAudio"), run: () => void importAudioFiles() },
    { label: t("menu.addNote"), shortcut: keyHint("addNote"), disabled: !editing, run: () => addNoteAt(t) },
    { label: t("voice.addTrack"), disabled: !editing, run: () => void addOperator(t("track.kind.operator")) },
    { label: t("menu.addMidiTrack"), disabled: !editing, run: () => void addCueTrack("midi", t("track.kind.midi")) },
    { label: t("menu.addOscTrack"), disabled: !editing, run: () => void addCueTrack("osc", t("track.kind.osc")) },
    { label: t("menu.addDmxTrack"), disabled: !editing, run: () => void addCueTrack("dmx", t("track.kind.dmx")) },
  ];
}

function trackMenu(t: Translate): MenuItem[] {
  const track = selectedTrack();
  const editing = state().ui.view === "edit";
  const index = track ? activeTimeline(state().doc).tracks.indexOf(track) : -1;
  const last = activeTimeline(state().doc).tracks.length - 1;
  return [
    { heading: t("menu.section.add") },
    ...addTracksMenu(t),
    "-",
    // Names the track the rows below act on, so nobody renames or deletes the wrong one.
    { heading: track ? track.name || t("menu.untitledTrack") : t("menu.noTrack") },
    {
      label: t("menu.renameTrack"),
      shortcut: keyHint("renameTrack"),
      disabled: !editing || !track,
      run: renameSelectedTrack,
    },
    {
      label: t(track?.muted ? "menu.unmuteTrack" : "menu.muteTrack"),
      disabled: !track,
      run: () => track && muteTrack(track.id),
    },
    {
      label: t("menu.moveTrackUp"),
      disabled: !editing || index < 1,
      run: () => track && reorderTrack(track.id, index - 1),
    },
    {
      label: t("menu.moveTrackDown"),
      disabled: !editing || index === -1 || index === last,
      run: () => track && reorderTrack(track.id, index + 1),
    },
    { label: t("menu.deleteTrack"), disabled: !track, run: () => track && deleteTrack(track.id) },
  ];
}

/** What the Timeline menu of the bar offers, for the active timeline. */
function timelineBarMenu(t: Translate): MenuItem[] {
  const { project } = state().doc;
  const timeline = activeTimeline(state().doc);
  const active = timeline.id;
  return [
    { label: t("menu.timeline.new"), run: () => void addTimeline(t) },
    "-",
    { heading: timeline.name || t("timeline.default") },
    { label: t("menu.timeline.rename"), run: () => void openTimelineSettings(active) },
    { label: t("menu.timeline.delete"), disabled: project.timelines.length === 1, run: () => askRemoveTimeline(active) },
    "-",
    ...moveItems(t, active),
    "-",
    { label: t("menu.timeline.previous"), shortcut: keyHint("previousTimeline"), run: () => void stepTimeline(-1) },
    { label: t("menu.timeline.next"), shortcut: keyHint("nextTimeline"), run: () => void stepTimeline(1) },
    { label: t("menu.timeline.goTo"), disabled: project.timelines.length < 2, submenu: allTimelinesMenu(t) },
  ];
}

/** Every timeline with the active one ticked: the way to reach one that scrolled out of the strip. */
export function allTimelinesMenu(t: Translate): MenuItem[] {
  const doc = state().doc;
  const active = activeTimeline(doc).id;
  return doc.project.timelines.map((timeline) => ({
    label: timeline.name || t("timeline.default"),
    checked: timeline.id === active,
    run: () => void selectTimeline(timeline.id),
  }));
}

/** Move left and right, for whoever does not drag: disabled at the ends and while the show plays. */
function moveItems(t: Translate, id: string): MenuItem[] {
  const { timelines } = state().doc.project;
  const index = timelines.findIndex((timeline) => timeline.id === id);
  const locked = isPlaying();
  return [
    { label: t("timeline.moveLeft"), disabled: locked || index < 1, run: () => void nudgeTimeline(id, -1) },
    {
      label: t("timeline.moveRight"),
      disabled: locked || index === -1 || index === timelines.length - 1,
      run: () => void nudgeTimeline(id, 1),
    },
  ];
}

/** The right-click menu of a timeline tab. */
export function timelineMenu(t: Translate, id: string): MenuItem[] {
  return [
    { label: t("timeline.rename"), run: () => void openTimelineSettings(id) },
    ...moveItems(t, id),
    "-",
    { label: t("timeline.delete"), disabled: state().doc.project.timelines.length === 1, run: () => askRemoveTimeline(id) },
  ];
}

function viewMenu(t: Translate): MenuItem[] {
  const { view, collapsed, follow, detached, editSurface } = state().ui;
  const locked = isPlaying();
  const editing = view === "edit";
  return [
    { label: t("view.edit"), shortcut: keyHint("viewEdit"), checked: editing, disabled: (locked && !editing) || isShowLocked(), run: () => setView("edit") },
    { label: t("view.live"), shortcut: keyHint("viewLive"), checked: !editing, disabled: locked && editing, run: () => setView("live") },
    "-",
    { label: t("menu.view.timeline"), checked: editing && editSurface === "timeline", disabled: !editing, run: openTimelineEditor },
    { label: t("show.workspace"), checked: editing && editSurface === "setlists", disabled: locked, run: openSetlists },
    "-",
    { label: t("timeline.zoomIn"), shortcut: keyHint("zoomIn"), run: () => zoomBy(ZOOM_STEP) },
    { label: t("timeline.zoomOut"), shortcut: keyHint("zoomOut"), run: () => zoomBy(1 / ZOOM_STEP) },
    { label: t("menu.zoomFit"), shortcut: keyHint("zoomFit"), disabled: !editing, run: () => void zoomToFit() },
    "-",
    { label: t("inspector.legend"), shortcut: keyHint("toggleInspector"), checked: !collapsed, run: toggleInspector },
    { label: t("timeline.follow"), checked: follow && !detached, run: toggleFollow },
    { label: t("context.snap"), submenu: snapMenu(t) },
  ];
}

function transportMenu(t: Translate): MenuItem[] {
  const second = () => nominalFps(activeTimeline(useDoc.getState()).timecode.frameRate);
  const by = (frames: () => number) => () => seek(currentFrame() + frames());
  return [
    { label: t("menu.playPause"), shortcut: keyHint("playPause"), run: () => void toggle() },
    { label: t("menu.stop"), shortcut: keyHint("stop"), run: () => void stop() },
    "-",
    { label: t("menu.frameBack"), shortcut: keyHint("frameBack"), run: by(() => -1) },
    { label: t("menu.frameForward"), shortcut: keyHint("frameForward"), run: by(() => 1) },
    { label: t("menu.secondBack"), shortcut: keyHint("secondBack"), run: by(() => -second()) },
    { label: t("menu.secondForward"), shortcut: keyHint("secondForward"), run: by(second) },
    "-",
    { label: t("marks.menu.addMarkerAtPlayhead"), shortcut: keyHint("addMarker"), run: () => void addMarkerAtPlayhead(t) },
    { label: t("marks.menu.previousMarker"), shortcut: keyHint("previousMarker"), run: () => void stepMarker(false) },
    { label: t("marks.menu.nextMarker"), shortcut: keyHint("nextMarker"), run: () => void stepMarker(true) },
    { label: t("marks.menu.regionFromSelection"), shortcut: keyHint("addRegion"), run: () => void addRegionFromSelection(t) },
    "-",
    { label: t("check.title"), disabled: isPlaying(), run: openShowCheck },
    "-",
    { label: t("panic.label"), shortcut: keyHint("panic"), run: () => void panic(t) },
  ];
}

export function helpMenu(t: Translate): MenuItem[] {
  const web = hasNativeWindow();
  return [
    { label: t("menu.docs"), disabled: !web, run: () => void openUrl(DOCS_URL) },
    { label: t("menu.reportIssue"), disabled: !web, run: () => void openUrl(ISSUES_URL) },
    "-",
    { label: t("menu.openLogs"), run: () => void openLogFolder() },
    { label: t("menu.exportDiagnostics"), run: () => void exportDiagnosticsFile() },
    "-",
    { label: t("about.open"), run: openAbout },
  ];
}

export const BAR_MENUS: { id: string; label: MessageKey; items: (t: Translate) => MenuItem[] }[] = [
  { id: "file", label: "menu.file", items: fileMenu },
  { id: "edit", label: "menu.edit", items: editMenu },
  { id: "track", label: "menu.track", items: trackMenu },
  { id: "timeline", label: "menu.timeline", items: timelineBarMenu },
  { id: "view", label: "menu.view", items: viewMenu },
  { id: "transport", label: "menu.transport", items: transportMenu },
  { id: "help", label: "menu.help", items: helpMenu },
];

// ---- Right click ----

const deleteNote = (id: string) => () => {
  select({ kind: "note", id });
  deleteSelection();
};

/** An audio track: its clip and its header offer the same, the clip with a way to its start. */
export function audioMenu(t: Translate, track: Track, clip?: AudioClip): MenuItem[] {
  const { start } = activeTimeline(useDoc.getState()).timecode;
  return [
    ...(track.kind.type === "operator" ? [{ label: t("voice.addOrder"), run: () => void addOrder(track.id, currentFrame() - start) }] : []),
    ...(clip
      ? [
          { label: t("context.goToStart"), run: () => seek(start + clip.start) },
          { label: t("menu.split"), shortcut: keyHint("split"), run: () => void splitAtPlayhead() },
          { label: t("context.renameClip"), run: () => rename({ kind: "clip", id: clip.id }) },
        ]
      : []),
    renameTrackItem(t, track),
    muteItem(t, track),
    { label: t("context.resetVolume"), disabled: (track.gainDb ?? 0) === 0, run: () => setGain(track.id, 0) },
    "-",
    { label: t(track.kind.type === "operator" ? "menu.deleteTrack" : "context.deleteSong"), run: () => deleteTrack(track.id) },
    "-",
    snapItem(t),
  ];
}

export function operatorOrderMenu(t: Translate, track: Track, id: string): MenuItem[] {
  return [
    { label: t("voice.duplicate"), run: () => void operatorEdit({ op: "duplicateOrder", id }) },
    muteItem(t, track),
    "-",
    { label: t("inspector.delete"), run: () => { select({ kind: "operator", id }); deleteSelection(); } },
  ];
}

export function noteMenu(t: Translate, track: Track, note: Note): MenuItem[] {
  const { start } = activeTimeline(useDoc.getState()).timecode;
  return [
    { label: t("context.goToNote"), run: () => seek(start + note.at) },
    muteItem(t, track),
    "-",
    { label: t("context.deleteNote"), run: deleteNote(note.id) },
    "-",
    snapItem(t),
  ];
}

export function notesTrackMenu(t: Translate, track: Track): MenuItem[] {
  return [
    { label: t("menu.addNote"), run: () => addNoteAt(t, currentFrame(), track.id) },
    renameTrackItem(t, track),
    muteItem(t, track),
    "-",
    { label: t("menu.deleteTrack"), run: () => deleteTrack(track.id) },
    "-",
    snapItem(t),
  ];
}

/** A video track: only the track's own actions until clips can be placed on it. */
export function videoTrackMenu(t: Translate, track: Track): MenuItem[] {
  return [renameTrackItem(t, track), muteItem(t, track), "-", { label: t("menu.deleteTrack"), run: () => deleteTrack(track.id) }, "-", snapItem(t)];
}

const HERE = { midi: "context.addMidiHere", osc: "context.addOscHere", dmx: "context.addDmxHere" } as const;

/** A MIDI, OSC or DMX track: its header offers an event at the playhead and the track's own actions. */
export function cueTrackMenu(t: Translate, track: Track): MenuItem[] {
  const kind = track.kind.type === "osc" ? "osc" : track.kind.type === "dmx" ? "dmx" : "midi";
  return [
    {
      label: t(HERE[kind]),
      run: () => void addCueEvent(kind, currentFrame(), t(`track.kind.${kind}`), track.id),
    },
    renameTrackItem(t, track),
    muteItem(t, track),
    "-",
    { label: t("menu.deleteTrack"), run: () => deleteTrack(track.id) },
    "-",
    snapItem(t),
  ];
}

/** One MIDI or OSC event on its lane. */
export function eventMenu(t: Translate, track: Track, id: string, at: number): MenuItem[] {
  const { start } = activeTimeline(useDoc.getState()).timecode;
  return [
    { label: t("context.goToEvent"), run: () => seek(start + at) },
    muteItem(t, track),
    "-",
    { label: t("context.deleteEvent"), run: () => void removeCueEvent(id) },
    "-",
    snapItem(t),
  ];
}

/** Empty timeline; on a notes, MIDI or OSC lane `here` is the frame under the pointer. */
export function emptyMenu(
  t: Translate,
  here?: { frame: number; trackId: string; kind: "notes" | "midi" | "osc" | "dmx" | "operator" },
): MenuItem[] {
  return [
    here?.kind === "operator" ? { label: t("voice.addOrder"), run: () => void addOrder(here.trackId, here.frame - activeTimeline(useDoc.getState()).timecode.start) } :
    here?.kind === "midi" || here?.kind === "osc" || here?.kind === "dmx"
      ? {
          label: t(HERE[here.kind]),
          run: () => void addCueEvent(here.kind as "midi" | "osc" | "dmx", here.frame, t(`track.kind.${here.kind as "midi" | "osc" | "dmx"}`), here.trackId),
        }
      : here
        ? { label: t("context.addNoteHere"), run: () => addNoteAt(t, here.frame, here.trackId) }
        : { label: t("menu.addNote"), run: () => addNoteAt(t) },
    { label: t("menu.importAudio"), run: () => void importAudioFiles() },
    "-",
    snapItem(t),
  ];
}

export const cueMenu = (t: Translate, cue: Cue): MenuItem[] => [
  { label: t("context.goToCue"), run: () => seek(cue.frame) },
];

export function textMenu(t: Translate, field: HTMLInputElement | HTMLTextAreaElement): MenuItem[] {
  const selected = (field.selectionStart ?? 0) !== (field.selectionEnd ?? 0);
  const editable = !field.readOnly && !field.disabled;
  return [
    { label: t("context.cut"), disabled: !selected || !editable, run: () => document.execCommand("cut") },
    { label: t("context.copy"), disabled: !selected, run: () => document.execCommand("copy") },
    {
      label: t("context.paste"),
      disabled: !editable,
      // The webview may refuse to read the clipboard; Ctrl+V still pastes then.
      run: () =>
        void navigator.clipboard
          .readText()
          .then((text) => document.execCommand("insertText", false, text))
          .catch(() => undefined),
    },
    "-",
    { label: t("context.selectAll"), run: () => field.select() },
  ];
}
