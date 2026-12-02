// The blend modes and transitions a layer or a clip offers, as the options of a select.

import { useT } from "../i18n";
import type { GraphPatch } from "../graph/api";
import type { VjBlend, VjLayer, VjLayerMixer } from "../project/types";
import type { VjOp } from "./api";
import { graphPresetLabel } from "./generators";

// Grouped as Resolume lists them.
const BLEND_GROUPS: { group: "general" | "darken" | "lighten" | "contrast" | "comparative" | "colour" | "keys"; blends: VjBlend[] }[] = [
  { group: "general", blends: ["alpha"] },
  { group: "darken", blends: ["darken", "multiply", "colorBurn"] },
  { group: "lighten", blends: ["lighten", "screen", "colorDodge"] },
  { group: "contrast", blends: ["overlay", "softLight", "hardLight", "linearLight", "vividLight", "pinLight"] },
  { group: "comparative", blends: ["add", "subtract", "difference", "differenceInverted", "exclusion"] },
  { group: "colour", blends: ["hue", "saturation", "color", "luminosity"] },
  { group: "keys", blends: ["alphaCut", "lumaKey", "lumaKeyInverted", "lumaIsAlpha", "mask50", "rgb", "displace"] },
];

const MIXER = "mixer:";

/** The Graph mixers group of a select: each mixer graph is `mixer:` and its id; `current` is kept as an entry if the graph is gone. */
function mixerOptions(t: ReturnType<typeof useT>, mixers: GraphPatch[], current: string | undefined) {
  const missing = current !== undefined && !mixers.some((mixer) => mixer.id === current);
  if (!mixers.length && !missing) return null;
  return (
    <optgroup label={t("vj.blend.group.mixers")}>
      {mixers.map((mixer) => <option key={mixer.id} value={MIXER + mixer.id}>{graphPresetLabel(t, mixer.id) ?? mixer.name}</option>)}
      {missing && <option value={MIXER + current}>{t("vj.mixer.missing")}</option>}
    </optgroup>
  );
}

/** The blend options, as a call: `Select` reads them as children, so they cannot hide in a component. */
export function blendOptions(t: ReturnType<typeof useT>, mixers: GraphPatch[] = [], current?: string) {
  return (
    <>
      {BLEND_GROUPS.map(({ group, blends }) => (
        <optgroup key={group} label={t(`vj.blend.group.${group}`)}>
          {blends.map((blend) => <option key={blend} value={blend}>{t(`vj.blend.${blend}`)}</option>)}
        </optgroup>
      ))}
      {mixerOptions(t, mixers, current)}
    </>
  );
}

/** The transition mode options: Random, then every blend and every mixer graph. */
export function transitionOptions(t: ReturnType<typeof useT>, mixers: GraphPatch[] = [], current?: string) {
  return (
    <>
      <option value="random">{t("vj.blend.random")}</option>
      {blendOptions(t, mixers, current)}
    </>
  );
}

/** The Select value of a layer or a group: its mixer graph, or else its blend. */
export const blendValue = (item: { blend?: VjBlend; mixer?: VjLayerMixer }) => (item.mixer ? MIXER + item.mixer.patch : (item.blend ?? "alpha"));

/** The edit a pick of the blend select comes to: a mixer graph is set (with the graph's default values), a blend takes the mixer away. */
export function blendEdit(owner: { layer: string } | { group: string }, value: string): VjOp {
  const mixer = value.startsWith(MIXER) ? { patch: value.slice(MIXER.length) } : null;
  if ("layer" in owner) {
    return mixer ? { op: "layerMixer", layer: owner.layer, mixer } : { op: "layerBlend", layer: owner.layer, blend: value as VjBlend };
  }
  return mixer ? { op: "groupMixer", group: owner.group, mixer } : { op: "groupBlend", group: owner.group, blend: value as VjBlend };
}

/** The Select value and the edit for a layer's transition mode, Random and each mixer graph being entries of their own. */
export const transitionValue = (layer: VjLayer) =>
  layer.transitionMixer ? MIXER + layer.transitionMixer : layer.transitionRandom ? "random" : (layer.transitionEffect ?? "alpha");

export const transitionEdit = (layer: VjLayer, value: string): VjOp =>
  value.startsWith(MIXER)
    ? { op: "layerTransitionMixer", layer: layer.id, mixer: value.slice(MIXER.length) }
    : value === "random"
      ? { op: "layerTransitionEffect", layer: layer.id, effect: layer.transitionEffect ?? "alpha", random: true }
      : { op: "layerTransitionEffect", layer: layer.id, effect: value as VjBlend };
