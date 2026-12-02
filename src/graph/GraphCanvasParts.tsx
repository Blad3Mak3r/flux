import { Fragment, useEffect, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { useT } from "../i18n";
import type { GraphInput, GraphNodeType } from "./api";
import { categoryLabel, nodeLabel } from "./labels";

let gestures = 0;

/** A number as a node row shows it: three decimals at most, none that mean nothing. */
const format = (value: number) => String(Number(value.toFixed(3)));

/**
 * The value of an unwired number input, on its row of the node: drag it sideways to scrub, double
 * click (or Enter) to type, arrows to step. A choice shows its option's name and is set in the Inspector.
 * Every change of one drag carries the same gesture, so the editor keeps it as one step of history.
 */
export function NodeValue({ label, input, value, set, shown, change }: {
  label: string;
  input: GraphInput;
  /** What the input holds: the node's value or the default. */
  value: number;
  /** Whether the node holds its own value, not the default. */
  set: boolean;
  /** The words of a choice's option, which are shown in place of the number. */
  shown?: string;
  change: (value: number | undefined, gesture: number) => void;
}) {
  const t = useT();
  const [typing, setTyping] = useState(false);
  const scrub = useRef<{ x: number; base: number; moved: boolean; gesture: number } | null>(null);
  const cancelled = useRef(false);
  const step = input.step ?? 0.01;
  const fit = (next: number) => {
    const [lo, hi] = input.range ?? [-Infinity, Infinity];
    return Number(Math.min(hi, Math.max(lo, Math.round(next / step) * step)).toFixed(6));
  };
  if (typing) {
    return <input type="number" className="graph-value graph-value-input" aria-label={label} autoFocus
      step={input.step ?? "any"} defaultValue={value} onFocus={(event) => event.currentTarget.select()}
      onBlur={(event) => {
        setTyping(false);
        if (cancelled.current) { cancelled.current = false; return; }
        const next = event.currentTarget.valueAsNumber;
        if (!Number.isFinite(next)) { if (event.currentTarget.value === "" && set) change(undefined, ++gestures); }
        else if (next !== value) change(next, ++gestures);
      }}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Enter") event.currentTarget.blur();
        else if (event.key === "Escape") { cancelled.current = true; event.currentTarget.blur(); }
      }} />;
  }
  const text = shown ?? format(value);
  const move = (event: PointerEvent<HTMLButtonElement>) => {
    const current = scrub.current;
    if (!current) return;
    const dx = event.clientX - current.x;
    if (!current.moved && Math.abs(dx) < 3) return;
    current.moved = true;
    change(fit(current.base + dx * step * (event.shiftKey ? 10 : 1)), current.gesture);
  };
  const key = (event: KeyboardEvent<HTMLButtonElement>) => {
    const dir = event.key === "ArrowUp" || event.key === "ArrowRight" ? 1 : event.key === "ArrowDown" || event.key === "ArrowLeft" ? -1 : 0;
    if (event.key === "Enter" && !shown) setTyping(true);
    else if (dir && !shown) change(fit(value + dir * step * (event.shiftKey ? 10 : 1)), ++gestures);
    else return;
    event.preventDefault();
    event.stopPropagation();
  };
  return (
    <button type="button" className="graph-value" data-set={set} data-choice={!!shown}
      aria-label={t("graph.value", { name: label, value: text })} title={t(shown ? "graph.valueChoiceHint" : "graph.valueHint")}
      onPointerDown={(event) => {
        if (event.button !== 0 || shown) return;
        event.stopPropagation();
        event.currentTarget.setPointerCapture?.(event.pointerId);
        scrub.current = { x: event.clientX, base: value, moved: false, gesture: ++gestures };
      }}
      onPointerMove={move}
      onPointerUp={() => { scrub.current = null; }}
      onPointerCancel={() => { scrub.current = null; }}
      onDoubleClick={() => { if (!shown) setTyping(true); }}
      onKeyDown={key}>{text}</button>
  );
}

/**
 * The search a wire dropped on empty canvas opens: the kinds of node the wire can go into, as the
 * backend lists them (`kinds`, `null` while it answers). Enter takes the first, Escape closes it.
 */
export function ConnectSearch({ x, y, port, kinds, types, pick, close }: {
  x: number;
  y: number;
  /** What the wire comes from, for the label. */
  port: string;
  kinds: string[] | null;
  types: Map<string, GraphNodeType>;
  pick: (kind: string) => void;
  close: () => void;
}) {
  const t = useT();
  const [query, setQuery] = useState("");
  const list = useRef<HTMLUListElement>(null);
  const found = (kinds ?? []).filter((kind) =>
    nodeLabel(t, kind).toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));
  useEffect(() => { list.current?.scrollTo?.({ top: 0 }); }, [query]);
  return (
    <div className="graph-connect-search" role="dialog" aria-label={t("graph.connectSearch", { port })} style={{ left: x, top: y }}
      onKeyDown={(event) => {
        if (event.key === "Escape") { event.stopPropagation(); close(); }
        else if (event.key === "ArrowDown" && event.target instanceof HTMLInputElement) {
          event.preventDefault();
          list.current?.querySelector<HTMLButtonElement>("button")?.focus();
        }
      }}>
      <input type="search" autoFocus aria-label={t("graph.search")} placeholder={t("graph.search")} value={query}
        onChange={(event) => setQuery(event.currentTarget.value)}
        onKeyDown={(event) => { if (event.key === "Enter" && found[0]) pick(found[0]); }} />
      {kinds === null ? <p role="status">{t("graph.loading")}</p> : found.length ? (
        <ul ref={list}>
          {found.map((kind, index) => {
            const category = types.get(kind)?.category;
            return <Fragment key={kind}>
              {category && category !== types.get(found[index - 1])?.category &&
                <li role="presentation" className="graph-catalog-group">{categoryLabel(t, category)}</li>}
              <li><button type="button" className="button" onClick={() => pick(kind)}>{nodeLabel(t, kind)}</button></li>
            </Fragment>;
          })}
        </ul>
      ) : <p>{t("graph.noNodes")}</p>}
    </div>
  );
}
