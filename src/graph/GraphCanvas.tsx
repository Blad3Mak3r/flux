import { useEffect, useImperativeHandle, useRef, useState } from "react";
import type { FocusEvent, KeyboardEvent, PointerEvent, Ref } from "react";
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

export interface GraphCanvasHandle {
  insertionPoint: () => { x: number; y: number };
}

export const nodeLabel = (t: Translate, kind: string) => t(`graph.node.${kind}` as MessageKey);
export const inputLabel = (t: Translate, name: string) => t(`graph.input.${name}` as MessageKey);
const typeLabel = (t: Translate, type: PortType) => t(type === "scalar" ? "graph.scalarPort" : "graph.imagePort");

interface Drag {
  id: string;
  originX: number;
  originY: number;
  startX: number;
  startY: number;
  x: number;
  y: number;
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
  selected: string | null;
  select: (id: string | null) => void;
  move: (id: string, x: number, y: number) => void;
  connect: (edge: GraphEdge) => void;
}) {
  const t = useT();
  const [source, setSource] = useState<string | null>(null);
  const drag = useRef<Drag | null>(null);
  const [position, setPosition] = useState<Drag | null>(null);
  const board = useRef<HTMLDivElement>(null);
  const plane = useRef<HTMLDivElement>(null);
  const [view, setView] = useState(HOME_VIEW);
  const [panning, setPanning] = useState(false);
  const pan = useRef<{ pointerId: number; x: number; y: number; moved: boolean; clear: boolean } | null>(null);
  const wire = useRef<WireGesture | null>(null);
  const suppressPortClick = useRef(false);
  const [preview, setPreview] = useState<{ id: string; x: number; y: number; edge: GraphEdge | null } | null>(null);
  const nodes = new Map(patch.nodes.map((node) => [node.id, node]));
  const sourceId = preview?.id ?? source;
  const sourceNode = sourceId ? nodes.get(sourceId) : undefined;
  const sourceType = sourceNode ? types.get(sourceNode.kind)?.output : undefined;
  const place = (node: GraphNode) => position?.id === node.id ? position : node;
  const height = (node: GraphNode) => HEAD + ((types.get(node.kind)?.inputs.length ?? 0) + 1) * ROW;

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
      if (pan.current || drag.current || wire.current) return;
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
    if (!board.current || pan.current || drag.current || wire.current) return;
    zoomAt(factor, board.current.clientWidth / 2, board.current.clientHeight / 2);
  }

  function fit() {
    const viewport = board.current;
    if (!viewport || pan.current || drag.current || wire.current) return;
    if (patch.nodes.length === 0) {
      setView(HOME_VIEW);
      return;
    }
    const left = Math.min(...patch.nodes.map((node) => node.x)) - PAD;
    const right = Math.max(...patch.nodes.map((node) => node.x + WIDTH)) + PAD;
    const top = Math.min(...patch.nodes.map((node) => node.y));
    const bottom = Math.max(...patch.nodes.map((node) => node.y + height(node)));
    const { clientWidth: width, clientHeight: heightPx } = viewport;
    if (!width || !heightPx) return;
    const zoom = Math.min(1, Math.max(1, width - FIT_MARGIN * 2) / (right - left),
      Math.max(1, heightPx - FIT_MARGIN * 2) / (bottom - top));
    setView({ zoom, x: (width - (left + right) * zoom) / 2, y: (heightPx - (top + bottom) * zoom) / 2 });
  }

  function reset() {
    if (!pan.current && !drag.current && !wire.current) setView(HOME_VIEW);
  }

  function navigate(event: KeyboardEvent<HTMLDivElement>) {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
    if (pan.current || drag.current || wire.current) return;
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
    if (!event.isPrimary || pan.current || drag.current || wire.current) return;
    if (!middle && (event.button !== 0 || (event.target as HTMLElement).closest(".graph-node"))) return;
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture(event.pointerId);
    pan.current = { pointerId: event.pointerId, x: event.clientX, y: event.clientY, moved: false, clear: !middle };
  }

  function trackPan(event: PointerEvent<HTMLDivElement>) {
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
    const current = pan.current;
    if (!current || current.pointerId !== event.pointerId) return;
    pan.current = null;
    setPanning(false);
    if (event.type === "pointerup" && current.clear && !current.moved) { select(null); setSource(null); }
  }

  function start(event: PointerEvent<HTMLButtonElement>, node: GraphNode) {
    if (event.button !== 0 || !event.isPrimary || pan.current || wire.current) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = {
      id: node.id, originX: node.x, originY: node.y, x: node.x, y: node.y,
      startX: event.clientX, startY: event.clientY,
    };
    select(node.id);
  }

  function track(event: PointerEvent<HTMLButtonElement>) {
    const current = drag.current;
    if (!current) return;
    current.x = current.originX + (event.clientX - current.startX) / view.zoom;
    current.y = current.originY + (event.clientY - current.startY) / view.zoom;
    setPosition({ ...current });
  }

  function finish(commit: boolean) {
    const current = drag.current;
    drag.current = null;
    setPosition(null);
    if (commit && current && (current.x !== current.originX || current.y !== current.originY)) {
      move(current.id, current.x, current.y);
    }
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
      select(current.id);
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
        select(edge.to);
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
      if (event.key === "Escape") { finishWire(); setSource(null); }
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
        {patch.nodes.map((node) => {
          const definition = types.get(node.kind);
          if (!definition) return null;
          const point = place(node);
          const title = nodeLabel(t, node.kind);
          return (
            <article key={node.id} className="graph-node" style={{ left: point.x, top: point.y, width: WIDTH }}
              data-selected={node.id === selected} aria-label={title}>
              <button type="button" className="graph-node-handle" aria-pressed={node.id === selected}
                onClick={() => select(node.id)}
                onPointerDown={(event) => start(event, node)}
                onPointerMove={track} onPointerUp={() => finish(true)} onLostPointerCapture={() => finish(false)}
                onKeyDown={(event) => {
                  const delta = 12;
                  const x = event.key === "ArrowLeft" ? -delta : event.key === "ArrowRight" ? delta : 0;
                  const y = event.key === "ArrowUp" ? -delta : event.key === "ArrowDown" ? delta : 0;
                  if (x || y) {
                    event.preventDefault();
                    move(node.id, node.x + x, node.y + y);
                  }
                }}>{title}</button>
              <button type="button" className="graph-port graph-port-out" data-type={definition.output}
                aria-pressed={sourceNode?.id === node.id}
                onPointerDown={(event) => startWire(event, node)}
                onPointerMove={trackWire} onPointerUp={finishWire} onPointerCancel={finishWire} onLostPointerCapture={finishWire}
                onClick={(event) => {
                  if (event.detail > 0 && suppressPortClick.current) return;
                  select(node.id);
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
                      select(node.id);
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
