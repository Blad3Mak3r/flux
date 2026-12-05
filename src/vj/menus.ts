// The menu bar and the keys of a VJ show. It has no timeline, transport or tracks: its menus act on
// the grid (composition, decks, layers, clips) and its output, and its keys launch and stop clips.

import { fail } from "../state/fail";
import { openGraphWindow } from "../graph/api";
import type { MessageKey, Translate } from "../i18n/messages";
import { pickMediaPaths } from "../project/api";
import type { VjClip, VjGrid, VjGroup, VjLayer, VjSide } from "../project/types";
import { useDoc } from "../state/store";
import { changeHistory } from "../state/persist";
import { openSetup } from "../state/ui";
import type { MenuItem } from "../state/ui";
import { closeDocument, newDocument, openDocument, saveDocument } from "../state/workflows";
import { stop, toggle } from "../transport/playback";
import { exitItems, helpMenu, saveItems, undoRedoItems } from "../components/menus";
import { openMedia } from "../media/store";
import { escapeMap, toggleMapMode, useMap } from "./mapping";
import { clearClip, copyClip, columnOf, cutClip, pasteAt, useClipboard } from "./clipboard";
import { acceleratorOf, shortcutOf } from "./shortcuts";
import type { ShortcutAction } from "./shortcuts";
import { exportMappings, importMappings } from "./mapFile";
import { askName, managePresets, saveTemplate } from "./presets";
import { exportOutputPreset, importOutputPreset } from "../video/outputPreset";
import { fullscreenOn, saveSnapshot, toggleDisable, toggleTestCard, useOutput } from "./output";
import { usePreferences } from "../preferences/store";
import { startRecording, stopRecording, useRecord } from "./record";
import { useConvert } from "../state/video";
import { say } from "../state/ui";
import {
  edit, importVideos, launch, launchColumn, layoutApply, layoutClose, layoutDelete, layoutOpen, layoutReset, layoutSave, moveCrossfader,
  openPanels, showTab, stopLayer, useVj,
} from "./store";
import { FIXED_PANELS, kindTitle, panelTitle } from "./Dock";
import { MAX_MONITORS } from "./api";
import type { MonitorKind } from "./api";
import { groupName } from "./names";
import { toggleHardwareStats, useHardwareStats } from "./hardware";

const grid = (): VjGrid | undefined => useDoc.getState().project.vj;

/** The layer the inspector shows, or none. */
function selectedLayer(): VjLayer | undefined {
  const id = useVj.getState().layer;
  return grid()?.layers.find((layer) => layer.id === id);
}

/**
 * Puts the layers picked with Ctrl held in a new group, or the one the inspector shows when none is picked
 * (Resolume's New Group, Ctrl+G).
 */
export function groupSelected(): void {
  const { picked, layer } = useVj.getState();
  const layers = picked.length > 0 ? picked : layer ? [layer] : [];
  if (layers.length === 0) return;
  useVj.setState({ picked: [] });
  void edit({ op: "groupLayers", layers });
}

/** The group of the selected layer, or none. */
const groupOfLayer = (vj: VjGrid | undefined, layer: VjLayer | undefined): VjGroup | undefined =>
  vj?.groups?.find((group) => group.id === layer?.group);

/** The items of a layer's menu for its group: group it, move it to another, take it out. */
export function groupItems(t: Translate, vj: VjGrid | undefined, layer: VjLayer | undefined): MenuItem[] {
  if (!vj || !layer) return [];
  const move = (group: string | null) => void edit({ op: "layerGroup", layer: layer.id, group, to: null });
  const picked = useVj.getState().picked.length;
  return [
    { label: t("vj.group.new"), shortcut: acceleratorOf("newGroup"), run: groupSelected },
    ...(picked > 1 ? [{ label: t("vj.group.selected", { n: picked }), run: groupSelected }] : []),
    ...(vj.groups ?? []).filter((group) => group.id !== layer.group).map((group) => ({
      label: t("vj.group.moveTo", { name: groupName(t, vj, group) }),
      run: () => move(group.id),
    })),
    { label: t("vj.group.remove"), disabled: !layer.group, run: () => move(null) },
  ];
}

/** The clip the inspector shows and its layer, or none. */
function selectedClip(): { clip: VjClip; layer: VjLayer } | undefined {
  const id = useVj.getState().clip;
  for (const layer of grid()?.layers ?? []) {
    const clip = layer.clips?.find((c) => c.id === id);
    if (clip) return { clip, layer };
  }
}

/** Where imported media lands: the selected layer, or the first deck layer. */
function importTarget(): VjLayer | undefined {
  const vj = grid();
  return selectedLayer() ?? vj?.layers.find((layer) => !layer.global) ?? vj?.layers[0];
}

export async function importMedia(): Promise<void> {
  const layer = importTarget();
  if (!layer) return;
  try {
    await importVideos(await pickMediaPaths(), layer.id, null);
  } catch (err) {
    fail(err);
  }
}

/** Shows the deck `step` tabs away from the one shown, if there is one. */
export function stepDeck(step: number): void {
  const vj = grid();
  if (!vj) return;
  const at = vj.decks.findIndex((deck) => deck.id === vj.deck) + step;
  const deck = vj.decks[at];
  if (deck) void edit({ op: "selectDeck", deck: deck.id });
}

export const stopAll = () => void stopLayer(null);

export function launchSelected(): void {
  const found = selectedClip();
  if (found) void launch(found.clip.id, found.layer.id);
}

export function removeSelected(): void {
  const found = selectedClip();
  if (found) clearClip(found.clip);
}

function copySelected(): void {
  const found = selectedClip();
  if (found) copyClip(found.clip);
}

function cutSelected(): void {
  const found = selectedClip();
  if (found) cutClip(found.clip);
}

function duplicateSelected(): void {
  const found = selectedClip();
  if (found) void edit({ op: "duplicateClip", clip: found.clip.id });
}

/** Pastes into the selected clip's cell, or the selected empty slot. */
function pasteSelected(): void {
  const { slot } = useVj.getState();
  const found = selectedClip();
  const vj = grid();
  if (found && vj) {
    const column = columnOf(vj, found.layer, found.clip);
    if (column) pasteAt(found.layer.id, column);
  } else if (slot) {
    const [layer, column] = slot.split("/");
    pasteAt(layer, column);
  }
}

function toggleLayer(op: "layerBypass" | "layerSolo"): void {
  const layer = selectedLayer();
  if (!layer) return;
  const on = op === "layerBypass" ? !layer.bypass : !layer.solo;
  void edit({ op, layer: layer.id, on });
}

/** Output > Snapshot: saves the composition as a PNG and, when the preferences say so, adds it to the media. */
export async function snapshot(): Promise<void> {
  try {
    const saved = await saveSnapshot();
    say("status.snapshotSaved", { name: saved.path.split(/[\\/]/).pop() ?? saved.path });
    const layer = importTarget();
    if (layer && usePreferences.getState().saved.snapshotMedia) await importVideos([saved.path], layer.id, null);
  } catch (err) {
    fail(err);
  }
}

/** The Advanced Output: the screens, their slices and masks. */
export const openOutput = () => useVj.setState({ output: true });
export const closeOutput = () => useVj.setState({ output: false });

// ---- Menu bar ----

function fileMenu(t: Translate): MenuItem[] {
  return [
    { label: t("vj.menu.newVj"), shortcut: acceleratorOf("new"), run: () => newDocument(t, "vj") },
    { label: t("vj.menu.newCue"), run: () => newDocument(t, "timeline") },
    { label: t("vj.menu.newFromTemplate"), run: () => managePresets("templates") },
    { label: t("menu.open"), shortcut: acceleratorOf("open"), run: openDocument },
    "-",
    ...saveItems(t, acceleratorOf),
    { label: t("menu.close"), run: closeDocument },
    "-",
    { label: t("vj.menu.importMedia"), run: () => void importMedia() },
    { label: t("menu.media"), run: openMedia },
    { label: t("vj.menu.saveTemplate"), run: () => saveTemplate(t) },
    "-",
    { label: t("menu.setup"), run: () => openSetup() },
    ...exitItems(t),
  ];
}

/** Whether a paste has a clipboard and a cell to go to. */
const canPaste = (clip: unknown): boolean => useClipboard.getState().clip !== null && (!!clip || useVj.getState().slot !== null);

function editMenu(t: Translate): MenuItem[] {
  const clip = selectedClip();
  return [
    ...undoRedoItems(t, acceleratorOf),
    "-",
    { label: t("vj.clip.cut"), shortcut: acceleratorOf("cutClip"), disabled: !clip, run: cutSelected },
    { label: t("vj.clip.copy"), shortcut: acceleratorOf("copyClip"), disabled: !clip, run: copySelected },
    { label: t("vj.clip.paste"), shortcut: acceleratorOf("pasteClip"), disabled: !canPaste(clip), run: pasteSelected },
    { label: t("vj.clip.duplicate"), disabled: !clip, run: duplicateSelected },
    { label: t("vj.clip.remove"), shortcut: acceleratorOf("clearClip"), disabled: !clip, run: removeSelected },
    { label: t("menu.deselect"), disabled: !clip, run: () => useVj.setState({ clip: null, slot: null }) },
  ];
}

/** The timecode runs from here only on the internal clock. */
const internalClock = () => (grid()?.clock ?? "internal") === "internal";

/** Start or stop recording the composition; HAP, which the file uses, may be missing from this FFmpeg. */
function recordingItem(t: Translate): MenuItem {
  if (useRecord.getState().recording) return { label: t("vj.menu.recordStop"), run: () => void stopRecording() };
  const noHap = useConvert.getState().available === false;
  return { label: t(noHap ? "vj.menu.recordNoHap" : "vj.menu.recordStart"), disabled: noHap, run: startRecording };
}

function compositionMenu(t: Translate): MenuItem[] {
  const crossfader = useVj.getState().play.crossfader;
  const external = !internalClock();
  return [
    { label: t("vj.menu.stopAll"), run: stopAll },
    "-",
    recordingItem(t),
    "-",
    { heading: t("vj.menu.timecode") },
    { label: t("vj.menu.playPause"), disabled: external, run: () => void toggle() },
    { label: t("vj.menu.toStart"), disabled: external, run: () => void stop() },
    "-",
    { heading: t("vj.menu.crossfader") },
    { label: t("vj.menu.crossA"), checked: crossfader === 0, run: () => void moveCrossfader(0) },
    { label: t("vj.menu.crossMiddle"), checked: crossfader === 0.5, run: () => void moveCrossfader(0.5) },
    { label: t("vj.menu.crossB"), checked: crossfader === 1, run: () => void moveCrossfader(1) },
  ];
}

function deckMenu(t: Translate): MenuItem[] {
  const vj = grid();
  const decks = vj?.decks ?? [];
  const at = vj ? decks.findIndex((deck) => deck.id === vj.deck) : -1;
  const deck = decks[at];
  const columns = deck?.columns ?? [];
  return [
    { label: t("vj.deck.add"), shortcut: acceleratorOf("newDeck"), run: () => void edit({ op: "addDeck" }) },
    { label: t("vj.menu.addColumn"), shortcut: acceleratorOf("newColumn"), run: () => void edit({ op: "addColumn" }) },
    "-",
    { label: t("vj.menu.previousDeck"), disabled: at < 1, run: () => stepDeck(-1) },
    { label: t("vj.menu.nextDeck"), disabled: at === -1 || at === decks.length - 1, run: () => stepDeck(1) },
    {
      label: t("vj.menu.goToDeck"),
      disabled: decks.length < 2,
      submenu: decks.map((d, i) => ({
        label: d.name ?? t("vj.deck.default", { n: i + 1 }),
        checked: d.id === vj?.deck,
        run: () => void edit({ op: "selectDeck", deck: d.id }),
      })),
    },
    "-",
    {
      label: t("vj.menu.launchColumn"),
      disabled: columns.length === 0,
      submenu: columns.map((column, i) => ({
        label: `${i + 1}  ${column.name ?? ""}`.trim(),
        run: () => void launchColumn(column.id),
      })),
    },
    "-",
    { label: t("vj.deck.remove"), disabled: !deck || decks.length === 1, run: () => deck && void edit({ op: "removeDeck", deck: deck.id }) },
  ];
}

function layerMenu(t: Translate): MenuItem[] {
  const vj = grid();
  const layer = selectedLayer();
  const index = layer && vj ? vj.layers.indexOf(layer) : -1;
  const count = vj?.layers.length ?? 0;
  const side = (value: VjSide | null, key: MessageKey): MenuItem => ({
    label: t(key),
    checked: (layer?.crossfade ?? null) === value,
    disabled: !layer,
    run: () => layer && void edit({ op: "layerCrossfade", layer: layer.id, side: value }),
  });
  return [
    { label: t("vj.menu.addLayer"), shortcut: acceleratorOf("newLayer"), run: () => void edit({ op: "addLayer", global: false }) },
    { label: t("vj.menu.addGlobalLayer"), run: () => void edit({ op: "addLayer", global: true }) },
    { label: t("vj.group.menu"), disabled: !layer, submenu: groupItems(t, vj, layer) },
    {
      label: t("vj.group.ungroup"),
      disabled: !groupOfLayer(vj, layer),
      run: () => {
        const group = groupOfLayer(vj, layer);
        if (group) void edit({ op: "ungroup", group: group.id });
      },
    },
    "-",
    { heading: layer ? layer.name ?? t("vj.layer.default", { n: index + 1 }) : t("vj.menu.noLayer") },
    { label: t("vj.menu.bypass"), checked: !!layer?.bypass, disabled: !layer, run: () => toggleLayer("layerBypass") },
    { label: t("vj.menu.solo"), checked: !!layer?.solo, disabled: !layer, run: () => toggleLayer("layerSolo") },
    { label: t("vj.layer.eject"), disabled: !layer, run: () => layer && void stopLayer(layer.id) },
    {
      label: t(layer?.collapsed ? "vj.layer.expand" : "vj.layer.collapse"),
      disabled: !layer,
      run: () => layer && void edit({ op: "layerCollapse", layer: layer.id, on: !layer.collapsed }),
    },
    {
      label: t("vj.layer.side"),
      disabled: !layer,
      submenu: [side("a", "vj.menu.sideA"), side(null, "vj.menu.sideNone"), side("b", "vj.menu.sideB")],
    },
    "-",
    // Up is towards the top of the drawing, the end of the list.
    { label: t("vj.layer.up"), disabled: !layer || index === count - 1, run: () => layer && void edit({ op: "moveLayer", layer: layer.id, to: index + 1 }) },
    { label: t("vj.layer.down"), disabled: !layer || index < 1, run: () => layer && void edit({ op: "moveLayer", layer: layer.id, to: index - 1 }) },
    { label: t("vj.layer.remove"), disabled: !layer || count === 1, run: () => layer && void edit({ op: "removeLayer", layer: layer.id }) },
  ];
}

function clipMenu(t: Translate): MenuItem[] {
  const found = selectedClip();
  return [
    { label: t("vj.menu.launchClip"), disabled: !found, run: launchSelected },
    { label: t("vj.clip.duplicate"), disabled: !found, run: duplicateSelected },
    { label: t("vj.clip.remove"), shortcut: acceleratorOf("clearClip"), disabled: !found, run: removeSelected },
  ];
}

const FULLSCREEN = ["fullscreen1", "fullscreen2", "fullscreen3", "fullscreen4", "fullscreen5", "fullscreen6", "fullscreen7", "fullscreen8", "fullscreen9"] as const;

function outputMenu(t: Translate): MenuItem[] {
  const { disabled, testCard, displays, fullscreen } = useOutput.getState();
  return [
    { label: t("vj.menu.advancedOutput"), shortcut: acceleratorOf("output"), run: openOutput },
    { label: t("setup.video.presetImport"), run: () => void importOutputPreset(t) },
    { label: t("setup.video.presetExport"), run: () => void exportOutputPreset(t) },
    "-",
    { label: t("vj.menu.disableOutput"), shortcut: acceleratorOf("disableOutput"), checked: disabled, run: toggleDisable },
    { label: t("vj.menu.testCard"), shortcut: acceleratorOf("testCard"), checked: testCard, run: toggleTestCard },
    { label: t("vj.menu.snapshot"), shortcut: acceleratorOf("snapshot"), run: () => void snapshot() },
    "-",
    {
      label: t("vj.menu.fullscreen"),
      submenu: [
        { label: t("vj.menu.windowed"), checked: fullscreen === null, run: () => fullscreenOn(null) },
        "-",
        ...Array.from({ length: Math.max(displays, 1) }, (_, i): MenuItem => ({
          label: t("vj.menu.display", { n: i + 1 }),
          shortcut: i < FULLSCREEN.length ? acceleratorOf(FULLSCREEN[i]) : undefined,
          checked: fullscreen === i + 1,
          run: () => fullscreenOn(i + 1),
        })),
      ],
    },
  ];
}

/** The View menu's dock entries: which panels are open, new monitors and the layouts. */
function dockItems(t: Translate): MenuItem[] {
  const { layout } = useVj.getState();
  if (!layout) return [];
  const open = new Set(openPanels(layout.current.root));
  const monitors: MonitorKind[] = [{ type: "composition" }, { type: "preview" }, { type: "layer", layer: null }, { type: "group", group: null }];
  const saved = (run: (id: string) => void): MenuItem[] => layout.saved.map((item) => ({ label: item.name, run: () => run(item.id) }));
  return [
    {
      label: t("vj.menu.panels"),
      submenu: FIXED_PANELS.map((id): MenuItem => ({
        label: panelTitle(t, id, layout),
        shortcut: id === "composition" ? acceleratorOf("composition") : undefined,
        checked: open.has(id),
        run: () => void (open.has(id) ? layoutClose(id) : layoutOpen(id)),
      })),
    },
    {
      label: t("vj.menu.newMonitor"),
      disabled: layout.current.monitors.length >= MAX_MONITORS,
      submenu: monitors.map((kind): MenuItem => ({ label: kindTitle(t, kind), run: () => void layoutOpen("monitor", kind) })),
    },
    {
      label: t("vj.menu.layouts"),
      submenu: [
        ...layout.factory.map((item): MenuItem => ({ label: t(`vj.layout.${item.id}`), run: () => void layoutApply(item.id) })),
        ...(layout.saved.length > 0 ? ["-" as const, ...saved((id) => void layoutApply(id))] : []),
        "-",
        {
          label: t("vj.layout.save"),
          run: () => askName({
            title: t("vj.layout.saveTitle"), value: "", confirm: t("dialog.save"),
            run: async (name) => {
              await layoutSave(name);
              say("vj.layout.saved", { name });
            },
          }),
        },
        { label: t("vj.layout.delete"), disabled: layout.saved.length === 0, submenu: saved((id) => void layoutDelete(id)) },
        { label: t("vj.layout.reset"), run: () => void layoutReset() },
      ],
    },
  ];
}

function viewMenu(t: Translate): MenuItem[] {
  return [
    ...dockItems(t),
    "-",
    { label: t("graph.title"), run: () => void openGraphWindow().catch(fail) },
    { label: t("vj.stats.show"), checked: useHardwareStats.getState().shown, run: toggleHardwareStats },
    "-",
    { heading: t("vj.menu.control") },
    { label: t("vj.map.mode"), shortcut: acceleratorOf("mapMidi"), checked: useMap.getState().on, run: toggleMapMode },
    { label: t("vj.mapfile.import"), run: () => void importMappings() },
    { label: t("vj.mapfile.export"), run: () => void exportMappings() },
  ];
}

export const VJ_MENUS: { id: string; label: MessageKey; items: (t: Translate) => MenuItem[] }[] = [
  { id: "file", label: "menu.file", items: fileMenu },
  { id: "edit", label: "menu.edit", items: editMenu },
  { id: "composition", label: "vj.menu.composition", items: compositionMenu },
  { id: "deck", label: "vj.menu.deck", items: deckMenu },
  { id: "layer", label: "vj.menu.layer", items: layerMenu },
  { id: "clip", label: "vj.menu.clip", items: clipMenu },
  { id: "output", label: "vj.menu.output", items: outputMenu },
  { id: "view", label: "menu.view", items: viewMenu },
  { id: "help", label: "menu.help", items: helpMenu },
];

// ---- Keys ----

/** What each shortcut of `vj_shortcuts.json` does; the four map shortcuts all turn on the one map mode, as the source is learned from whatever is heard. */
const KEYS: Record<ShortcutAction, (t: Translate) => void> = {
  new: (t) => newDocument(t, "vj"),
  open: () => openDocument(),
  save: () => void saveDocument(false),
  saveAs: () => void saveDocument(true),
  undo: () => changeHistory("undo"),
  redo: () => changeHistory("redo"),
  newDeck: () => void edit({ op: "addDeck" }),
  newLayer: () => void edit({ op: "addLayer", global: false }),
  newGroup: groupSelected,
  newColumn: () => void edit({ op: "addColumn" }),
  copyClip: copySelected,
  cutClip: cutSelected,
  pasteClip: pasteSelected,
  clearClip: removeSelected,
  composition: () => showTab("composition"),
  mapKeys: toggleMapMode,
  mapMidi: toggleMapMode,
  mapOsc: toggleMapMode,
  mapDmx: toggleMapMode,
  output: openOutput,
  disableOutput: toggleDisable,
  testCard: toggleTestCard,
  snapshot: () => void snapshot(),
  fullscreen1: () => fullscreenOn(1),
  fullscreen2: () => fullscreenOn(2),
  fullscreen3: () => fullscreenOn(3),
  fullscreen4: () => fullscreenOn(4),
  fullscreen5: () => fullscreenOn(5),
  fullscreen6: () => fullscreenOn(6),
  fullscreen7: () => fullscreenOn(7),
  fullscreen8: () => fullscreenOn(8),
  fullscreen9: () => fullscreenOn(9),
  escape: () => void escapeMap(),
};

/**
 * The keys of a VJ show, called with no dialog open and nothing being typed in; `true` when it used the key. Only
 * Resolume's defaults are bound (`shortcuts.ts`); the timeline's keys mean nothing here, and every other key is the
 * user's to map.
 */
export function vjKeyDown(event: KeyboardEvent, t: Translate): boolean {
  const action = shortcutOf(event);
  if (!action) return false;
  event.preventDefault();
  KEYS[action]?.(t);
  return true;
}
