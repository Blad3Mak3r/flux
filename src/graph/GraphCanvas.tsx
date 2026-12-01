import { Fragment, useEffect, useImperativeHandle, useRef, useState } from "react";
import type { FocusEvent, KeyboardEvent, MouseEvent, PointerEvent, Ref } from "react";
import { ZoomFitIcon, ZoomInIcon, ZoomOutIcon } from "../components/icons";
import { useT } from "../i18n";
import type { Translate } from "../i18n";
import type { GraphEdge, GraphNode, GraphNodeType, GraphPatch, PortType } from "./api";
import { ConnectSearch, NodeValue } from "./GraphCanvasParts";
import { inputLabel, nodeLabel, optionLabel } from "./labels";
import { useThumbnails } from "./thumbnails";

export { categoryLabel, inputLabel, nodeLabel, optionLabel } from "./labels";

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
const THUMBNAILS_KEY = "xhape.graph.thumbnails.v1";
/** The inputs a colour picker in the Inspector sets, so the node does not show them. */
const COLOUR_NODES = new Set(["color", "tint", "chromaKey"]);
const COLOUR_INPUTS = new Set(["red", "green", "blue"]);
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

function readThumbnails(): boolean {
  try {
    return localStorage.getItem(THUMBNAILS_KEY) !== "0";
  } catch {
    return true;
  }
}

export interface GraphCanvasHandle {
  insertionPoint: () => { x: number; y: number };
}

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
  /** The wire picked up from an input, which this gesture moves or removes. */
  edge?: GraphEdge;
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

export function GraphCanvas({ ref, patch, types, selected, select, move, connect, disconnect, reconnect, connectable, addConnected, setValue, live, showInput }: {
  ref?: Ref<GraphCanvasHandle>;
  patch: GraphPatch;
  types: Map<string, GraphNodeType>;
  selected: string[];
  select: (ids: string[]) => void;
  move: (ids: string[], dx: number, dy: number) => void;
  connect: (edge: GraphEdge) => void;
  disconnect: (edge: GraphEdge) => void;
  /** Moves the wire `edge` to another input. */
  reconnect: (edge: GraphEdge, to: string, input: string) => void;
  /** The kinds of node that a wire from `from` can go into, as the backend allows them here. */
  connectable: (from: string) => Promise<string[]>;
  /** Adds a node of `kind` at a point of the canvas, wired from `from`. */
  addConnected: (kind: string, from: string, x: number, y: number) => void;
  /** `gesture` is the same for every change of one drag, which is one step of history. */
  setValue: (node: string, input: string, value: number | undefined, gesture: number) => void;
  /** Whether the thumbnails are being drawn (the preview is not paused). */
  live: boolean;
  /** Whether the thumbnails draw the show's picture as the preview does. */
  showInput: boolean;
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
  const [preview, setPreview] = useState<{ id: string; x: number; y: number; edge: GraphEdge | null; picked: GraphEdge | null } | null>(null);
  const [search, setSearch] = useState<{ from: string; x: number; y: number; at: Point; kinds: string[] | null } | null>(null);
  const [thumbnails, setThumbnails] = useState(readThumbnails);
  const nodes = new Map(patch.nodes.map((node) => [node.id, node]));
  const sourceId = preview?.id ?? source;
  const sourceNode = sourceId ? nodes.get(sourceId) : undefined;
  const sourceType = sourceNode ? types.get(sourceNode.kind)?.output : undefined;
  const comments = patch.comments ?? [];
  const place = (item: Point & { id: string }) => position?.ids.includes(item.id)
    ? { x: item.x + position.dx, y: item.y + position.dy } : item;
  const thumbed = (node: GraphNode) => thumbnails && types.get(node.kind)?.output === "image";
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

  // The nodes whose pictures are worth drawing: image outputs that are on screen.
  const drawable = () => {
    const viewport = board.current;
    const { x, y, zoom } = lastView.current;
    if (!viewport) return [];
    return patch.nodes.filter((node) => thumbed(node) &&
      node.x * zoom + x < viewport.clientWidth && (node.x + WIDTH) * zoom + x > 0 &&
      node.y * zoom + y < viewport.clientHeight && (node.y + height(node)) * zoom + y > 0).map(({ id }) => id);
  };
  const thumbnail = useThumbnails({ patch, candidates: drawable, enabled: thumbnails && live, showInput });

  function toggleThumbnails() {
    const next = !thumbnails;
    setThumbnails(next);
    try {
      localStorage.setItem(THUMBNAILS_KEY, next ? "1" : "0");
    } catch {
      // The choice only lasts for this window when webview storage is unavailable.
    }
  }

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
      if ((event.target as Element).closest?.(".graph-connect-search")) return;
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
    if ((event.target as HTMLElement).closest("input, textarea, select")) return;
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
    if ((event.target as HTMLElement).closest(".graph-connect-search")) return;
    setSearch(null);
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
      picked: current.edge ?? null,
    });
  }

  /** A wire starts at the output of `node`, or is picked up at the input it ends in (`edge`, from `node`). */
  function startWire(event: PointerEvent<HTMLButtonElement>, node: GraphNode, edge?: GraphEdge) {
    if (event.button !== 0 || !event.isPrimary || event.altKey || wire.current || pan.current || drag.current) return;
    const button = event.currentTarget;
    button.setPointerCapture?.(event.pointerId);
    suppressPortClick.current = false;
    wire.current = { id: node.id, edge, button, pointerId: event.pointerId, startX: event.clientX, startY: event.clientY, cursor: null };
  }

  /** Opens the search of the nodes a wire from `from` can go into, at the point where it was dropped. */
  function openSearch(from: string, clientX: number, clientY: number) {
    const viewport = board.current;
    const area = plane.current?.getBoundingClientRect();
    if (!viewport || !area) return;
    const bounds = viewport.getBoundingClientRect();
    // The popover stays inside the board.
    const x = Math.max(8, Math.min(clientX - bounds.left, bounds.width - 248));
    const y = Math.max(8, Math.min(clientY - bounds.top, bounds.height - 260));
    const at = { x: (clientX - area.left) / view.zoom, y: (clientY - area.top) / view.zoom };
    setSearch({ from, x, y, at, kinds: null });
    connectable(from).then(
      (kinds) => setSearch((current) => current?.from === from && current.at === at ? { ...current, kinds } : current),
      () => setSearch(null),
    );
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
      const under = document.elementFromPoint(event.clientX, event.clientY);
      if (edge) {
        const picked = current.edge;
        if (!picked) {
          select([edge.to]);
          connect(edge);
        } else if (picked.to !== edge.to || picked.input !== edge.input) {
          select([edge.to]);
          reconnect(picked, edge.to, edge.input);
        }
      } else if (under && board.current?.contains(under) && !under.closest(".graph-node")) {
        // Empty canvas: a picked wire is let go, and either way a node to take it can be chosen.
        if (current.edge) disconnect(current.edge);
        openSearch(current.id, event.clientX, event.clientY);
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
        else if (search) setSearch(null);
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
        <button type="button" className="button graph-thumbnails-toggle" aria-pressed={thumbnails}
          title={t("graph.thumbnailsHint")} onClick={toggleThumbnails}>{t("graph.thumbnails")}</button>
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
            if (preview?.picked?.to === to && preview.picked.input === input) return null;
            const x1 = a.x + WIDTH + PAD / 2;
            const y1 = a.y + HEAD + ROW / 2;
            const x2 = b.x - PAD / 2;
            const y2 = b.y + HEAD + ROW * (index + 1.5);
            const d = wirePath(x1, y1, x2, y2);
            return <Fragment key={`${to}:${input}`}>
              <path data-type={types.get(origin.kind)?.output} d={d} />
              <path className="graph-wire-hit" d={d} onPointerDown={(event) => {
                if (!event.altKey || event.button !== 0) return;
                event.preventDefault();
                event.stopPropagation();
                disconnect({ from, to, input });
              }} />
            </Fragment>;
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
              <button type="button" className="graph-node-handle" data-thumbed={thumbed(node)} {...handle(node)}>{title}</button>
              {thumbed(node) && <div className="graph-thumb" aria-hidden="true"><canvas ref={thumbnail(node.id)} width={96} height={54} /></div>}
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
                const origin = edge && nodes.get(edge.from);
                const ready = !!sourceNode && compatible(sourceNode.id, node.id, input.type);
                const dropTarget = preview?.edge?.to === node.id && preview.edge.input === input.name;
                const label = inputLabel(t, input.name);
                const full = t("graph.port", { name: label, type: typeLabel(t, input.type) });
                const exposed = patch.exposed?.find((field) => field.node === node.id && field.input === input.name);
                // Numbers are set on the node; toggles and colours are set in the Inspector.
                const valued = input.type === "scalar" && !edge && exposed?.control?.type !== "toggle"
                  && !(COLOUR_NODES.has(node.kind) && COLOUR_INPUTS.has(input.name));
                const value = node.values[input.name] ?? input.default ?? 0;
                return (
                  <div key={input.name} className="graph-row">
                    <button type="button" className={`graph-port graph-port-in${valued ? " graph-port-valued" : ""}`} data-type={input.type} aria-label={full}
                      data-node={node.id} data-input={input.name} data-drop-target={dropTarget}
                      data-linked={!!edge} data-ready={ready} aria-disabled={sourceNode && !ready ? true : undefined}
                      onPointerDown={(event) => { if (edge && origin) startWire(event, origin, edge); }}
                      onPointerMove={trackWire} onPointerUp={finishWire} onPointerCancel={finishWire} onLostPointerCapture={finishWire}
                      onClick={(event) => {
                        if (event.detail > 0 && suppressPortClick.current) return;
                        select([node.id]);
                        if (event.altKey && edge) {
                          disconnect(edge);
                        } else if (sourceNode && ready) {
                          connect({ from: sourceNode.id, to: node.id, input: input.name });
                          setSource(null);
                        }
                      }}><span className="graph-port-name">{valued ? label : full}</span></button>
                    {valued && <NodeValue label={label} input={input} value={value} set={node.values[input.name] !== undefined}
                      shown={input.options?.length ? optionLabel(t, node.kind, input.options[Math.round(value)] ?? "") : undefined}
                      change={(next, gesture) => setValue(node.id, input.name, next, gesture)} />}
                  </div>
                );
              })}
            </article>
          );
        })}
      </div>
      {search && <ConnectSearch x={search.x} y={search.y} kinds={search.kinds} types={types}
        port={nodeLabel(t, nodes.get(search.from)?.kind ?? "")}
        close={() => { setSearch(null); board.current?.focus({ preventScroll: true }); }}
        pick={(kind) => { addConnected(kind, search.from, search.at.x, search.at.y); setSearch(null); board.current?.focus({ preventScroll: true }); }} />}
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
