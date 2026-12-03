// Where a drop on the grid would land, from the pointer: the middle of a cell is that cell, its left or
// right edge is the gap between two clips (a new column goes there), and the zone after the last
// column of a layer adds columns at the end. Pointer geometry only: the backend does the placing.
// The same state is lit for drags inside the window and for files from the file explorer.

import { create } from "zustand";
import { dropLibraryMedia, edit } from "./store";
import type { DropAt, DropSource } from "./api";
import type { Dragged } from "./shared";

/** What the grid lights: the layer and the place under the pointer, or nothing. */
interface GridDrop {
  layer: string | null;
  at: DropAt | null;
  /** The pointer is on the layer's end zone, not on the edge of its last cell. */
  zone: boolean;
}

export const NO_DROP: GridDrop = { layer: null, at: null, zone: false };

export const useGridDrop = create<GridDrop>(() => NO_DROP);

/** Pixels of a cell's left and right edge that mean "between clips". */
const EDGE = 12;

/** The drop under the point, in client pixels, or `null` when it is not over a cell or an end zone. */
export function dropAtPoint(x: number, y: number): GridDrop | null {
  const el = document.elementFromPoint(x, y);
  const zone = el?.closest<HTMLElement>("[data-drop-end]");
  if (zone?.dataset.dropLayer) return { layer: zone.dataset.dropLayer, at: { kind: "end" }, zone: true };
  const cell = el?.closest<HTMLElement>("[data-drop-column]");
  const { dropLayer: layer, dropColumn: column, dropNext: next } = cell?.dataset ?? {};
  if (!cell || !layer || !column) return null;
  const rect = cell.getBoundingClientRect();
  const edge = Math.min(EDGE, rect.width / 4);
  if (x - rect.left < edge) return { layer, at: { kind: "before", column }, zone: false };
  if (rect.right - x < edge) return { layer, at: next ? { kind: "before", column: next } : { kind: "end" }, zone: false };
  return { layer, at: { kind: "cell", column }, zone: false };
}

/** Drops what was dragged inside the window: its sources, in order, one undo step. */
export function dropDragged(dragged: Dragged, layer: string, at: DropAt): Promise<boolean> {
  if ("paths" in dragged) return dropLibraryMedia(dragged.paths, layer, at);
  const sources: DropSource[] =
    "clip" in dragged ? [{ kind: "clip", clip: dragged.clip }]
    : "generator" in dragged ? [{ kind: "generator", generator: dragged.generator }]
    : dragged.assets.map((asset) => ({ kind: "video", asset }));
  return edit({ op: "dropClips", sources, layer, at });
}
