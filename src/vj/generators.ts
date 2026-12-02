import type { CSSProperties } from "react";
import type { VjGenerator, VjGeneratorKind } from "../project/types";
import type { MessageKey, Translate } from "../i18n";
import type { GraphLibrary } from "../graph/api";

/** The generators the browser offers, in its order. */
export const GENERATORS: Exclude<VjGeneratorKind, "graph">[] = ["solid", "strobe", "gradient", "bars", "noise", "text", "outline", "chaser", "liveInput"];

const GRAPH_PRESET_LABELS = new Map<string, MessageKey>([
  ["builtin/line-weave", "vj.generator.lineWeave"],
  ["builtin/chromatic-drift", "vj.generator.chromaticDrift"],
  ["builtin/radial-rings", "vj.generator.radialRings"],
  ["builtin/tilted-checkerboard", "vj.generator.tiltedCheckerboard"],
  ["builtin/line-landscape", "vj.generator.lineLandscape"],
  ["builtin/crossing-waves", "vj.generator.crossingWaves"],
  ["builtin/spiral-bloom", "vj.generator.spiralBloom"],
  ["builtin/pulse-tunnel", "vj.generator.pulseTunnel"],
  ["builtin/geometric-tiles", "vj.generator.geometricTiles"],
  ["builtin/noise-field", "vj.generator.noiseField"],
  ["builtin/voronoi-cells", "vj.generator.voronoiCells"],
  ["builtin/kaleido-bloom", "vj.generator.kaleidoBloom"],
  ["builtin/glow-rings", "vj.generator.glowRings"],
  ["builtin/feedback-tunnel", "vj.generator.feedbackTunnel"],
  ["builtin/shader-plasma", "vj.generator.shaderPlasma"],
  ["builtin/wipe", "vj.mixer.wipe"],
  ["builtin/noise-dissolve", "vj.mixer.noiseDissolve"],
  ["builtin/circle-reveal", "vj.mixer.circleReveal"],
  ["builtin/soft-glow", "vj.graphEffect.softGlow"],
  ["builtin/echo-trails", "vj.graphEffect.echoTrails"],
  ["builtin/rgb-split", "vj.graphEffect.rgbSplit"],
  ["builtin/kaleido-mirror", "vj.graphEffect.kaleidoMirror"],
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

/** An outline's sketch: a rectangle's outline in its colour on the dark of an empty composition. */
const outline = (colour: string) =>
  `url("data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns='http://www.w3.org/2000/svg' width='160' height='90'><rect x='30' y='18' width='100' height='54' fill='none' stroke='${colour.replace(/[^#0-9a-fA-F]/g, "")}' stroke-width='5'/></svg>`,
  )}")`;

/** A chaser's sketch: a row of small rectangles in its colour, one lit, on the dark of an empty composition. */
const chaser = (colour: string) =>
  `url("data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns='http://www.w3.org/2000/svg' width='160' height='90'>${[0, 1, 2, 3]
      .map((i) => `<rect x='${14 + i * 36}' y='28' width='28' height='34' fill='${i === 1 ? colour.replace(/[^#0-9a-fA-F]/g, "") : "#2a3036"}'/>`)
      .join("")}</svg>`,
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
        case "builtin/radial-rings":
          return { background: "repeating-radial-gradient(circle, transparent 0 3px, #060211 4px 8px), linear-gradient(125deg, #ff7d18, #ef218a)" };
        case "builtin/tilted-checkerboard":
          return { background: "repeating-conic-gradient(from 26deg, #470a21 0deg 90deg, #ffad66 90deg 180deg) center / 28px 23px" };
        case "builtin/line-landscape":
          return { background: "repeating-radial-gradient(ellipse 120% 76% at 45% 130%, #3bcfc2 0 1px, transparent 2px 6px) bottom / 100% 53% no-repeat, linear-gradient(#040b1f, #381447)" };
        case "builtin/crossing-waves":
          return { background: "repeating-radial-gradient(ellipse at 92% -60%, #c288fc 0 1px, transparent 2px 6px), repeating-radial-gradient(ellipse at 14% 145%, #6be8ff 0 1px, #0f0942 2px 6px)" };
        case "builtin/spiral-bloom":
          return { background: "repeating-radial-gradient(ellipse at 46% 56%, transparent 0 3px, #1b0426 5px 7px, transparent 10px 12px), conic-gradient(from -50deg, #1b0426, #f2247a, #a88cff, #1b0426, #f2247a, #1b0426)" };
        case "builtin/pulse-tunnel":
          return { background: "radial-gradient(circle at center, #020a08 0 8%, transparent 55%), repeating-radial-gradient(circle at center, #020a08 0 4%, #048a66 6%, #9ef038 9%, #020a08 10% 12%)" };
        case "builtin/geometric-tiles":
          return { background: "radial-gradient(circle at center, #70ebad 0 2px, transparent 2.5px) center / 16px 14px, conic-gradient(from 45deg, #090a0e 0 25%, #ef752b 25% 50%, #090a0e 50% 75%, #ef752b 75%) center / 16px 14px" };
        case "builtin/noise-field":
          return { background: "radial-gradient(ellipse at 28% 62%, #0b8f8a 0, transparent 38%), radial-gradient(ellipse at 74% 30%, #f06a4e 0, transparent 42%), linear-gradient(125deg, #7a1f9a, #2b3b8f 60%, #c64a8a)" };
        case "builtin/voronoi-cells":
          return { background: "radial-gradient(circle at 22% 30%, #3b1a9a 0 14%, transparent 15%), radial-gradient(circle at 70% 24%, #3b1a9a 0 12%, transparent 13%), radial-gradient(circle at 46% 74%, #3b1a9a 0 16%, transparent 17%), linear-gradient(125deg, #f0a0a0, #ffd98a)" };
        case "builtin/kaleido-bloom":
          return { background: "repeating-conic-gradient(from 0deg at 50% 50%, #fb5c48 0deg 9deg, transparent 9deg 22deg, #70ebad 22deg 26deg, transparent 26deg 45deg), radial-gradient(circle at center, #04021a, #3b1a9a)" };
        case "builtin/glow-rings":
          return { background: "repeating-radial-gradient(circle at center, #01030d 0 5%, #66e0ff 7%, #ff4fb8 10%, #01030d 12% 14%)" };
        case "builtin/feedback-tunnel":
          return { background: "radial-gradient(circle at center, #8ae4ff 0 5%, transparent 6%), repeating-radial-gradient(circle at center, #1a0d3a 0 6%, #8a3a9a 9%, #1a0d3a 14%)" };
        case "builtin/shader-plasma":
          return { background: "radial-gradient(ellipse at 24% 34%, #ff4fd8 0 16%, transparent 30%), radial-gradient(ellipse at 70% 66%, #5fe8ff 0 14%, transparent 30%), radial-gradient(ellipse at 76% 22%, #ffe14f 0 10%, transparent 24%), linear-gradient(120deg, #c05cff, #ff8ad8 50%, #7ad0ff)" };
        default:
          return { background: "repeating-linear-gradient(135deg, #222638 0 10px, #2f3b52 10px 11px, #222638 11px 17px)" };
      }
    case "text":
      return { backgroundColor: "#050607", backgroundImage: sketch(generator.colour ?? "#ffffff"), backgroundSize: "cover" };
    case "outline":
      return { backgroundColor: "#050607", backgroundImage: outline(generator.colour ?? "#ffffff"), backgroundSize: "cover" };
    case "chaser":
      return { backgroundColor: "#050607", backgroundImage: chaser(generator.colour ?? "#ffffff"), backgroundSize: "cover" };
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
