import { expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { blendEdit, blendOptions, blendValue, transitionEdit, transitionOptions, transitionValue } from "./LayerOptions";
import type { GraphPatch } from "../graph/api";
import type { VjLayer } from "../project/types";

const wipe: GraphPatch = { id: "builtin/wipe", name: "Wipe", kind: "mixer", duration: 1, nodes: [], edges: [], output: "output" };
const t = ((key: string) => key) as never;

it("lists the mixer graphs with the blends, and keeps one whose graph is gone", () => {
  render(<select aria-label="blend">{blendOptions(t, [wipe], "gone")}</select>);
  const select = screen.getByRole("combobox", { name: "blend" });
  expect(select.querySelectorAll("optgroup")).toHaveLength(8);
  expect(screen.getByRole("option", { name: "vj.mixer.wipe" })).toHaveProperty("value", "mixer:builtin/wipe");
  expect(screen.getByRole("option", { name: "vj.mixer.missing" })).toHaveProperty("value", "mixer:gone");
  render(<select aria-label="transition">{transitionOptions(t)}</select>);
  expect(screen.getByRole("combobox", { name: "transition" }).querySelectorAll("optgroup")).toHaveLength(7);
});

it("sets a mixer graph from the select and takes it away with a blend", () => {
  expect(blendValue({ blend: "add" })).toBe("add");
  expect(blendValue({ blend: "add", mixer: { patch: "builtin/wipe" } })).toBe("mixer:builtin/wipe");
  expect(blendEdit({ layer: "l1" }, "mixer:builtin/wipe")).toEqual({ op: "layerMixer", layer: "l1", mixer: { patch: "builtin/wipe" } });
  expect(blendEdit({ group: "g1" }, "mixer:builtin/wipe")).toEqual({ op: "groupMixer", group: "g1", mixer: { patch: "builtin/wipe" } });
  expect(blendEdit({ layer: "l1" }, "screen")).toEqual({ op: "layerBlend", layer: "l1", blend: "screen" });
  expect(blendEdit({ group: "g1" }, "screen")).toEqual({ op: "groupBlend", group: "g1", blend: "screen" });
});

it("picks a transition's graph or blend from one select", () => {
  const layer: VjLayer = { id: "l1", transitionMixer: "builtin/wipe" };
  expect(transitionValue(layer)).toBe("mixer:builtin/wipe");
  expect(transitionValue({ id: "l1", transitionRandom: true })).toBe("random");
  expect(transitionEdit(layer, "mixer:builtin/wipe")).toEqual({ op: "layerTransitionMixer", layer: "l1", mixer: "builtin/wipe" });
  expect(transitionEdit(layer, "add")).toEqual({ op: "layerTransitionEffect", layer: "l1", effect: "add" });
});
