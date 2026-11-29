// The faders of a layer header (master, audio, video, transition) and the time of the clip on air.

import { useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, PointerEvent } from "react";
import { PlayIcon } from "../components/icons";
import { useT } from "../i18n";
import type { VjTarget } from "../project/types";
import { useVj } from "./store";
import { mappable } from "./mapModel";
import { clock } from "./VideoThumb";

/** A fader: its letter is the handle, its colour says what it moves. */
export function Fader({ letter, label, value, horizontal, off, progress, modulated, map, onMove, onSet, onReset }: {
  letter: string;
  label: string;
  value: number;
  horizontal?: boolean;
  off?: boolean;
  /** The layer and field of this fader when it is modulated: a mark shows where the modulated value is. */
  modulated?: { layer: string; field: string };
  /** How far what the fader times is, 0 to 1, while it runs: the transition of the T fader. */
  progress?: number | null;
  /** What the fader is in the map mode. */
  map?: VjTarget;
  onMove: (value: number) => void;
  onSet: (value: number) => Promise<unknown>;
  /** Right click: back to the default the backend holds. */
  onReset: () => void;
}) {
  const [held, setHeld] = useState<number | null>(null);
  const pointer = useRef<number | null>(null);
  const gesture = useRef(0);
  const shown = held ?? value;
  const now = useVj((vj) => (modulated ? vj.mod.layers[modulated.layer]?.[modulated.field] : undefined));
  const t = useT();
  const at = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const position = horizontal ? (event.clientX - box.left) / box.width : 1 - (event.clientY - box.top) / box.height;
    return Math.min(1, Math.max(0, position));
  };
  const commit = (v: number) => {
    const id = ++gesture.current;
    setHeld(v);
    // Keep the handle at its released position until the backend's value is applied.
    void onSet(v).finally(() => {
      if (gesture.current === id) setHeld(null);
    });
  };
  const cancel = (event: PointerEvent<HTMLDivElement>) => {
    if (pointer.current !== event.pointerId) return;
    pointer.current = null;
    setHeld(null);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.key === "ArrowUp" || event.key === "ArrowRight" ? 0.05
      : event.key === "ArrowDown" || event.key === "ArrowLeft" ? -0.05 : 0;
    if (pointer.current !== null || (!step && event.key !== "Home" && event.key !== "End")) return;
    event.preventDefault();
    event.stopPropagation();
    commit(event.key === "Home" ? 0 : event.key === "End" ? 1 : Math.min(1, Math.max(0, shown + step)));
  };
  return (
    <div
      className={`vj-fader${horizontal ? " horizontal" : ""}${off ? " off" : ""}${modulated ? " modulated" : ""}`}
      data-letter={letter}
      {...mappable(map)}
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-orientation={horizontal ? "horizontal" : "vertical"}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(shown * 100)}
      title={`${label} ${Math.round(shown * 100)}${modulated ? ` · ${t("vj.layer.modulated")}` : ""} · ${t("vj.fader.reset")}`}
      style={{ "--v": shown, ...(now === undefined ? {} : { "--mv": Math.min(1, Math.max(0, now)) }) } as CSSProperties}
      onKeyDown={onKeyDown}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
        ++gesture.current;
        pointer.current = null;
        setHeld(null);
        onReset();
      }}
      onPointerDown={(event) => {
        if (event.button !== 0 || pointer.current !== null) return;
        ++gesture.current;
        pointer.current = event.pointerId;
        event.currentTarget.setPointerCapture(event.pointerId);
        const v = at(event);
        setHeld(v);
        onMove(v);
      }}
      onPointerMove={(event) => {
        if (pointer.current !== event.pointerId) return;
        const v = at(event);
        setHeld(v);
        onMove(v);
      }}
      onPointerUp={(event) => {
        if (pointer.current !== event.pointerId) return;
        pointer.current = null;
        commit(at(event));
      }}
      onPointerCancel={cancel}
      onLostPointerCapture={cancel}
    >
      <i />
      {progress != null && <u style={{ "--p": progress } as CSSProperties} />}
      {now !== undefined && <em aria-hidden="true" />}
      <b>{letter}</b>
    </div>
  );
}

/** The countdown and progress of what `layer` plays (its `clip` only, when given): the one part
 * that changes on every poll, so the cell or header around it does not draw again. */
export function PlayTime({ layer, clip, countdown }: { layer: string; clip?: string; countdown: "header" | "cell" }) {
  const shown = (vj: ReturnType<typeof useVj.getState>) =>
    vj.play.playing.find((p) => p.layer === layer && (clip === undefined || p.clip === clip));
  const progress = useVj((vj) => shown(vj)?.progress);
  const remaining = useVj((vj) => shown(vj)?.remaining);
  const left = remaining == null ? null : clock(remaining);
  return (
    <>
      {countdown === "header" && left !== null && <span className="vj-time">-{left}</span>}
      {countdown === "cell" && <span className="vj-air"><PlayIcon />{left ?? ""}</span>}
      {progress != null && <span className="vj-bar"><i style={{ width: `${progress * 100}%` }} /></span>}
    </>
  );
}
