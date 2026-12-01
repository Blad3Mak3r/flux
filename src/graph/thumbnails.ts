// The live thumbnails of the nodes on the canvas. The backend draws the patch with a node as its
// output (`graph_thumbnail`); this asks for a few at a time, round robin, for the nodes in view,
// and paints what comes back. It runs only while the window is visible and `enabled`.

import { useCallback, useEffect, useRef } from "react";
import { picture } from "../vj/picture";
import { graphThumbnail } from "./api";
import type { GraphPatch } from "./api";

/** About 4 pictures a second, 2 at a time. */
const EVERY = 250;
const PER_TICK = 2;

export function useThumbnails({ patch, candidates, enabled, showInput }: {
  patch: GraphPatch;
  /** The nodes worth drawing now: image outputs that are in view. Asked on every tick. */
  candidates: () => string[];
  enabled: boolean;
  showInput: boolean;
}) {
  const latest = useRef({ patch, candidates });
  const canvases = useRef(new Map<string, HTMLCanvasElement>());
  const pictures = useRef(new Map<string, ImageData>());
  const cursor = useRef(0);
  useEffect(() => { latest.current = { patch, candidates }; });

  useEffect(() => {
    if (!enabled) return;
    let active = true;
    let timer: number | undefined;
    const paint = (id: string, image: ImageData) => {
      pictures.current.set(id, image);
      show(canvases.current.get(id), image);
    };
    async function tick() {
      timer = undefined;
      if (!active || document.visibilityState !== "visible") return;
      const started = performance.now();
      const ids = latest.current.candidates();
      for (const id of pictures.current.keys()) if (!latest.current.patch.nodes.some((node) => node.id === id)) pictures.current.delete(id);
      const batch = ids.length ? Array.from({ length: Math.min(PER_TICK, ids.length) }, (_, i) => ids[(cursor.current + i) % ids.length]) : [];
      cursor.current += PER_TICK;
      await Promise.all(batch.map(async (id) => {
        try {
          const bytes = await graphThumbnail(latest.current.patch, id, showInput);
          // Empty is a GPU still busy, one byte a show without a picture: the last picture stays.
          const image = bytes && bytes.byteLength > 1 ? picture(bytes) : null;
          if (active && image) paint(id, image);
        } catch {
          // A draft that cannot be drawn right now (a loop, a missing input): its pictures stay as they were.
        }
      }));
      if (active && timer === undefined) timer = window.setTimeout(tick, Math.max(0, EVERY - (performance.now() - started)));
    }
    const visibility = () => {
      window.clearTimeout(timer);
      timer = undefined;
      if (document.visibilityState === "visible") timer = window.setTimeout(tick, 0);
    };
    document.addEventListener("visibilitychange", visibility);
    visibility();
    return () => {
      active = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", visibility);
    };
  }, [enabled, showInput]);

  /** The ref of the canvas of node `id`; it shows the last picture right away. */
  return useCallback((id: string) => (canvas: HTMLCanvasElement | null) => {
    if (!canvas) {
      canvases.current.delete(id);
      return;
    }
    canvases.current.set(id, canvas);
    const image = pictures.current.get(id);
    if (image) show(canvas, image);
  }, []);
}

function show(canvas: HTMLCanvasElement | undefined, image: ImageData) {
  if (!canvas) return;
  if (canvas.width !== image.width) canvas.width = image.width;
  if (canvas.height !== image.height) canvas.height = image.height;
  canvas.getContext("2d")?.putImageData(image, 0, 0);
}
