import { useEffect, useImperativeHandle, useRef, useState } from "react";
import type { FocusEvent, KeyboardEvent, MouseEvent, PointerEvent, Ref } from "react";
import { ZoomFitIcon, ZoomInIcon, ZoomOutIcon } from "../components/icons";
import { useT } from "../i18n";
import type { MessageKey, Translate } from "../i18n";
import type { GraphEdge, GraphNode, GraphNodeType, GraphPatch, PortType } from "./api";

const WIDTH = 176;
const HEAD = 38;
const ROW = 30;
const PAD = 12;
const MIN_ZOOM = 0.1;
const MAX_ZOOM = 3;
const ZOOM_STEP = 1.25;
const FIT_MARGIN = 32;
const HOME_VIEW = { x: 0, y: 0, zoom: 1 };
const COMMENT_HEIGHT = 110;
type View = typeof HOME_VIEW;
type Point = { x: number; y: number };
type Area = Point & { width: number; height: number };

function readView(key: string): View {
  try {
    const saved: View | null = JSON.parse(localStorage.getItem(key) ?? "null");
    if (saved && Number.isFinite(saved.x) && Number.isFinite(saved.y) &&
      Number.isFinite(saved.zoom) && saved.zoom > 0 && saved.zoom <= MAX_ZOOM) return saved;
  } catch {
    // The graph is still editable when webview storage is unavailable.
  }
  return HOME_VIEW;
}

function writeView(key: string, view: View) {
  try {
    localStorage.setItem(key, JSON.stringify(view));
  } catch {
    // Webview storage is optional for navigation.
  }
}

export interface GraphCanvasHandle {
  insertionPoint: () => { x: number; y: number };
}

export const nodeLabel = (t: Translate, kind: string) => t(`graph.node.${kind}` as MessageKey);
export const inputLabel = (t: Translate, name: string) => t(`graph.input.${name}` as MessageKey);
/** A choice's option: a Blend node's are the layer blends, which have their own names. */
export const optionLabel = (t: Translate, kind: string, option: string) =>
  t((kind === "blend" ? `vj.blend.${option}` : `graph.option.${option}`) as MessageKey);
export const categoryLabel = (t: Translate, category: string) => t(`graph.category.${category}` as MessageKey);
const typeLabel = (t: Translate, type: PortType) => t(type === "scalar" ? "graph.scalarPort" : "graph.imagePort");

interface Drag {
  ids: string[];
  startX: number;
  startY: number;
  dx: number;
  dy: number;
}

interface WireGesture {
  id: string;
  button: HTMLButtonElement;
  pointerId: number;
  startX: number;
  startY: number;
  cursor: { x: number; y: number } | null;
}

const wirePath = (x1: number, y1: number, x2: number, y2: number) => {
  const bend = Math.max(38, Math.abs(x2 - x1) * 0.45);
  return `M ${x1} ${y1} C ${x1 + bend} ${y1}, ${x2 - bend} ${y2}, ${x2} ${y2}`;
};

export function GraphCanvas({ ref, patch, types, selected, select, move, connect }: {
  ref?: Ref<GraphCanvasHandle>;
  patch: GraphPatch;
  types: Map<string, GraphNodeType>;
  selected: string[];
  select: (ids: string[]) => void;
  move: (ids: string[], dx: number, dy: number) => void;
  connect: (edge: GraphEdge) => void;
}) {
  const t = useT();
  const [source, setSource] = useState<string | null>(null);
  const drag = useRef<Drag | null>(null);
  const [position, setPosition] = useState<Drag | null>(null);
  const board = useRef<HTMLDivElement>(null);
  const plane = useRef<HTMLDivElement>(null);
  const viewKey = `xhape.graph.view.v1.${patch.id}`;
  const [view, setView] = useState(() => readView(viewKey));
  const lastView = useRef(view);
  const marquee = useRef<{ start: Point; pointerId: number } | null>(null);
  const [box, setBox] = useState<Area | null>(null);
  const suppressNodeClick = useRef(false);
  const [panning, setPanning] = useState(false);
  const pan = useRef<{ pointerId: number; x: number; y: number; moved: boolean; clear: boolean } | null>(null);
  const wire = useRef<WireGesture | null>(null);
  const suppressPortClick = useRef(false);
  const [preview, setPreview] = useState<{ id: string; x: number; y: number; edge: GraphEdge | null } | null>(null);
  const nodes = new Map(patch.nodes.map((node) => [node.id, node]));
  const sourceId = preview?.id ?? source;
  const sourceNode = sourceId ? nodes.get(sourceId) : undefined;
  const sourceType = sourceNode ? types.get(sourceNode.kind)?.output : undefined;
  const comments = patch.comments ?? [];
  const place = (item: Point & { id: string }) => position?.ids.includes(item.id)
    ? { x: item.x + position.dx, y: item.y + position.dy } : item;
  const height = (node: GraphNode) => HEAD + ((types.get(node.kind)?.inputs.length ?? 0) + 1) * ROW;

  useEffect(() => {
    lastView.current = view;
    const time = window.setTimeout(() => writeView(viewKey, view), 150);
    return () => window.clearTimeout(time);
  }, [view, viewKey]);

  useEffect(() => {
    const saveView = () => writeView(viewKey, lastView.current);
    window.addEventListener("pagehide", saveView);
    return () => { window.removeEventListener("pagehide", saveView); saveView(); };
  }, [viewKey]);

  useImperativeHandle(ref, () => ({
    insertionPoint: () => ({ x: (42 - view.x) / view.zoom, y: (42 - view.y) / view.zoom }),
  }), [view]);

  function zoomAt(factor: number, x: number, y: number) {
    setView((current) => {
      const zoom = Math.max(Math.min(MIN_ZOOM, current.zoom), Math.min(MAX_ZOOM, current.zoom * factor));
      if (zoom === current.zoom) return current;
      const ratio = zoom / current.zoom;
      return { zoom, x: x - (x - current.x) * ratio, y: y - (y - current.y) * ratio };
    });
  }

  function panBy(x: number, y: number) {
    setView((current) => ({ ...current, x: current.x + x, y: current.y + y }));
  }

  useEffect(() => {
    const viewport = board.current;
    if (!viewport) return;
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      if (pan.current || marquee.current || drag.current || wire.current) return;
      const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? viewport.clientHeight : 1;
      if (event.ctrlKey || event.metaKey) {
        const rect = viewport.getBoundingClientRect();
        zoomAt(Math.exp(-event.deltaY * unit * 0.002), event.clientX - rect.left, event.clientY - rect.top);
      } else {
        const horizontal = event.shiftKey && event.deltaX === 0;
        panBy(-(horizontal ? event.deltaY : event.deltaX) * unit, horizontal ? 0 : -event.deltaY * unit);
      }
    };
    viewport.addEventListener("wheel", wheel, { passive: false });
    return () => viewport.removeEventListener("wheel", wheel);
  }, []);

  function zoomFromCenter(factor: number) {
    if (!board.current || pan.current || marquee.current || drag.current || wire.current) return;
    zoomAt(factor, board.current.clientWidth / 2, board.current.clientHeight / 2);
  }

  function fit() {
    const viewport = board.current;
    if (!viewport || pan.current || marquee.current || drag.current || wire.current) return;
    if (!patch.nodes.length && !comments.length) {
      setView(HOME_VIEW);
      return;
    }
    const items = [...patch.nodes, ...comments];
    const left = Math.min(...items.map(({ x }) => x)) - PAD;
    const right = Math.max(...items.map(({ x }) => x + WIDTH)) + PAD;
    const top = Math.min(...items.map(({ y }) => y));
    const bottom = Math.max(...patch.nodes.map((node) => node.y + height(node)),
      ...comments.map(({ y }) => y + COMMENT_HEIGHT));
    const { clientWidth: width, clientHeight: heightPx } = viewport;
    if (!width || !heightPx) return;
    const zoom = Math.min(1, Math.max(1, width - FIT_MARGIN * 2) / (right - left),
      Math.max(1, heightPx - FIT_MARGIN * 2) / (bottom - top));
    setView({ zoom, x: (width - (left + right) * zoom) / 2, y: (heightPx - (top + bottom) * zoom) / 2 });
  }

  function reset() {
    if (!pan.current && !marquee.current && !drag.current && !wire.current) setView(HOME_VIEW);
  }

  function navigate(event: KeyboardEvent<HTMLDivElement>) {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
    if (pan.current || marquee.current || drag.current || wire.current) return;
    const step = event.shiftKey ? 120 : 40;
    switch (event.key) {
      case "+": case "=": zoomFromCenter(ZOOM_STEP); break;
      case "-": zoomFromCenter(1 / ZOOM_STEP); break;
      case "0": reset(); break;
      case "f": case "F": fit(); break;
      case "ArrowLeft": panBy(step, 0); break;
      case "ArrowRight": panBy(-step, 0); break;
      case "ArrowUp": panBy(0, step); break;
      case "ArrowDown": panBy(0, -step); break;
      default: return;
    }
    event.preventDefault();
  }

  function revealFocused(event: FocusEvent<HTMLDivElement>) {
    const viewport = event.currentTarget;
    const target = event.target.closest(".graph-node");
    if (!target || !event.target.matches(":focus-visible")) return;
    const bounds = viewport.getBoundingClientRect();
    const node = target.getBoundingClientRect();
    const control = event.target.getBoundingClientRect();
    const reveal = (start: number, end: number, controlStart: number, controlEnd: number, min: number, max: number) => {
      if (end - start > max - min - 16) { start = controlStart; end = controlEnd; }
      return start < min + 8 ? min + 8 - start : end > max - 8 ? max - 8 - end : 0;
    };
    const x = reveal(node.left, node.right, control.left, control.right, bounds.left, bounds.right);
    const y = reveal(node.top, node.bottom, control.top, control.bottom, bounds.top, bounds.bottom);
    if (x || y) panBy(x, y);
  }

  function startPan(event: PointerEvent<HTMLDivElement>) {
    const middle = event.button === 1;
    if (!event.isPrimary || pan.current || marquee.current || drag.current || wire.current) return;
    if (!middle && (event.button !== 0 || (event.target as HTMLElement).closest(".graph-node"))) return;
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture(event.pointerId);
    if (!middle && event.shiftKey) {
      marquee.current = { start: boardPoint(event), pointerId: event.pointerId };
      return;
    }
    pan.current = { pointerId: event.pointerId, x: event.clientX, y: event.clientY, moved: false, clear: !middle };
  }

  function boardPoint(event: PointerEvent<HTMLDivElement>): Point {
    const bounds = event.currentTarget.getBoundingClientRect();
    return { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
  }

  function selectionBox(event: PointerEvent<HTMLDivElement>, start: Point): Area {
    const end = boardPoint(event);
    return { x: Math.min(start.x, end.x), y: Math.min(start.y, end.y),
      width: Math.abs(start.x - end.x), height: Math.abs(start.y - end.y) };
  }

  function trackPan(event: PointerEvent<HTMLDivElement>) {
    const selecting = marquee.current;
    if (selecting?.pointerId === event.pointerId) {
      setBox(selectionBox(event, selecting.start));
      return;
    }
    const current = pan.current;
    if (!current || current.pointerId !== event.pointerId) return;
    const x = event.clientX - current.x;
    const y = event.clientY - current.y;
    if (!current.moved && Math.hypot(x, y) < 4) return;
    current.moved = true;
    current.x = event.clientX;
    current.y = event.clientY;
    setPanning(true);
    panBy(x, y);
  }

  function finishPan(event: PointerEvent<HTMLDivElement>) {
    const selecting = marquee.current;
    if (selecting?.pointerId === event.pointerId) {
      const area = selectionBox(event, selecting.start);
      marquee.current = null;
      setBox(null);
      if (event.type === "pointerup" && (area.width > 4 || area.height > 4)) {
        const intersects = (point: Point, itemHeight: number) => {
          const x = point.x * view.zoom + view.x;
          const y = point.y * view.zoom + view.y;
          return x <= area.x + area.width && x + WIDTH * view.zoom >= area.x &&
            y <= area.y + area.height && y + itemHeight * view.zoom >= area.y;
        };
        select([...new Set([...selected, ...patch.nodes.filter((node) => intersects(node, height(node))).map(({ id }) => id),
          ...comments.filter((comment) => intersects(comment, COMMENT_HEIGHT)).map(({ id }) => id)])]);
      }
      return;
    }
    const current = pan.current;
    if (!current || current.pointerId !== event.pointerId) return;
    pan.current = null;
    setPanning(false);
    if (event.type === "pointerup" && current.clear && !current.moved) { select([]); setSource(null); }
  }

  function start(event: PointerEvent<HTMLButtonElement>, item: { id: string }) {
    if (event.button !== 0 || !event.isPrimary || pan.current || marquee.current || wire.current) return;
    event.currentTarget.setPointerCapture?.(event.pointerId);
    suppressNodeClick.current = false;
    const ids = selected.includes(item.id) ? selected : event.shiftKey ? [...selected, item.id] : [item.id];
    drag.current = { ids, dx: 0, dy: 0, startX: event.clientX, startY: event.clientY };
  }

  function track(event: PointerEvent<HTMLButtonElement>) {
    const current = drag.current;
    if (!current) return;
    const x = event.clientX - current.startX;
    const y = event.clientY - current.startY;
    if (!suppressNodeClick.current) {
      if (Math.hypot(x, y) < 4) return;
      suppressNodeClick.current = true;
      select(current.ids);
    }
    current.dx = x / view.zoom;
    current.dy = y / view.zoom;
    setPosition({ ...current });
  }

  function finish(commit: boolean) {
    const current = drag.current;
    drag.current = null;
    setPosition(null);
    if (commit && current && (current.dx || current.dy)) move(current.ids, current.dx, current.dy);
  }

  function handle(item: { id: string }) {
    const isSelected = selected.includes(item.id);
    return {
      "aria-pressed": isSelected,
      onClick: (event: MouseEvent<HTMLButtonElement>) => {
        if (event.detail > 0 && suppressNodeClick.current) return;
        select(event.shiftKey ? isSelected ? selected.filter((id) => id !== item.id) : [...selected, item.id] : [item.id]);
      },
      onPointerDown: (event: PointerEvent<HTMLButtonElement>) => start(event, item),
      onPointerMove: track,
      onPointerUp: () => finish(true),
      onPointerCancel: () => finish(false),
      onLostPointerCapture: () => finish(false),
      onKeyDown: (event: KeyboardEvent<HTMLButtonElement>) => {
        if (event.ctrlKey || event.metaKey || event.altKey) return;
        const dx = event.key === "ArrowLeft" ? -12 : event.key === "ArrowRight" ? 12 : 0;
        const dy = event.key === "ArrowUp" ? -12 : event.key === "ArrowDown" ? 12 : 0;
        if (dx || dy) {
          event.preventDefault();
          move(isSelected ? selected : [item.id], dx, dy);
        }
      },
    };
  }

  function compatible(from: string, to: string, inputType: PortType) {
    const origin = nodes.get(from);
    return from !== to && origin && types.get(origin.kind)?.output === inputType;
  }

  function targetAt(from: string, x: number, y: number): GraphEdge | null {
    const target = document.elementFromPoint(x, y)?.closest<HTMLButtonElement>(".graph-port-in");
    if (!target || !plane.current?.contains(target)) return null;
    const { node, input } = target.dataset;
    if (!node || !input) return null;
    const destination = nodes.get(node);
    const port = destination && types.get(destination.kind)?.inputs.find(({ name }) => name === input);
    return port && compatible(from, node, port.type) ? { from, to: node, input } : null;
  }

  function updateWire() {
    const current = wire.current;
    const canvas = plane.current;
    if (!current?.cursor || !canvas) return;
    const { x, y } = current.cursor;
    const rect = canvas.getBoundingClientRect();
    setPreview({
      id: current.id,
      x: (x - rect.left) / view.zoom,
      y: (y - rect.top) / view.zoom,
      edge: targetAt(current.id, x, y),
    });
  }

  function startWire(event: PointerEvent<HTMLButtonElement>, node: GraphNode) {
    if (event.button !== 0 || !event.isPrimary || wire.current || pan.current || drag.current) return;
    const button = event.currentTarget;
    button.setPointerCapture?.(event.pointerId);
    suppressPortClick.current = false;
    wire.current = { id: node.id, button, pointerId: event.pointerId, startX: event.clientX, startY: event.clientY, cursor: null };
  }

  function trackWire(event: PointerEvent<HTMLButtonElement>) {
    const current = wire.current;
    if (!current || current.pointerId !== event.pointerId) return;
    if (!current.cursor) {
      if (Math.hypot(event.clientX - current.startX, event.clientY - current.startY) < 4) return;
      suppressPortClick.current = true;
      select([current.id]);
      setSource(null);
    }
    current.cursor = { x: event.clientX, y: event.clientY };
    updateWire();
  }

  function finishWire(event?: PointerEvent<HTMLButtonElement>) {
    const current = wire.current;
    if (!current || (event && current.pointerId !== event.pointerId)) return;
    wire.current = null;
    setPreview(null);
    if (event?.type === "pointerup") {
      if (!current.cursor) return;
      const edge = targetAt(current.id, event.clientX, event.clientY);
      if (edge) {
        select([edge.to]);
        connect(edge);
      }
    } else {
      suppressPortClick.current = true;
      if (current.button.hasPointerCapture?.(current.pointerId)) current.button.releasePointerCapture(current.pointerId);
    }
  }

  const zoomPercent = Math.round(view.zoom * 1000) / 10;

  return (
    <section className="graph-canvas" aria-label={t("graph.canvas")} onKeyDown={(event) => {
      if (event.key === "Escape") {
        if (wire.current || source) { finishWire(); setSource(null); }
        else select([]);
      }
    }}>
      <div className="graph-navigation">
        <div className="graph-zoom" role="group" aria-label={t("status.zoom")}>
          <button type="button" className="icon-button" aria-label={t("timeline.zoomOut")} title={t("timeline.zoomOut")}
            aria-keyshortcuts="-" disabled={view.zoom <= MIN_ZOOM} onClick={() => zoomFromCenter(1 / ZOOM_STEP)}><ZoomOutIcon /></button>
          <button type="button" className="button graph-zoom-value" aria-label={t("graph.resetZoom", { percent: zoomPercent })}
            title={t("graph.resetZoomTitle")} aria-keyshortcuts="0" onClick={reset}>{zoomPercent}%</button>
          <button type="button" className="icon-button" aria-label={t("timeline.zoomIn")} title={t("timeline.zoomIn")}
            aria-keyshortcuts="+" disabled={view.zoom >= MAX_ZOOM} onClick={() => zoomFromCenter(ZOOM_STEP)}><ZoomInIcon /></button>
          <button type="button" className="icon-button" aria-label={t("graph.fit")} title={t("graph.fit")}
            aria-keyshortcuts="F" onClick={fit}><ZoomFitIcon /></button>
        </div>
        <span id="graph-navigation-hint">{t("graph.navigationHint")}</span>
      </div>
      <div className="graph-board" ref={board} tabIndex={0} role="group" aria-label={t("graph.canvas")}
        aria-describedby="graph-navigation-hint" aria-keyshortcuts="ArrowUp ArrowDown ArrowLeft ArrowRight"
        data-panning={panning} style={{ backgroundPosition: `${view.x}px ${view.y}px` }} onKeyDown={navigate} onFocusCapture={revealFocused}
        onPointerDown={startPan} onPointerMove={trackPan} onPointerUp={finishPan}
        onPointerCancel={finishPan} onLostPointerCapture={finishPan}>
      <div className="graph-plane" ref={plane} style={{
        transform: `translate(${view.x}px, ${view.y}px) scale(${view.zoom})`,
      }}>
        <svg className="graph-wires" aria-hidden="true">
          {patch.edges.map(({ from, to, input }) => {
            const origin = nodes.get(from);
            const target = nodes.get(to);
            const index = target ? types.get(target.kind)?.inputs.findIndex((port) => port.name === input) ?? -1 : -1;
            if (!origin || !target || index < 0) return null;
            const a = place(origin);
            const b = place(target);
            const x1 = a.x + WIDTH + PAD / 2;
            const y1 = a.y + HEAD + ROW / 2;
            const x2 = b.x - PAD / 2;
            const y2 = b.y + HEAD + ROW * (index + 1.5);
            return <path key={`${to}:${input}`} data-type={types.get(origin.kind)?.output}
              d={wirePath(x1, y1, x2, y2)} />;
          })}
          {preview && sourceNode && <path data-type={sourceType} className="graph-wire-preview"
            d={wirePath(place(sourceNode).x + WIDTH + PAD / 2, place(sourceNode).y + HEAD + ROW / 2, preview.x, preview.y)} />}
        </svg>
        {comments.map((comment) => {
          const point = place(comment);
          return <article key={comment.id} className="graph-node graph-comment"
            style={{ left: point.x, top: point.y, width: WIDTH }}
            data-selected={selected.includes(comment.id)} aria-label={t("graph.comment")}>
            <button type="button" className="graph-node-handle" {...handle(comment)}>{t("graph.comment")}</button>
            <p style={{ height: COMMENT_HEIGHT - HEAD }}>{comment.text || t("graph.commentEmpty")}</p>
          </article>;
        })}
        {patch.nodes.map((node) => {
          const definition = types.get(node.kind);
          if (!definition) return null;
          const point = place(node);
          const title = nodeLabel(t, node.kind);
          return (
            <article key={node.id} className="graph-node" style={{ left: point.x, top: point.y, width: WIDTH }}
              data-selected={selected.includes(node.id)} aria-label={title}>
              <button type="button" className="graph-node-handle" {...handle(node)}>{title}</button>
              <button type="button" className="graph-port graph-port-out" data-type={definition.output}
                aria-pressed={sourceNode?.id === node.id}
                onPointerDown={(event) => startWire(event, node)}
                onPointerMove={trackWire} onPointerUp={finishWire} onPointerCancel={finishWire} onLostPointerCapture={finishWire}
                onClick={(event) => {
                  if (event.detail > 0 && suppressPortClick.current) return;
                  select([node.id]);
                  setSource(source === node.id ? null : node.id);
                }}>
                {t("graph.port", { name: t(patch.output === node.id ? "graph.patchOutput" : "graph.output"), type: typeLabel(t, definition.output) })}
              </button>
              {definition.inputs.map((input) => {
                const edge = patch.edges.find((edge) => edge.to === node.id && edge.input === input.name);
                const ready = !!sourceNode && compatible(sourceNode.id, node.id, input.type);
                const dropTarget = preview?.edge?.to === node.id && preview.edge.input === input.name;
                return (
                  <button type="button" key={input.name} className="graph-port graph-port-in" data-type={input.type}
                    data-node={node.id} data-input={input.name} data-drop-target={dropTarget}
                    data-linked={!!edge} data-ready={ready} aria-disabled={sourceNode && !ready ? true : undefined}
                    onClick={() => {
                      select([node.id]);
                      if (sourceNode && ready) {
                        connect({ from: sourceNode.id, to: node.id, input: input.name });
                        setSource(null);
                      }
                    }}>
                    {t("graph.port", { name: inputLabel(t, input.name), type: typeLabel(t, input.type) })}
                  </button>
                );
              })}
            </article>
          );
        })}
      </div>
      {box && <div className="graph-marquee" aria-hidden="true"
        style={{ left: box.x, top: box.y, width: box.width, height: box.height }} />}
      </div>
      <div className="graph-connect-status">
        <span role="status">{sourceNode
          ? t("graph.connecting", { port: nodeLabel(t, sourceNode.kind) })
          : t("graph.connectHint")}</span>
        {sourceNode && <button type="button" className="button" onClick={() => { finishWire(); setSource(null); }}>{t("graph.cancelConnection")}</button>}
      </div>
    </section>
  );
}
