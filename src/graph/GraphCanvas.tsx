import { useRef, useState } from "react";
import type { PointerEvent } from "react";
import { useT } from "../i18n";
import type { MessageKey, Translate } from "../i18n";
import type { GraphEdge, GraphNode, GraphNodeType, GraphPatch, PortType } from "./api";

const WIDTH = 176;
const HEAD = 38;
const ROW = 30;
const PAD = 12;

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

export function GraphCanvas({ patch, types, selected, select, move, connect }: {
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
  const plane = useRef<HTMLDivElement>(null);
  const wire = useRef<WireGesture | null>(null);
  const suppressPortClick = useRef(false);
  const [preview, setPreview] = useState<{ id: string; x: number; y: number; edge: GraphEdge | null } | null>(null);
  const nodes = new Map(patch.nodes.map((node) => [node.id, node]));
  const sourceId = preview?.id ?? source;
  const sourceNode = sourceId ? nodes.get(sourceId) : undefined;
  const sourceType = sourceNode ? types.get(sourceNode.kind)?.output : undefined;
  const place = (node: GraphNode) => position?.id === node.id ? position : node;
  const canvasWidth = Math.max(400, ...patch.nodes.map((node) => place(node).x + WIDTH + 60));
  const canvasHeight = Math.max(350, ...patch.nodes.map((node) => place(node).y + HEAD + ((types.get(node.kind)?.inputs.length ?? 0) + 1) * ROW + 60));

  function start(event: PointerEvent<HTMLButtonElement>, node: GraphNode) {
    if (event.button !== 0) return;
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
    current.x = Math.max(0, current.originX + event.clientX - current.startX);
    current.y = Math.max(0, current.originY + event.clientY - current.startY);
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
      x: (x - rect.left) * (canvas.offsetWidth / rect.width || 1),
      y: (y - rect.top) * (canvas.offsetHeight / rect.height || 1),
      edge: targetAt(current.id, x, y),
    });
  }

  function startWire(event: PointerEvent<HTMLButtonElement>, node: GraphNode) {
    if (event.button !== 0 || !event.isPrimary || wire.current) return;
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

  return (
    <section className="graph-board" aria-label={t("graph.canvas")} onScroll={updateWire} onKeyDown={(event) => {
      if (event.key === "Escape") { finishWire(); setSource(null); }
    }}>
      <div className="graph-plane" ref={plane} style={{ width: canvasWidth, height: canvasHeight }} onClick={(event) => {
        if (event.target === event.currentTarget) { select(null); setSource(null); }
      }}>
        <svg className="graph-wires" width={canvasWidth} height={canvasHeight} aria-hidden="true">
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
                    move(node.id, Math.max(0, node.x + x), Math.max(0, node.y + y));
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
      <div className="graph-connect-status">
        <span role="status">{sourceNode
          ? t("graph.connecting", { port: nodeLabel(t, sourceNode.kind) })
          : t("graph.connectHint")}</span>
        {sourceNode && <button type="button" className="button" onClick={() => { finishWire(); setSource(null); }}>{t("graph.cancelConnection")}</button>}
      </div>
    </section>
  );
}
