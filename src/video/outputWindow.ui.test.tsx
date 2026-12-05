import { afterEach, expect, it, vi } from "vitest";
import { initialDoc, placeholderProject } from "../state/doc";
import { useDoc } from "../state/store";
import { answer, calls, emit } from "../test/tauri";
import { bindAdvancedOutput, editOutputProject, followAdvancedOutput } from "./outputWindow";

const ipc = vi.hoisted(() => ({ label: "main", emitTo: vi.fn(async (_label: string, _event: string, _payload: unknown) => {}) }));
vi.mock("@tauri-apps/api/event", async () => ({
  listen: (await import("../test/tauri")).listen,
  emitTo: ipc.emitTo,
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ label: ipc.label }) }));

const project = { ...placeholderProject("Show"), mode: "vj" as const };
const original = useDoc.getState();

afterEach(() => {
  vi.unstubAllGlobals();
  useDoc.setState(original, true);
});

it("keeps an advanced-output edit and its undo out of main history", async () => {
  vi.stubGlobal("__TAURI_INTERNALS__", {});
  ipc.label = "main";
  useDoc.setState(initialDoc(project), true);
  const screens = [{ id: "main", name: "Screen A" }];
  answer("video_screen_edit", { active: "placeholder", project: { ...project, output: { ...project.output, screens } } });
  const unbind = bindAdvancedOutput();

  try {
    emit("advanced-output-request", { id: "open", projectId: "obsolete", action: { command: "video_screen_edit", args: { op: { op: "add" } } } });
    emit("advanced-output-request", { id: "edit", projectId: project.meta.id, action: { command: "video_screen_edit", args: { op: { op: "add" } } } });
    emit("advanced-output-request", { id: "undo", projectId: project.meta.id, action: { history: "undo" } });

    await vi.waitFor(() => {
      expect(ipc.emitTo).toHaveBeenCalledWith("advanced-video-output", "advanced-output-response", expect.objectContaining({ id: "undo" }));
    });
    expect(calls("video_screen_edit")).toEqual([{ project, op: { op: "add" } }]);
    expect(useDoc.getState().project.output.screens).toBeUndefined();
    expect(useDoc.getState().past).toEqual([]);
    expect(useDoc.getState().future).toEqual([]);
    expect(useDoc.getState().outputFuture[0]).toMatchObject({ kind: "screens", after: screens });
    expect(calls("project_sync")).toEqual([{ project }]);
  } finally {
    unbind?.();
  }
});

it("uses the freshest snapshot in the mapping window and sends only the edit intent back", async () => {
  vi.stubGlobal("__TAURI_INTERNALS__", {});
  ipc.label = "advanced-video-output";
  useDoc.setState(initialDoc(project), true);
  const ready = vi.fn();
  const unfollow = followAdvancedOutput(ready);

  try {
    const screens = [{ id: "main", name: "Screen A" }];
    emit("advanced-output-response", { state: { revision: 3, projectId: "show", screens } });
    const edit = editOutputProject("video_screen_edit", { op: { op: "rename", id: "main", name: "Screen B" } });
    const request = ipc.emitTo.mock.calls[0]?.[2] as { id: string };
    expect(ipc.emitTo).toHaveBeenCalledWith("main", "advanced-output-request", {
      id: request.id, projectId: "show", action: { command: "video_screen_edit", args: { op: { op: "rename", id: "main", name: "Screen B" } } },
    });
    emit("advanced-output-response", { state: { revision: 5, projectId: "show", screens: [{ id: "main", name: "Screen C" }] } });
    emit("advanced-output-response", { id: request.id, state: { revision: 4, projectId: "show", screens: [{ id: "main", name: "Screen B" }] } });
    await edit;
    expect(ready).toHaveBeenCalledTimes(2);
    expect(useDoc.getState().project.output.screens?.[0]?.name).toBe("Screen C");
    expect(calls("video_screen_edit")).toHaveLength(0);
  } finally {
    unfollow?.();
  }
});

it("keeps the Advanced Output history in place if its undo cannot reach the backend", async () => {
  vi.stubGlobal("__TAURI_INTERNALS__", {});
  ipc.label = "main";
  useDoc.setState(initialDoc(project), true);
  const screens = [{ id: "main", name: "Screen A" }];
  answer("video_screen_edit", { active: "placeholder", project: { ...project, output: { ...project.output, screens } } });
  answer("project_sync", () => { throw new Error("Show is locked"); });
  const unbind = bindAdvancedOutput();

  try {
    emit("advanced-output-request", { id: "edit", projectId: project.meta.id, action: { command: "video_screen_edit", args: { op: { op: "add" } } } });
    emit("advanced-output-request", { id: "undo", projectId: project.meta.id, action: { history: "undo" } });

    await vi.waitFor(() => {
      expect(ipc.emitTo).toHaveBeenCalledWith("advanced-video-output", "advanced-output-response", expect.objectContaining({ id: "undo", error: "Show is locked" }));
    });
    expect(useDoc.getState().project.output.screens).toEqual(screens);
    expect(useDoc.getState().outputPast).toHaveLength(1);
    expect(useDoc.getState().outputFuture).toHaveLength(0);
  } finally {
    unbind?.();
  }
});
