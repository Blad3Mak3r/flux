// The controls a graph exposes to the VJ window. A clip or an effect that uses the graph keeps its own value of each,
// by the control's key, and shows them with the rows of the built-in settings (slider, modulation, mapping). The mixer
// is one for the whole show, so its controls change the graph itself.

import { useT } from "../i18n";
import { parameterKey } from "../graph/api";
import type { GraphPatch } from "../graph/api";
import type { VjClip, VjEffectKind, VjGenerator, VjLayerMixer, VjModulations, VjParamValue } from "../project/types";
import type { VjParamSpec } from "./api";
import { Scrub } from "./controls";
import { Params } from "./Params";
import type { Changed, ParamBinding } from "./Params";
import { edit, preview } from "./store";

type Graphed = Extract<VjGenerator, { kind: "graph" }>;
type Values = Record<string, number>;

const defaultOf = (patch: GraphPatch, key: string) => {
  const field = patch.exposed?.find((item) => parameterKey(item) === key);
  return field && patch.nodes.find((node) => node.id === field.node)?.values[field.input];
};

/** The settings the exposed inputs of a graph are drawn as: numbers over their range, and toggles as switches. */
function paramsOf(patch: GraphPatch, modulatable = true): VjParamSpec[] {
  return (patch.exposed ?? []).flatMap((field): VjParamSpec[] => {
    const key = parameterKey(field);
    const base = defaultOf(patch, key);
    if (base === undefined || !field.control) return [];
    if (field.control.type === "toggle") return [{ type: "flag", key, default: base >= 0.5 }];
    const { min, max } = field.control;
    return [{ type: "number", key, min, max, step: 0.01, default: base, whole: false, unit: "", snap: [], modulatable }];
  });
}

/** What the rows of a graph's controls read and where they write: this clip's or effect's own `values`, by key. */
function bindingOf(patch: GraphPatch, values: Values, send: (values: Values, kept: boolean) => void, as: Pick<ParamBinding, "map" | "target" | "modulation">): ParamBinding {
  const toggles = new Set((patch.exposed ?? []).filter((field) => field.control?.type === "toggle").map(parameterKey));
  const change = (changed: Changed, kept: boolean) =>
    send({ ...values, ...Object.fromEntries(Object.entries(changed).map(([key, value]) => [key, Number(value)])) }, kept);
  return {
    value: (key): VjParamValue | undefined => {
      const value = values[key] ?? defaultOf(patch, key);
      return toggles.has(key) && value !== undefined ? value >= 0.5 : value;
    },
    move: (changed) => change(changed, false),
    keep: (changed) => change(changed, true),
    label: (key) => patch.exposed?.find((field) => parameterKey(field) === key)?.name ?? key,
    mapFlags: true,
    ...as,
  };
}

/** The controls of the graph a generator clip draws, with the values of the clip. */
export function GraphClipControls({ clip, generator, patch, modulation }: { clip: string; generator: Graphed; patch: GraphPatch | undefined; modulation: VjClip["modulation"] }) {
  if (!patch?.exposed?.length) return null;
  const send = (values: Values, kept: boolean) => {
    const op = { op: "clipGenerator" as const, clip, generator: { ...generator, values } };
    if (kept) void edit(op);
    else preview(op);
  };
  const binding = bindingOf(patch, generator.values ?? {}, send, {
    map: (key) => ({ kind: "generatorNumber", clip, name: key }),
    target: (key) => ({ clip, field: `generator.${key}` }),
    modulation: (key) => modulation?.[`generator.${key}`],
  });
  return <Params params={paramsOf(patch)} animated={false} binding={binding} />;
}

/**
 * The controls of the mixer graph a layer or a group is mixed with, with the values of that layer or group. A layer's
 * can be mapped and modulated; a group has no modulation, so its controls are only mapped.
 */
export function GraphMixerControls({ owner, mixer, patch, modulation }: { owner: { layer: string } | { group: string }; mixer: VjLayerMixer; patch: GraphPatch | undefined; modulation?: VjModulations }) {
  if (!patch?.exposed?.length) return null;
  const layer = "layer" in owner;
  const send = (values: Values, kept: boolean) => {
    const next = { ...mixer, values };
    const op = layer ? { op: "layerMixer" as const, layer: owner.layer, mixer: next } : { op: "groupMixer" as const, group: owner.group, mixer: next };
    if (kept) void edit(op);
    else preview(op);
  };
  const binding = bindingOf(patch, mixer.values ?? {}, send, {
    map: (key) => (layer ? { kind: "layerMixer", layer: owner.layer, name: key } : { kind: "groupMixer", group: owner.group, name: key }),
    // Only read for a number that can be modulated, which a group's are not.
    target: (key) => ({ layer: layer ? owner.layer : "", field: `mixer.${key}` }),
    modulation: (key) => modulation?.[`mixer.${key}`],
  });
  return <Params params={paramsOf(patch, layer)} animated={false} binding={binding} />;
}

/** The controls of the graph an effect runs, with the values of the effect. */
export function GraphEffectControls({ id, kind, patch, modulation }: { id: string; kind: VjEffectKind; patch: GraphPatch | undefined; modulation: VjModulations | undefined }) {
  if (!patch?.exposed?.length) return null;
  const send = (values: Values, kept: boolean) => {
    const op = { op: "effectParams" as const, effect: id, kind: { ...kind, values } as unknown as VjEffectKind };
    if (kept) void edit(op);
    else preview(op);
  };
  const own = (kind as unknown as { values?: Values }).values ?? {};
  const binding = bindingOf(patch, own, send, {
    map: (key) => ({ kind: "effectParam", effect: id, param: key }),
    target: (key) => ({ effect: id, param: key }),
    modulation: (key) => modulation?.[key],
  });
  return <Params params={paramsOf(patch)} animated={false} binding={binding} />;
}

/** The controls of the mixer, which is one for the whole show: they change the graph itself. */
export function GraphControls({ patch }: { patch: GraphPatch | undefined }) {
  const t = useT();
  if (!patch?.exposed?.length) return null;
  return (
    <div className="vj-graph-controls">
      <p className="vj-dim">{t("graph.sharedParameters")}</p>
      {patch.exposed.map((field) => {
        const value = patch.nodes.find((node) => node.id === field.node)?.values[field.input];
        if (value === undefined || !field.control) return null;
        const change = (value: number) => ({ op: "setGraphParameter" as const, patch: patch.id, node: field.node, input: field.input, value });
        const range = field.control.type === "number" ? field.control.max - field.control.min : 1;
        return (
          <div className="vj-f" key={JSON.stringify([field.node, field.input])}>
            <span>{field.name}</span>
            {field.control.type === "toggle" ? (
              <button type="button" role="switch" aria-checked={value >= 0.5} className={`vj-sw${value >= 0.5 ? " on" : ""}`}
                aria-label={field.name} onClick={() => void edit(change(value >= 0.5 ? 0 : 1))}>
                <i />
              </button>
            ) : (
              <div className="vj-scrubs one">
                <Scrub label={t("graph.adjustValue")} name={field.name} value={value} shown={1} reset={value}
                  unit="" decimals={3} step={0.01} perPixel={range / 160} onMove={(next) => preview(change(next))}
                  onSet={(next) => void edit(change(next))} onCancel={() => preview(change(value))} />
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
