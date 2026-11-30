// The clip clipboard of the grid: the clip as the project sent it. Pasting hands it back whole to the backend, which
// makes the new clip (new ids) and places it; this is not the system clipboard.

import { create } from "zustand";
import type { VjClip, VjGrid, VjLayer } from "../project/types";
import { edit, useVj } from "./store";

export const useClipboard = create<{ clip: VjClip | null }>(() => ({ clip: null }));

export const copyClip = (clip: VjClip): void => useClipboard.setState({ clip });

/** Takes the clip off the grid; it stays selected nowhere. */
export function clearClip(clip: VjClip): void {
  if (useVj.getState().clip === clip.id) useVj.setState({ clip: null });
  void edit({ op: "removeClip", clip: clip.id });
}

export function cutClip(clip: VjClip): void {
  copyClip(clip);
  clearClip(clip);
}

/** Puts a copy of the clipboard's clip in the cell of `layer` under `column`, in place of what is there. */
export function pasteAt(layer: string, column: string): void {
  const { clip } = useClipboard.getState();
  if (clip) void edit({ op: "dropClips", sources: [{ kind: "copy", clip }], layer, at: { kind: "cell", column } });
}

/** The column of the deck shown that holds the clip's cell: a global layer's clip is by slot. */
export function columnOf(vj: VjGrid, layer: VjLayer, clip: VjClip): string | undefined {
  if (!layer.global) return clip.column;
  return vj.decks.find((deck) => deck.id === vj.deck)?.columns[clip.slot ?? -1]?.id;
}
