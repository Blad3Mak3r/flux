// The rows of a list of settings, each drawn as its spec says: the effects' settings from the backend's catalogue and
// the controls a graph exposes. What a row reads and where its changes go is the binding's, so the same rows serve an
// effect, a graph effect and a graph generator clip.

import { Fragment } from "react";
import type { ReactNode } from "react";
import { useT } from "../i18n";
import type { VjModulation, VjParamValue, VjTarget } from "../project/types";
import type { ModTarget, VjParamSpec } from "./api";
import { ColourField, Scrub, Segments } from "./controls";
import { choiceKey } from "./effects";
import { ModPanel, ModScrub, beatLabel } from "./Modulation";
import type { ModRange } from "./Modulation";
import { mappable } from "./mapModel";

export type Changed = Record<string, VjParamValue>;

/** What a list of settings reads and writes: values by key, changes to preview and keep, and what each setting is mapped and modulated as. */
export interface ParamBinding {
  value: (key: string) => VjParamValue | undefined;
  move: (changed: Changed) => void;
  keep: (changed: Changed) => void;
  label: (key: string) => string;
  map: (key: string) => VjTarget;
  /** Whether an on or off setting can be mapped too: a graph's toggle is a number from 0 to 1 to the backend. */
  mapFlags?: boolean;
  target: (key: string) => ModTarget;
  modulation: (key: string) => VjModulation | undefined;
}

type NumberParam = Extract<VjParamSpec, { type: "number" }>;

const rangeOf = (param: NumberParam): ModRange => {
  const percent = param.unit === "%";
  return { min: param.min, max: param.max, shown: percent ? 100 : 1, unit: param.unit, decimals: percent || param.whole ? 0 : param.step >= 0.1 ? 1 : 2 };
};

/** The settings in `params`, one row each (a pair of numbers that belong together share one). */
export function Params({ params, animated, binding }: { params: VjParamSpec[]; animated: boolean; binding: ParamBinding }) {
  const t = useT();
  const { move, keep, label, value } = binding;
  const scrub = (param: NumberParam, tag: string) => {
    const range = rangeOf(param);
    const shared = {
      label: tag, name: label(param.key), value: value(param.key) as number, shown: range.shown, reset: param.default, unit: param.unit,
      decimals: range.decimals, perPixel: (param.max - param.min) / 160, step: param.whole ? 1 : param.step,
      onMove: (v: number) => move({ [param.key]: v }), onSet: (v: number) => keep({ [param.key]: v }),
      map: binding.map(param.key),
    };
    if (!param.modulatable) return <Scrub key={param.key} {...shared} />;
    return <ModScrub key={param.key} {...shared} target={binding.target(param.key)} modulation={binding.modulation(param.key)} range={range} />;
  };
  // The sub-row of a modulated setting, under the row that holds it.
  const panel = (param: VjParamSpec) =>
    param.type === "number" && param.modulatable
      ? <ModPanel key={`m-${param.key}`} target={binding.target(param.key)} modulation={binding.modulation(param.key)} range={rangeOf(param)} />
      : null;
  const control = (param: VjParamSpec): ReactNode => {
    switch (param.type) {
      case "number":
        if (param.snap.length > 0) {
          const options = param.snap.map(String);
          return (
            <Segments options={options} value={String(value(param.key))} label={(o) => beatLabel(Number(o))}
              onPick={(o) => keep({ [param.key]: param.snap[options.indexOf(o)] })} />
          );
        }
        return <div className="vj-scrubs one">{scrub(param, "↔")}</div>;
      case "choice":
        return (
          <Segments options={param.options} value={value(param.key) as string} label={(o) => t(choiceKey(param.key, o))}
            onPick={(o) => keep({ [param.key]: o })} />
        );
      case "colour":
        return (
          <ColourField value={value(param.key) as string} label={label(param.key)}
            onMove={(colour) => move({ [param.key]: colour })} onSet={(colour) => keep({ [param.key]: colour })} />
        );
      case "flag": {
        const on = value(param.key) === true;
        const toggle = (
          <button type="button" role="switch" aria-checked={on} className={`vj-sw${on ? " on" : ""}`}
            aria-label={label(param.key)} onClick={() => keep({ [param.key]: !on })}>
            <i />
          </button>
        );
        return binding.mapFlags ? <span className="vj-map-w" {...mappable(binding.map(param.key))}>{toggle}</span> : toggle;
      }
    }
  };

  const rows: ReactNode[] = [];
  for (let at = 0; at < params.length; at++) {
    const param = params[at];
    // An effect that is free counts in Hz and one that is synced in beats: only the one that applies shows.
    if (animated && ((param.key === "rate" && value("sync") !== "free") || (param.key === "beats" && value("sync") !== "beats"))) continue;
    const next = params[at + 1];
    const pair =
      param.type === "number" && next?.type === "number" &&
      ((param.key === "x" && next.key === "y") || (param.key === "columns" && next.key === "rows"));
    if (pair) {
      const [first, second] = param.key === "x" ? ["X", "Y"] : ["C", "R"];
      rows.push(
        <Fragment key={param.key}>
          <div className="vj-f"><span>{label(param.key + next.key)}</span>
            <div className="vj-scrubs">{scrub(param, first)}{scrub(next, second)}</div>
          </div>
          {panel(param)}{panel(next)}
        </Fragment>,
      );
      at++;
      continue;
    }
    rows.push(<Fragment key={param.key}><div className="vj-f"><span>{label(param.key)}</span>{control(param)}</div>{panel(param)}</Fragment>);
  }
  return <div className="vj-fx-p">{rows}</div>;
}
