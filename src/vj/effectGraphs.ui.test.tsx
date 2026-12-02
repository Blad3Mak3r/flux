import { expect, it } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { answer } from "../test/tauri";
import type { GraphPatch } from "../graph/api";
import type { VjEffect } from "../project/types";
import { useEffectGraphs } from "./effectGraphs";
import { effectName } from "./effects";

const t = ((key: string) => key) as never;
const glow: GraphPatch = { id: "builtin/soft-glow", name: "Soft Glow", kind: "effect", duration: 10, nodes: [], edges: [], output: "output" };
const mine: GraphPatch = { ...glow, id: "mine", name: "Mine" };

it("names a built-in effect graph in the user's language and lists it before the project's", async () => {
  answer("graph_catalog", { nodes: [], presets: [], mixerPresets: [], effectPresets: [glow], defaultShader: "" });
  const effect = { id: "e1", effect: "graph", patch: glow.id } as unknown as VjEffect;
  expect(effectName(t, effect, undefined)).toBe("vj.graphEffect.softGlow");
  expect(effectName(t, { ...effect, patch: "mine" } as unknown as VjEffect, { patches: [mine], active: {} })).toBe("Mine");
  function List() {
    return <ul>{useEffectGraphs({ patches: [mine, { ...mine, id: "mixer", kind: "mixer" }], active: {} }).map((patch) => <li key={patch.id}>{patch.id}</li>)}</ul>;
  }
  render(<List />);
  await waitFor(() => expect(screen.getAllByRole("listitem").map((item) => item.textContent)).toEqual([glow.id, "mine"]));
});
