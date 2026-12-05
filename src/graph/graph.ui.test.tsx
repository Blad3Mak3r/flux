import { beforeEach, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { usePreferences } from "../preferences/store";
import { answer, calls } from "../test/tauri";
import GraphWindow from "./GraphEditor";
import type { GraphPatch } from "./api";

const generator: GraphPatch = {
  id: "generator", name: "Shapes", kind: "generator", duration: 10,
  nodes: [
    { id: "color", kind: "color", values: {}, x: 48, y: 60 },
    { id: "circle", kind: "circle", values: {}, x: 250, y: 100 },
  ],
  edges: [],
  output: "color",
};
const other: GraphPatch = { ...generator, id: "other", name: "Other graph" };
const preset: GraphPatch = { ...generator, id: "builtin/line-weave", name: "Line Weave" };

beforeEach(() => {
  localStorage.clear();
  usePreferences.setState({ ready: true, saved: { ...usePreferences.getState().saved, locale: "en" } });
  answer("graph_project", "project");
  answer("graph_patches", [generator, other]);
  answer("graph_active", {});
  answer("graph_catalog", { presets: [preset], nodes: [
    { kind: "color", output: "image", inputs: [{ name: "red", type: "scalar", default: 0.52 }] },
    { kind: "circle", output: "image", inputs: [{ name: "image", type: "image" }, { name: "radius", type: "scalar", default: 0.25 }] },
  ] });
  answer("graph_save", (args: Record<string, unknown>) => args.patch);
});

it("opens a built-in preset as a fresh draft and applies it as a separate project graph", async () => {
  const user = userEvent.setup();
  answer("graph_copy_preset", { ...preset, id: "preset-copy" });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: "Built-in presets" }));
  await user.click(screen.getByRole("menuitemcheckbox", { name: preset.name }));
  await user.click(screen.getByRole("button", { name: "Edit a copy" }));
  const name = screen.getByRole("textbox", { name: "Graph name" });
  expect(name).toHaveProperty("value", "Line Weave (copy)");
  expect(calls("graph_copy_preset")).toEqual([{ id: preset.id }]);
  expect(calls("graph_save")).toHaveLength(0);
  await user.type(name, " with changes");
  await user.click(screen.getByRole("button", { name: "Apply graph" }));
  expect(calls("graph_save")).toMatchObject([{
    expected: null,
    projectId: "project",
    patch: { id: "preset-copy", name: "Line Weave (copy) with changes", nodes: preset.nodes },
  }]);
  await user.click(screen.getByRole("button", { name: "Built-in presets" }));
  expect(screen.getByRole("menuitemcheckbox", { name: preset.name }).getAttribute("aria-checked")).toBe("true");
});

it("keeps an unsaved draft when opening a preset copy is canceled", async () => {
  const user = userEvent.setup();
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const name = screen.getByRole("textbox", { name: "Graph name" });
  await user.type(name, " draft");
  await user.click(screen.getByRole("button", { name: "Built-in presets" }));
  await user.click(screen.getByRole("menuitemcheckbox", { name: preset.name }));
  await user.click(screen.getByRole("button", { name: "Edit a copy" }));
  await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }));
  expect(name).toHaveProperty("value", "Shapes draft");
  expect(calls("graph_copy_preset")).toHaveLength(0);
});

it("applies a typed connection only when the draft is explicitly saved", async () => {
  render(<GraphWindow />);
  await userEvent.click(await screen.findByRole("button", { name: /Shapes/ }));
  const color = within(screen.getByRole("article", { name: "Solid color" }));
  const circle = within(screen.getByRole("article", { name: "Circle" }));
  await userEvent.click(color.getByRole("button", { name: "Graph output · Image" }));
  const number = circle.getByRole("button", { name: "Radius · Number" });
  expect(number.getAttribute("aria-disabled")).toBe("true");
  await userEvent.click(circle.getByRole("button", { name: "Image · Image" }));
  expect(calls("graph_save")).toHaveLength(0);
  await userEvent.click(screen.getByRole("button", { name: "Apply graph" }));
  expect(calls("graph_save")).toMatchObject([{
    projectId: "project",
    expected: generator,
    patch: { edges: [{ from: "color", to: "circle", input: "image" }] },
  }]);
});

it("drags a wire to a compatible input and cancels incompatible drops or Escape", async () => {
  render(<GraphWindow />);
  await userEvent.click(await screen.findByRole("button", { name: /Shapes/ }));
  const color = within(screen.getByRole("article", { name: "Solid color" }));
  const circle = within(screen.getByRole("article", { name: "Circle" }));
  const output = color.getByRole("button", { name: "Graph output · Image" });
  const image = circle.getByRole("button", { name: "Image · Image" });
  const radius = circle.getByRole("button", { name: "Radius · Number" });
  const apply = screen.getByRole<HTMLButtonElement>("button", { name: "Apply graph" });
  const canvas = screen.getByRole("group", { name: "Graph canvas" });
  fireEvent.keyDown(canvas, { key: "+" });
  fireEvent.keyDown(canvas, { key: "ArrowRight" });
  const hit = vi.fn();
  Object.defineProperty(document, "elementFromPoint", { configurable: true, value: hit });
  const start = { pointerId: 1, isPrimary: true, clientX: 10, clientY: 15 };
  const end = { ...start, clientX: 200, clientY: 90 };
  const dragTo = (input: HTMLElement) => {
    hit.mockReturnValue(input);
    fireEvent.pointerDown(output, start);
    fireEvent.pointerMove(output, end);
  };
  try {
    dragTo(radius);
    expect(radius.dataset.dropTarget).toBe("false");
    fireEvent.pointerUp(output, end);
    fireEvent.click(output, { detail: 1 });
    expect(output.getAttribute("aria-pressed")).toBe("false");
    expect(apply.disabled).toBe(true);

    dragTo(image);
    expect(image.dataset.dropTarget).toBe("true");
    fireEvent.keyDown(output, { key: "Escape" });
    fireEvent.pointerUp(output, end);
    expect(image.dataset.dropTarget).toBe("false");
    expect(apply.disabled).toBe(true);

    dragTo(image);
    fireEvent.pointerUp(output, end);
    fireEvent.click(output, { detail: 1 });
    expect(output.getAttribute("aria-pressed")).toBe("false");
    expect(image.dataset.linked).toBe("true");
    expect(calls("graph_save")).toHaveLength(0);
    await userEvent.click(apply);
    expect(calls("graph_save")).toMatchObject([{ patch: { edges: [{ from: "color", to: "circle", input: "image" }] } }]);
  } finally {
    Reflect.deleteProperty(document, "elementFromPoint");
  }
});

it("anchors wheel zoom to the pointer and navigates without editing the draft", async () => {
  render(<GraphWindow />);
  await userEvent.click(await screen.findByRole("button", { name: /Shapes/ }));
  const canvas = screen.getByRole("group", { name: "Graph canvas" });
  const plane = canvas.querySelector<HTMLElement>(".graph-plane");
  Object.defineProperties(canvas, { clientWidth: { value: 400 }, clientHeight: { value: 300 } });

  fireEvent.wheel(canvas, { ctrlKey: true, deltaY: -Math.log(2) / 0.002, clientX: 100, clientY: 50 });
  expect(plane?.style.transform).toBe("translate(-100px, -50px) scale(2)");
  fireEvent.wheel(canvas, { deltaX: 20, deltaY: 30 });
  expect(plane?.style.transform).toBe("translate(-120px, -80px) scale(2)");
  fireEvent.keyDown(canvas, { key: "ArrowUp" });
  expect(plane?.style.transform).toBe("translate(-120px, -40px) scale(2)");
  await userEvent.click(screen.getByRole("button", { name: "Fit graph to view" }));
  expect(screen.getByRole("button", { name: "Reset view (current zoom 83.6%)" })).toBeDefined();
  fireEvent.keyDown(canvas, { key: "0" });
  expect(plane?.style.transform).toMatch(/^translate\(0px(?:, 0px)?\) scale\(1\)$/);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Apply graph" }).disabled).toBe(true);
});

it("keeps the draft if a graph switch is canceled", async () => {
  render(<GraphWindow />);
  await userEvent.click(await screen.findByRole("button", { name: /Shapes/ }));
  await userEvent.type(screen.getByRole("textbox", { name: "Graph name" }), " draft");
  await userEvent.click(screen.getByRole("button", { name: /Other graph/ }));
  const dialog = within(screen.getByRole("dialog"));
  await userEvent.click(dialog.getByRole("button", { name: "Cancel" }));
  expect(screen.getByRole("textbox", { name: "Graph name" })).toHaveProperty("value", "Shapes draft");
  await userEvent.click(screen.getByRole("button", { name: /Other graph/ }));
  await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Don't save" }));
  expect(screen.getByRole("textbox", { name: "Graph name" })).toHaveProperty("value", "Other graph");
  expect(calls("graph_save")).toHaveLength(0);
});

it("duplicates a selected group as one undoable canvas edit", async () => {
  const user = userEvent.setup();
  const copies = generator.nodes.map((node) => ({ ...node, id: `${node.id}-copy`, x: node.x + 32, y: node.y + 32 }));
  answer("graph_canvas_edit", {
    patch: { ...generator, nodes: [...generator.nodes, ...copies] },
    selected: copies.map(({ id }) => id),
    clipboard: null,
  });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const color = screen.getByRole("button", { name: "Solid color", pressed: true });
  await user.click(color);
  await user.keyboard("{Shift>}");
  await user.click(screen.getByRole("button", { name: "Circle", pressed: false }));
  await user.keyboard("{/Shift}");
  await user.keyboard("{Control>}d{/Control}");
  expect(await screen.findByRole("button", { name: "Solid color", pressed: true })).toBeDefined();
  expect(screen.getAllByRole("article")).toHaveLength(4);
  expect(calls("graph_canvas_edit")).toMatchObject([{
    selected: ["color", "circle"],
    edit: { type: "duplicate" },
  }]);
  await user.click(screen.getByRole("button", { name: "Undo" }));
  expect(screen.getAllByRole("article")).toHaveLength(2);
});

it("sends the type and range of an exposed control to the backend instead of deciding them", async () => {
  const user = userEvent.setup();
  const exposed: GraphPatch = {
    ...generator,
    nodes: [{ ...generator.nodes[0], values: { red: 0.5 } }, generator.nodes[1]],
    exposed: [{ node: "color", input: "red", name: "Red", control: { type: "number", min: 0, max: 2 } }],
  };
  answer("graph_patches", [exposed]);
  answer("graph_canvas_edit", { patch: exposed, selected: ["color"], clipboard: null });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const max = screen.getByRole("spinbutton", { name: "Maximum" });
  await user.clear(max);
  await user.type(max, "4");
  await user.tab();
  expect(calls("graph_canvas_edit")[0]).toMatchObject({
    edit: { type: "setControl", node: "color", input: "red", control: { type: "number", min: 0, max: 4 } },
  });
});

it("restores the canvas view when returning to a graph", async () => {
  const user = userEvent.setup();
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const canvas = screen.getByRole("group", { name: "Graph canvas" });
  fireEvent.wheel(canvas, { ctrlKey: true, deltaY: -Math.log(2) / 0.002, clientX: 100, clientY: 50 });
  try {
    await user.click(screen.getByRole("button", { name: /Other graph/ }));
    expect(screen.getByRole("group", { name: "Graph canvas" }).querySelector<HTMLElement>(".graph-plane")
      ?.style.transform).toMatch(/^translate\(0px(?:, 0px)?\) scale\(1\)$/);
    await user.click(screen.getByRole("button", { name: /Shapes/ }));
    expect(screen.getByRole("group", { name: "Graph canvas" }).querySelector<HTMLElement>(".graph-plane")
      ?.style.transform).toBe("translate(-100px, -50px) scale(2)");
  } finally {
    fireEvent.keyDown(screen.getByRole("group", { name: "Graph canvas" }), { key: "0" });
  }
});

it("applies the generator's new clip duration with the graph draft", async () => {
  const user = userEvent.setup();
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const duration = screen.getByRole("spinbutton", { name: "New clip duration (s)" });
  expect(duration).toHaveProperty("value", "10");
  await user.clear(duration);
  await user.type(duration, "24");
  expect(calls("graph_save")).toHaveLength(0);
  await user.click(screen.getByRole("button", { name: "Apply graph" }));
  expect(calls("graph_save")).toMatchObject([{ patch: { duration: 24 } }]);
});

it("keeps the draft history after applying and never applies undo or redo itself", async () => {
  const user = userEvent.setup();
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const name = screen.getByRole("textbox", { name: "Graph name" });
  await user.type(name, "!");
  const apply = screen.getByRole("button", { name: "Apply graph" }) as HTMLButtonElement;
  await user.click(apply);
  await user.click(screen.getByRole("button", { name: "Undo" }));
  expect(name).toHaveProperty("value", "Shapes");
  expect(apply.disabled).toBe(false);
  await user.click(name);
  await user.keyboard("{Control>}{Shift>}z{/Shift}{/Control}");
  expect(name).toHaveProperty("value", "Shapes!");
  expect(apply.disabled).toBe(true);
  expect(calls("graph_save")).toHaveLength(1);
});

it("lists nodes under their category and shows a choice input as a menu of named options", async () => {
  const user = userEvent.setup();
  const lfo: GraphPatch = {
    ...generator,
    nodes: [{ id: "lfo", kind: "lfo", values: { shape: 1 }, x: 48, y: 60 }],
    output: "lfo",
  };
  answer("graph_patches", [lfo]);
  answer("graph_catalog", { presets: [], nodes: [
    { kind: "lfo", category: "signals", output: "scalar", inputs: [
      { name: "shape", type: "scalar", default: 0, step: 1, range: [0, 4], options: ["sine", "triangle", "sawUp", "sawDown", "square"] },
      { name: "beats", type: "scalar", default: 1, range: [0.0625, 64] },
    ] },
    { kind: "color", category: "patterns", output: "image", inputs: [] },
  ] });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  expect(screen.getByText("Signals")).toBeTruthy();
  expect(screen.getByText("Patterns and noise")).toBeTruthy();
  await user.click(within(screen.getByRole("article", { name: "LFO" })).getByRole("button", { name: "LFO" }));
  // The node shows the option's name on its row; the Inspector offers the menu.
  const [onNode, inInspector] = screen.getAllByText("Triangle");
  expect(onNode.closest("button")?.getAttribute("aria-label")).toBe("Shape: Triangle");
  expect(inInspector.closest("button")?.getAttribute("aria-haspopup")).toBe("listbox");
  expect(screen.queryByRole("spinbutton", { name: "Shape" })).toBeNull();
  expect(screen.getByRole("spinbutton", { name: /Beats/ })).toBeTruthy();
});

it("edits the code of a shader node, starting from the default the backend gives", async () => {
  const user = userEvent.setup();
  const shader: GraphPatch = {
    ...generator,
    nodes: [{ id: "shader", kind: "shader", values: {}, x: 48, y: 60 }],
    output: "shader",
  };
  answer("graph_patches", [shader]);
  answer("graph_catalog", { presets: [], defaultShader: "fn shade() {}", nodes: [
    { kind: "shader", category: "compose", output: "image", inputs: [
      { name: "source", type: "image" },
      { name: "a", type: "scalar", default: 0 },
    ] },
  ] });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const code = await screen.findByRole<HTMLTextAreaElement>("textbox", { name: /Shader code/ });
  expect(code.value).toBe("fn shade() {}");
  await user.click(code);
  await user.type(code, " // mine");
  await user.tab();
  await user.click(screen.getByRole("button", { name: "Apply graph" }));
  expect(calls("graph_save")).toMatchObject([{ patch: { nodes: [{ id: "shader", code: "fn shade() {} // mine" }] } }]);
});

it("picks the file of a media node from the project's media and keeps one that is gone", async () => {
  const user = userEvent.setup();
  const media: GraphPatch = {
    ...generator,
    nodes: [{ id: "file", kind: "media", values: {}, x: 48, y: 60, media: { type: "asset", asset: "gone" } }],
    output: "file",
  };
  answer("graph_patches", [media]);
  answer("graph_media_assets", [{ id: "v1", name: "Intro.mp4" }]);
  answer("graph_catalog", { presets: [], nodes: [
    { kind: "media", category: "inputs", output: "image", patchKinds: ["generator"], inputs: [
      { name: "speed", type: "scalar", default: 1 },
      { name: "opacity", type: "scalar", default: 1, range: [0, 1] },
    ] },
  ] });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  expect(await screen.findByText("Not in this project. The node shows nothing.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Video or image" }));
  await user.click(await screen.findByText("Intro.mp4"));
  await user.click(screen.getByRole("button", { name: "Apply graph" }));
  expect(calls("graph_save")).toMatchObject([{ patch: { nodes: [{ id: "file", media: { type: "asset", asset: "v1" } }] } }]);
});

it("words a refused slow shader in the user's language with the numbers the backend gives", async () => {
  const user = userEvent.setup();
  answer("graph_save", () => { throw "invalid project: shader too slow (63 ms a frame at 1920x1080, limit 40 ms)"; });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  await user.type(screen.getByRole("textbox", { name: "Graph name" }), "!");
  await user.click(screen.getByRole("button", { name: "Apply graph" }));
  expect(await screen.findByText(/too slow: about 63 ms a frame at 1920x1080, and the limit is 40 ms/)).toBeTruthy();
});

const wired: GraphPatch = {
  ...generator,
  nodes: [...generator.nodes, { id: "second", kind: "circle", values: {}, x: 250, y: 300 }],
  edges: [{ from: "color", to: "circle", input: "image" }],
};

/** Runs `gesture` with the element under the pointer faked, as the canvas finds drop targets with `elementFromPoint`. */
function under(element: () => Element | null, gesture: () => void) {
  Object.defineProperty(document, "elementFromPoint", { configurable: true, value: element });
  try {
    gesture();
  } finally {
    Reflect.deleteProperty(document, "elementFromPoint");
  }
}

const pointer = { pointerId: 1, isPrimary: true };

it("removes a wire with Alt+click on the wire or on its connected input, through the backend", async () => {
  const user = userEvent.setup();
  const free = { ...wired, edges: [] };
  answer("graph_patches", [wired]);
  answer("graph_canvas_edit", { patch: free, selected: ["circle"], clipboard: null });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const port = within(screen.getAllByRole("article", { name: "Circle" })[0]).getByRole("button", { name: "Image · Image" });
  expect(port.dataset.linked).toBe("true");
  // A plain click only selects.
  await user.click(port);
  expect(calls("graph_canvas_edit")).toHaveLength(0);
  fireEvent.click(port, { altKey: true });
  await waitFor(() => expect(port.dataset.linked).toBe("false"));
  expect(calls("graph_canvas_edit")).toMatchObject([{ edit: { type: "disconnect", node: "circle", input: "image" } }]);
  // The wire itself takes the same Alt+click, and a plain press on it does nothing.
  await user.click(screen.getByRole("button", { name: "Undo" }));
  expect(port.dataset.linked).toBe("true");
  const hit = document.querySelector(".graph-wire-hit") as Element;
  // jsdom has no pointer capture, which a press on the empty board (a pan) takes.
  Object.assign(screen.getByRole("group", { name: "Graph canvas" }), { setPointerCapture: () => undefined });
  fireEvent.pointerDown(hit, { ...pointer, button: 0 });
  expect(calls("graph_canvas_edit")).toHaveLength(1);
  fireEvent.pointerDown(hit, { ...pointer, button: 0, altKey: true });
  await waitFor(() => expect(calls("graph_canvas_edit")).toHaveLength(2));
  expect(calls("graph_canvas_edit")[1]).toMatchObject({ edit: { type: "disconnect", node: "circle", input: "image" } });
});

it("picks a wire up from its input: a drop on another input moves it, a drop on empty canvas removes it", async () => {
  const user = userEvent.setup();
  answer("graph_patches", [wired]);
  answer("graph_canvas_edit", (args: Record<string, unknown>) => {
    const edit = args.edit as { type: string };
    return { patch: { ...wired, edges: edit.type === "reconnect" ? [{ from: "color", to: "second", input: "image" }] : [] }, selected: [], clipboard: null };
  });
  answer("graph_connectable", ["circle"]);
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const [circle, second] = screen.getAllByRole("article", { name: "Circle" });
  const linked = within(circle).getByRole("button", { name: "Image · Image" });
  const target = within(second).getByRole("button", { name: "Image · Image" });
  const board = screen.getByRole("group", { name: "Graph canvas" });
  const start = { ...pointer, clientX: 10, clientY: 10, button: 0 };
  const end = { ...start, clientX: 200, clientY: 120 };

  under(() => target, () => {
    fireEvent.pointerDown(linked, start);
    fireEvent.pointerMove(linked, end);
    expect(target.dataset.dropTarget).toBe("true");
    // The wire is in the hand: it is not drawn where it was.
    expect(document.querySelectorAll(".graph-wire-hit")).toHaveLength(0);
    fireEvent.pointerUp(linked, end);
  });
  await waitFor(() => expect(calls("graph_canvas_edit")).toHaveLength(1));
  expect(calls("graph_canvas_edit")[0]).toMatchObject({
    edit: { type: "reconnect", node: "circle", input: "image", toNode: "second", toInput: "image" },
  });
  await waitFor(() => expect(target.dataset.linked).toBe("true"));

  under(() => board, () => {
    fireEvent.pointerDown(target, start);
    fireEvent.pointerMove(target, end);
    fireEvent.pointerUp(target, end);
  });
  await waitFor(() => expect(calls("graph_canvas_edit")).toHaveLength(2));
  expect(calls("graph_canvas_edit")[1]).toMatchObject({ edit: { type: "disconnect", node: "second", input: "image" } });
  // Letting go on empty canvas also asks for the nodes that take that wire.
  expect(await screen.findByRole("dialog", { name: "Add a node for Solid color" })).toBeTruthy();
  expect(calls("graph_connectable")).toMatchObject([{ from: "color" }]);
});

it("drops an output on empty canvas into a search of the kinds the backend allows, and adds the pick wired", async () => {
  const user = userEvent.setup();
  answer("graph_connectable", ["circle"]);
  answer("graph_canvas_edit", { patch: generator, selected: ["new"], clipboard: null });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const output = within(screen.getByRole("article", { name: "Solid color" })).getByRole("button", { name: "Graph output · Image" });
  const board = screen.getByRole("group", { name: "Graph canvas" });
  const start = { ...pointer, clientX: 10, clientY: 10, button: 0 };
  const end = { ...start, clientX: 320, clientY: 180 };
  under(() => board, () => {
    fireEvent.pointerDown(output, start);
    fireEvent.pointerMove(output, end);
    fireEvent.pointerUp(output, end);
  });
  const search = await screen.findByRole("dialog", { name: "Add a node for Solid color" });
  expect(calls("graph_connectable")).toMatchObject([{ from: "color", patch: { id: "generator" } }]);
  // Only what the backend listed, and typing narrows it.
  expect(within(search).getAllByRole("button")).toHaveLength(1);
  await user.type(within(search).getByRole("searchbox"), "zzz");
  expect(within(search).getByText("No matching nodes")).toBeTruthy();
  await user.clear(within(search).getByRole("searchbox"));
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog", { name: "Add a node for Solid color" })).toBeNull();
  expect(calls("graph_canvas_edit")).toHaveLength(0);

  under(() => board, () => {
    fireEvent.pointerDown(output, start);
    fireEvent.pointerMove(output, end);
    fireEvent.pointerUp(output, end);
  });
  await user.click(await within(await screen.findByRole("dialog")).findByRole("button", { name: "Circle" }));
  expect(calls("graph_canvas_edit")).toMatchObject([{ edit: { type: "addConnected", kind: "circle", from: "color", x: 320, y: 180 } }]);
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("sets an unwired number on its node by typing or scrubbing, one step of history each", async () => {
  const user = userEvent.setup();
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const node = within(screen.getByRole("article", { name: "Circle" }));
  // The colour channels of a Solid color stay in the Inspector's picker.
  expect(within(screen.getByRole("article", { name: "Solid color" })).queryByRole("button", { name: /Red:/ })).toBeNull();
  const radius = node.getByRole("button", { name: "Radius: 0.25" });
  await user.dblClick(radius);
  const field = node.getByRole("spinbutton", { name: "Radius" });
  await user.clear(field);
  await user.type(field, "0.5{Enter}");
  expect(node.getByRole("button", { name: "Radius: 0.5" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Apply graph" }));
  expect(calls("graph_save")).toMatchObject([{ patch: { nodes: [{ id: "color" }, { id: "circle", values: { radius: 0.5 } }] } }]);

  const scrub = node.getByRole("button", { name: "Radius: 0.5" });
  fireEvent.pointerDown(scrub, { ...pointer, button: 0, clientX: 100 });
  fireEvent.pointerMove(scrub, { ...pointer, clientX: 120 });
  fireEvent.pointerMove(scrub, { ...pointer, clientX: 140 });
  fireEvent.pointerUp(scrub, { ...pointer, clientX: 140 });
  expect(node.getByRole("button", { name: "Radius: 0.9" })).toBeTruthy();
  // The whole drag is one step: a single undo goes back to what was applied.
  await user.click(screen.getByRole("button", { name: "Undo" }));
  expect(node.getByRole("button", { name: "Radius: 0.5" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Undo" }));
  expect(node.getByRole("button", { name: "Radius: 0.25" })).toBeTruthy();
});

it("shows the draft's pictures on the nodes at a low rate and lets them be hidden, remembering it", async () => {
  const user = userEvent.setup();
  const width = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(800);
  const height = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(600);
  try {
    answer("graph_thumbnail", new ArrayBuffer(0));
    render(<GraphWindow />);
    await user.click(await screen.findByRole("button", { name: /Shapes/ }));
    expect(document.querySelectorAll(".graph-thumb")).toHaveLength(2);
    await waitFor(() => expect(calls("graph_thumbnail").length).toBeGreaterThan(0));
    // The draft goes with each request, and the output is named by the node, never changed in the draft.
    expect(calls("graph_thumbnail")[0]).toMatchObject({ patch: { output: "color" }, showInput: false });
    // Paused with the preview, nothing more is asked.
    await user.click(screen.getByRole("button", { name: "Pause" }));
    const asked = calls("graph_thumbnail").length;
    await new Promise((resolve) => setTimeout(resolve, 600));
    expect(calls("graph_thumbnail").length).toBeLessThanOrEqual(asked + 2);
    const toggle = screen.getByRole("button", { name: "Thumbnails" });
    expect(toggle.getAttribute("aria-pressed")).toBe("true");
    await user.click(toggle);
    expect(document.querySelectorAll(".graph-thumb")).toHaveLength(0);
    expect(localStorage.getItem("xhape.graph.thumbnails.v1")).toBe("0");
  } finally {
    width.mockRestore();
    height.mockRestore();
  }
});

const pair: GraphPatch = {
  ...generator,
  edges: [{ from: "color", to: "circle", input: "image" }],
  groups: [{ id: "g1", name: "Pair", x: 300, y: 80, nodes: ["circle"] }],
};
const topView = {
  nodes: ["color"],
  groups: [{
    id: "g1", name: "Pair", x: 300, y: 80, macro: null, containsOutput: false,
    inputs: [{ node: "circle", input: "image", name: "image", type: "image" }],
    outputs: [{ node: "circle", name: "circle", type: "image" }],
  }],
  inlets: [], outlets: [],
  edges: [{ from: { item: "color", node: "color" }, to: { item: "g1", node: "circle", port: "image" } }],
};
const innerView = {
  nodes: ["circle"], groups: [],
  inlets: [{ id: "inlet:color", source: "color", name: "color", type: "image" }],
  outlets: [{ id: "outlet:circle", node: "circle" }],
  edges: [
    { from: { item: "inlet:color", node: "color" }, to: { item: "circle", node: "circle", port: "image" } },
    { from: { item: "circle", node: "circle" }, to: { item: "outlet:circle", node: "circle" } },
  ],
};

function withSubgraph() {
  answer("graph_patches", [pair]);
  answer("graph_view", (args: Record<string, unknown>) => args.scope ? innerView : topView);
}

it("draws a subgraph as one box with its ports and wires into the member it stands for", async () => {
  const user = userEvent.setup();
  withSubgraph();
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  const box = await screen.findByRole("article", { name: "Subgraph: Pair" });
  expect(within(box).queryByText("Subgraph")).toBeNull();
  expect(screen.queryByRole("article", { name: "Circle" })).toBeNull();
  expect(calls("graph_view")[0]).toMatchObject({ scope: null, patch: { id: "generator" } });
  const input = within(box).getByRole("button", { name: "Image · Image" });
  expect(input.dataset).toMatchObject({ node: "circle", input: "image", linked: "true" });
});

it("opens a subgraph with a double click, shows its inlets and outlets, and goes back with Escape", async () => {
  const user = userEvent.setup();
  withSubgraph();
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  await user.dblClick(await screen.findByRole("button", { name: /Pair/ }));
  expect(await screen.findByRole("article", { name: "Circle" })).toBeTruthy();
  expect(screen.getByRole("article", { name: "From Solid color" })).toBeTruthy();
  expect(screen.getByRole("article", { name: "Leaves the subgraph" })).toBeTruthy();
  expect(calls("graph_view").slice(-1)[0]).toMatchObject({ scope: "g1" });
  const path = screen.getByRole("navigation", { name: "Graph path" });
  expect(within(path).getByText("Pair")).toBeTruthy();
  await user.keyboard("{Escape}");
  expect(await screen.findByRole("article", { name: "Subgraph: Pair" })).toBeTruthy();
  expect(screen.queryByRole("navigation", { name: "Graph path" })).toBeNull();
  await user.dblClick(screen.getByRole("button", { name: /Pair/ }));
  await user.click(within(await screen.findByRole("navigation", { name: "Graph path" })).getByRole("button", { name: "Graph" }));
  expect(await screen.findByRole("article", { name: "Subgraph: Pair" })).toBeTruthy();
});

it("groups the selection with Ctrl+G through the backend", async () => {
  const user = userEvent.setup();
  answer("graph_canvas_edit", { patch: pair, selected: ["g1"], clipboard: null });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  await user.click(within(screen.getByRole("article", { name: "Circle" })).getByRole("button", { name: "Circle" }));
  await user.keyboard("{Control>}g{/Control}");
  await waitFor(() => expect(calls("graph_canvas_edit")).toHaveLength(1));
  expect(calls("graph_canvas_edit")[0]).toMatchObject({ selected: ["circle"], edit: { type: "group", name: "Subgraph" } });
});

it("lists the project's macros in the node search and inserts the pick", async () => {
  const user = userEvent.setup();
  answer("graph_macros", [{ id: "m1", name: "Glow", nodes: [], edges: [], inputs: [], output: "a" }]);
  answer("graph_canvas_edit", { patch: pair, selected: ["g1"], clipboard: null });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  await user.type(screen.getByRole("searchbox", { name: "Find a node to add" }), "glo");
  await user.click(await screen.findByRole("button", { name: "Glow" }));
  await waitFor(() => expect(calls("graph_canvas_edit")).toHaveLength(1));
  expect(calls("graph_canvas_edit")[0]).toMatchObject({ edit: { type: "insertMacro", macro: "m1" } });
});

it("adds a catalog node through the backend, inside the open subgraph", async () => {
  const user = userEvent.setup();
  withSubgraph();
  answer("graph_canvas_edit", { patch: pair, selected: ["new"], clipboard: null });
  render(<GraphWindow />);
  await user.click(await screen.findByRole("button", { name: /Shapes/ }));
  await user.dblClick(await screen.findByRole("button", { name: /Pair/ }));
  await screen.findByRole("navigation", { name: "Graph path" });
  await user.click(screen.getAllByRole("button", { name: "Circle" }).filter((b) => b.closest(".graph-catalog"))[0]);
  await waitFor(() => expect(calls("graph_canvas_edit")).toHaveLength(1));
  expect(calls("graph_canvas_edit")[0]).toMatchObject({ scope: "g1", edit: { type: "add", kind: "circle" } });
});
