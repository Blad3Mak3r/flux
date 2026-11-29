// The live picture and the editable overlay share the same stage coordinates.

import { useEffect, useRef, useState } from "react";
import type { CSSProperties, PointerEvent } from "react";
import { useT } from "../i18n";
import { at } from "../setup/MappingEditor";
import { useDoc } from "../state/store";
import { mappingPreview, mappingTransform } from "../video/mapping";
import type { MappingPreview, MappingTransform, Mask, Point, Size, Slice, VideoScreen } from "../video/mapping";
import { drawScreen } from "./OutputPreview";
import type { Live } from "./OutputPreview";
import type { OutputToolsSettings, TransformMode } from "./OutputTools";
import { shortcutOf } from "./shortcuts";
import { NO_SELECTION, pickPoint, pickSurface, sameSurface } from "./outputSelection";
import type { OutputSelection, Stage, Surface } from "./outputSelection";

const pct = (value: number) => `${value * 100}%`;
const polygon = (points: Point[]) => points.map((point) => `${point.x},${point.y}`).join(" ");
const EMPTY_SLICES: Slice[] = [];
const EMPTY_MASKS: Mask[] = [];
const PREVIEW_WIDTH = 1280;
const BOUNDS_CORNERS = [{ x: 0, y: 0 }, { x: 1, y: 0 }, { x: 1, y: 1 }, { x: 0, y: 1 }];

function visibleBounds(points: Point[]) {
  if (points.length < 2) return undefined;
  let left = Infinity;
  let right = -Infinity;
  let top = Infinity;
  let bottom = -Infinity;
  for (const { x, y } of points) {
    left = Math.min(left, x);
    right = Math.max(right, x);
    top = Math.min(top, y);
    bottom = Math.max(bottom, y);
  }
  return { x: left, y: top, width: right - left, height: bottom - top };
}

interface Gesture {
  pointer: number;
  screen: VideoScreen;
  project: ReturnType<typeof useDoc.getState>["project"];
  transform: MappingTransform;
  offset: Point;
  latest: MappingTransform | null;
  moved: boolean;
}

export function Stages({
  stage, screen, size, live, selection, settings, mode, onSelection,
}: {
  stage: Stage;
  screen: VideoScreen;
  size: Size;
  live: Live;
  selection: OutputSelection;
  settings: OutputToolsSettings;
  mode: TransformMode;
  onSelection: (selection: OutputSelection) => void;
}) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const drag = useRef<Gesture | null>(null);
  const previewPending = useRef(false);
  const commitPending = useRef(false);
  const mounted = useRef(false);
  const [draft, setDraft] = useState<MappingPreview | null>(null);
  const slices = screen.slices ?? EMPTY_SLICES;
  const masks = screen.masks ?? EMPTY_MASKS;
  const edits = new Map(draft?.edits.map((edit) => [edit.id, edit]));
  const drawnSlices = slices.map((slice) => {
    const edit = edits.get(slice.id);
    if (edit?.kind === "sliceInput") return { ...slice, input: edit.input };
    return edit?.kind === "sliceOutput" ? { ...slice, corners: edit.corners } : slice;
  });
  const drawnMasks = masks.map((mask) => {
    const edit = edits.get(mask.id);
    return edit?.kind === "mask" ? { ...mask, points: edit.points } : mask;
  });
  const single = selection.surfaces.length === 1 ? selection.surfaces[0] : undefined;
  const drawnSlice = single?.kind === "slice" ? drawnSlices.find((slice) => slice.id === single.id) : undefined;
  const drawnMask = single?.kind === "mask" ? drawnMasks.find((mask) => mask.id === single.id) : undefined;
  const grid = { x: settings.gridWidth / size.width, y: settings.gridHeight / size.height };
  const selected = (kind: Surface["kind"], id: string) => selection.surfaces.some((item) => sameSurface(item, { kind, id }));
  const bounds = visibleBounds(stage === "input"
    ? drawnSlices.filter(({ id }) => selected("slice", id)).flatMap(({ input }) => [input, { x: input.x + input.width, y: input.y + input.height }])
    : selection.points.length
      ? (drawnSlice?.corners ?? drawnMask?.points ?? []).filter((_, index) => selection.points.includes(index))
      : [...drawnSlices.filter(({ id }) => selected("slice", id)).flatMap(({ corners }) => corners),
        ...drawnMasks.filter(({ id }) => selected("mask", id)).flatMap(({ points }) => points)]);

  const draw = () => {
    const target = canvas.current;
    const context = target?.getContext("2d");
    if (!target || !context) return;
    if (stage === "input") {
      const width = live.source.width || 1;
      const height = live.source.height || 1;
      if (target.width !== width || target.height !== height) {
        target.width = width;
        target.height = height;
      }
      context.clearRect(0, 0, width, height);
      context.drawImage(live.source, 0, 0);
    } else {
      const height = Math.round((PREVIEW_WIDTH * size.height) / size.width);
      if (target.width !== PREVIEW_WIDTH || target.height !== height) {
        target.width = PREVIEW_WIDTH;
        target.height = height;
      }
      drawScreen(context, live.source, drawnSlices, drawnMasks);
    }
  };

  const drawRef = useRef(draw);
  drawRef.current = draw;
  useEffect(() => live.subscribe(() => drawRef.current()), [live]);
  useEffect(() => drawRef.current());
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      drag.current = null;
    };
  }, []);

  // At most one preview is in flight. Pointer events replace the queued intent with its latest position.
  const flushPreview = () => {
    const active = drag.current;
    const request = active?.latest;
    if (!active || !request || previewPending.current) return;
    active.latest = null;
    previewPending.current = true;
    void mappingPreview(active.screen, request)
      .then((preview) => {
        if (drag.current === active) setDraft(preview);
      })
      .catch(() => {
        if (drag.current === active) setDraft(null);
      })
      .finally(() => {
        previewPending.current = false;
        flushPreview();
      });
  };

  const select = (kind: Surface["kind"], id: string, extend: boolean, point?: number) => {
    const surface = { kind, id };
    return point === undefined
      ? pickSurface(selection, surface, extend, true)
      : pickPoint(selection, surface, point, extend);
  };

  const begin = (event: PointerEvent<Element>, surface?: Surface, point?: number, tool = mode, handle?: { from: Point; anchor: Point }) => {
    const stageBox = box.current;
    if (event.button !== 0 || !stageBox || drag.current || commitPending.current) return;
    event.stopPropagation();
    event.preventDefault();
    const next = surface ? select(surface.kind, surface.id, event.shiftKey, point) : selection;
    if (surface) onSelection(next);
    stageBox.focus({ preventScroll: true });
    if (surface && event.shiftKey) return;

    const { width, height } = stageBox.getBoundingClientRect();
    if (!width || !height) return;
    const pointer = at(event, stageBox);
    const from = handle?.from ?? pointer;
    const targets: MappingTransform["targets"] = next.surfaces.map((item) => {
      if (stage === "input") return { kind: "sliceInput", id: item.id };
      return {
        kind: item.kind === "slice" ? "sliceOutput" : "mask",
        id: item.id,
        points: next.points.length ? next.points : undefined,
      };
    });
    const transform: MappingTransform = {
      targets,
      viewport: { width, height },
      gesture: { kind: tool, from, to: from, anchor: handle?.anchor },
    };
    drag.current = {
      pointer: event.pointerId, screen, project: useDoc.getState().project, transform,
      offset: { x: from.x - pointer.x, y: from.y - pointer.y }, latest: null, moved: false,
    };
    stageBox.setPointerCapture(event.pointerId);
  };

  const atPointer = (event: PointerEvent<HTMLDivElement>, active: Gesture): MappingTransform => {
    const pointer = at(event, event.currentTarget);
    return {
      ...active.transform,
      gesture: { ...active.transform.gesture, to: { x: pointer.x + active.offset.x, y: pointer.y + active.offset.y } },
      snap: settings.snap !== event.altKey ? { grid, geometry: true, tolerance: settings.snapDistance } : undefined,
    };
  };

  const move = (event: PointerEvent<HTMLDivElement>) => {
    const active = drag.current;
    if (active?.pointer !== event.pointerId) return;
    const request = atPointer(event, active);
    const { from, to } = request.gesture;
    const { width, height } = request.viewport;
    if (!active.moved && Math.hypot((to.x - from.x) * width, (to.y - from.y) * height) < 3) return;
    active.moved = true;
    active.latest = request;
    flushPreview();
  };

  const cancel = () => {
    const active = drag.current;
    drag.current = null;
    setDraft(null);
    if (active && box.current?.hasPointerCapture(active.pointer)) box.current.releasePointerCapture(active.pointer);
  };

  const end = (event: PointerEvent<HTMLDivElement>) => {
    const active = drag.current;
    if (active?.pointer !== event.pointerId) return;
    drag.current = null;
    if (!active.moved) return setDraft(null);
    commitPending.current = true;
    void mappingTransform(screen.id, atPointer(event, active), active.project).finally(() => {
      commitPending.current = false;
      if (mounted.current) setDraft(null);
    });
  };

  const handle = (item: Slice | Mask, kind: Surface["kind"], point: Point, index: number) => {
    const label = t(kind === "slice" ? "setup.video.corner" : "setup.video.maskPoint", { name: item.name, n: index + 1 });
    return (
      <button key={index} type="button" className={`mapping-handle mapping-${kind === "slice" ? "corner" : "point"}`}
        data-corner={kind === "slice" ? index : undefined} aria-label={label} title={label}
        aria-pressed={selection.points.includes(index)} data-selected={selection.points.includes(index)}
        style={{ left: pct(point.x), top: pct(point.y) }}
        onPointerDown={(event) => begin(event, { kind, id: item.id }, index)}
        onClick={(event) => { if (event.detail === 0) onSelection(select(kind, item.id, event.shiftKey, index)); }} />
    );
  };

  return (
    <div className="vj-ao-fit">
      <div className="vj-ao-canvas" ref={box} tabIndex={0} aria-label={t(stage === "input" ? "vj.ao.input" : "vj.ao.output")}
        data-tool={mode}
        style={{ aspectRatio: `${size.width} / ${size.height}`, "--ar": size.width / size.height } as CSSProperties}
        onPointerMove={move} onPointerUp={end}
        onPointerCancel={cancel} onLostPointerCapture={() => { if (drag.current) cancel(); }}
        onPointerDown={(event) => {
          if (event.button !== 0 || commitPending.current) return;
          box.current?.focus({ preventScroll: true });
          onSelection(NO_SELECTION);
        }}
        onKeyDown={(event) => {
          const action = shortcutOf(event.nativeEvent);
          if ((action === "undo" || action === "redo") && (drag.current || commitPending.current)) {
            event.preventDefault();
            event.stopPropagation();
            if (drag.current) cancel();
            return;
          }
          if (event.key !== "Escape" || (!drag.current && !selection.surfaces.length)) return;
          event.preventDefault();
          event.stopPropagation();
          if (drag.current) cancel();
          else onSelection(NO_SELECTION);
        }}>
        <canvas ref={canvas} className="vj-ao-picture" />
        {settings.grid && <div className="vj-ao-grid" aria-hidden="true"
          style={{ "--step-x": pct(grid.x), "--step-y": pct(grid.y) } as CSSProperties} />}
        {stage === "input" ? drawnSlices.map((slice) => {
          const rect = slice.input;
          const on = selected("slice", slice.id);
          return (
            <div key={slice.id} className="mapping-rect" data-selected={on} data-hidden={slice.hidden ?? false}
              style={{ left: pct(rect.x), top: pct(rect.y), width: pct(rect.width), height: pct(rect.height) }}
              onPointerDown={(event) => begin(event, { kind: "slice", id: slice.id })}>
              <span className="mapping-label">{slice.name}</span>
            </div>
          );
        }) : (
          <>
            <svg className="mapping-quads" viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true">
              {drawnSlices.map((slice) => (
                <polygon key={slice.id} points={polygon(slice.corners)} data-selected={selected("slice", slice.id)}
                  data-hidden={slice.hidden ?? false} vectorEffect="non-scaling-stroke"
                  onPointerDown={(event) => begin(event, { kind: "slice", id: slice.id })} />
              ))}
              {drawnMasks.map((mask) => (
                <polygon key={mask.id} className="mapping-mask" points={polygon(mask.points)} data-selected={selected("mask", mask.id)}
                  data-hidden={mask.hidden ?? false} data-invert={mask.invert ?? false} vectorEffect="non-scaling-stroke"
                  onPointerDown={(event) => begin(event, { kind: "mask", id: mask.id })} />
              ))}
            </svg>
            {drawnSlice?.corners.map((point, index) => handle(drawnSlice, "slice", point, index))}
            {drawnMask?.points.map((point, index) => handle(drawnMask, "mask", point, index))}
          </>
        )}
        {bounds && <div className="vj-ao-bounds"
          style={{ left: pct(bounds.x), top: pct(bounds.y), width: pct(bounds.width), height: pct(bounds.height) }}>
          {BOUNDS_CORNERS.map(({ x, y }, index) => {
            const label = t("vj.ao.scaleHandle", { n: index + 1 });
            const from = { x: bounds.x + x * bounds.width, y: bounds.y + y * bounds.height };
            const anchor = { x: bounds.x + (1 - x) * bounds.width, y: bounds.y + (1 - y) * bounds.height };
            return <button key={index} type="button" className="vj-ao-scale-handle" tabIndex={-1} title={label} aria-label={label}
              data-corner={index} style={{ left: pct(x), top: pct(y) }}
              onPointerDown={(event) => begin(event, undefined, undefined, "scale", { from, anchor })} />;
          })}
          {stage === "output" && <button type="button" className="vj-ao-rotate-handle" tabIndex={-1}
            title={t("vj.ao.rotateHandle")} aria-label={t("vj.ao.rotateHandle")}
            onPointerDown={(event) => begin(event, undefined, undefined, "rotate")} />}
        </div>}
        {settings.guides && draft?.guides.map(({ axis, value }) => (
          <span key={axis} className={`vj-ao-guide vj-ao-guide-${axis}`} aria-hidden="true"
            style={axis === "x" ? { left: pct(value) } : { top: pct(value) }} />
        ))}
        {settings.guides && !!draft?.segments?.length && (
          <svg className="vj-ao-segment-guides" viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true">
            {draft.segments.map(({ from, to }, index) => (
              <line key={index} x1={from.x} y1={from.y} x2={to.x} y2={to.y} vectorEffect="non-scaling-stroke" />
            ))}
          </svg>
        )}
      </div>
    </div>
  );
}
