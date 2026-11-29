import type { CSSProperties } from "react";
import type { VjGenerator, VjGeneratorKind } from "../project/types";
import type { MessageKey, Translate } from "../i18n";
import type { GraphLibrary } from "../graph/api";

/** The generators the browser offers, in its order. */
export const GENERATORS: Exclude<VjGeneratorKind, "graph">[] = ["solid", "strobe", "gradient", "bars", "noise", "text", "liveInput"];

const GRAPH_PRESET_LABELS = new Map<string, MessageKey>([
  ["builtin/line-weave", "vj.generator.lineWeave"],
  ["builtin/chromatic-drift", "vj.generator.chromaticDrift"],
]);

export function graphPresetLabel(t: Translate, id: string): string | undefined {
  const key = GRAPH_PRESET_LABELS.get(id);
  return key ? t(key) : undefined;
}

export function graphName(t: Translate, id: string, library?: GraphLibrary): string | undefined {
  return graphPresetLabel(t, id)
    ?? library?.patches.find((patch) => patch.id === id && patch.kind === "generator")?.name;
}

export function generatorName(t: Translate, generator: VjGenerator, library?: GraphLibrary): string {
  if (generator.kind !== "graph") return t(`vj.generator.${generator.kind}`);
  return graphName(t, generator.patch, library) ?? t("vj.generator.graphMissing");
}

/** The colours of the bars, left to right, as the backend draws them. */
const BARS = ["#ffffff", "#ffff00", "#00ffff", "#00ff00", "#ff00ff", "#ff0000", "#0000ff"];

const NOISE = `url("data:image/svg+xml,${encodeURIComponent(
  "<svg xmlns='http://www.w3.org/2000/svg' width='160' height='90'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='2' stitchTiles='stitch'/><feColorMatrix type='saturate' values='0'/></filter><rect width='100%' height='100%' filter='url(#n)'/></svg>",
)}")`;

/** A live input's sketch: a camera's body and lens on the dark of an empty composition. */
const CAMERA = `url("data:image/svg+xml,${encodeURIComponent(
  "<svg xmlns='http://www.w3.org/2000/svg' width='160' height='90'><rect x='46' y='28' width='68' height='40' rx='5' fill='none' stroke='#8a929a' stroke-width='4'/><circle cx='80' cy='48' r='11' fill='none' stroke='#8a929a' stroke-width='4'/></svg>",
)}")`;

/** A text block's sketch: its letters in its colour on the dark of an empty composition. */
const sketch = (colour: string) =>
  `url("data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns='http://www.w3.org/2000/svg' width='160' height='90'><text x='80' y='60' text-anchor='middle' font-family='sans-serif' font-weight='700' font-size='46' fill='${colour.replace(/[^#0-9a-fA-F]/g, "")}'>Aa</text></svg>`,
  )}")`;

/**
 * How a generator's thumbnail looks: a still sketch of what it draws, for the cells, the browser and the
 * inspector. A strobe is shown as stripes rather than flashing, so a screen full of them never blinks.
 * Parameters left out show as the backend's defaults.
 */
export function swatch(generator: VjGenerator): CSSProperties {
  switch (generator.kind) {
    case "solid":
      return { background: generator.colour ?? "#ffffff" };
    case "strobe": {
      const colour = generator.colour ?? "#ffffff";
      return { background: `repeating-linear-gradient(135deg, ${colour} 0 6px, #050607 6px 14px)` };
    }
    case "gradient":
      // CSS measures from the top, clockwise; the backend from the left towards the bottom.
      return {
        background: `linear-gradient(${(generator.angle ?? 0) + 90}deg, ${generator.from ?? "#000000"}, ${generator.to ?? "#ffffff"})`,
      };
    case "bars": {
      const stops = BARS.map((c, i) => `${c} ${(i / BARS.length) * 100}% ${((i + 1) / BARS.length) * 100}%`);
      return { background: `linear-gradient(90deg, ${stops.join(", ")})` };
    }
    case "graph":
      switch (generator.patch) {
        case "builtin/line-weave":
          return { background: "repeating-linear-gradient(112deg, transparent 0 11px, #050b16 11px 16px), linear-gradient(125deg, #6df3f3, #ee6aad)" };
        case "builtin/chromatic-drift":
          return { background: "linear-gradient(125deg, #292052, #717fb1 56%, #f39488)" };
        default:
          return { background: "repeating-linear-gradient(135deg, #222638 0 10px, #2f3b52 10px 11px, #222638 11px 17px)" };
      }
    case "text":
      return { backgroundColor: "#050607", backgroundImage: sketch(generator.colour ?? "#ffffff"), backgroundSize: "cover" };
    case "liveInput":
      return { backgroundColor: "#050607", backgroundImage: CAMERA, backgroundSize: "cover" };
    case "noise":
      return {
        backgroundColor: generator.colour ?? "#ffffff",
        backgroundImage: NOISE,
        backgroundSize: "cover",
        backgroundBlendMode: "multiply",
      };
  }
}
