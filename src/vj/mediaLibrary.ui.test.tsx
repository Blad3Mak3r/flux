import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, it, vi } from "vitest";
import { fail } from "../state/fail";
import { MediaLibrary } from "./MediaLibrary";
import { DROP_LIBRARY_FOLDERS } from "./shared";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../state/fail", () => ({ fail: vi.fn() }));
vi.mock("../state/store", () => ({ useDoc: (select: (document: object) => unknown) => select({ project: {} }) }));
vi.mock("../i18n", () => ({ useT: () => (key: string) => key }));

it("keeps responding to search after a refresh fails", async () => {
  const failure = new Error("refresh failed");
  let scanned = false;
  vi.mocked(invoke).mockImplementation(async (_command, args) => {
    const request = args as { op: { op: string }; query: string };
    if (request.op.op === "refresh") {
      if (scanned) throw failure;
      scanned = true;
    }
    return {
      folders: [],
      scopes: [],
      items: request.query === "missing" ? [] : [{
        path: "/media/sky.mp4", name: "sky.mp4", still: false, favorite: false, offline: false,
      }],
    };
  });
  render(<MediaLibrary />);
  await screen.findByText("sky.mp4");
  fireEvent.click(screen.getByRole("button", { name: "vj.library.refresh" }));
  await waitFor(() => expect(fail).toHaveBeenCalledWith(failure));
  const search = screen.getByRole("searchbox");
  fireEvent.change(search, { target: { value: "missing" } });
  await screen.findByText("vj.library.empty");
  fireEvent.change(search, { target: { value: "sky" } });
  await screen.findByText("sky.mp4");
  expect(fail).toHaveBeenCalledTimes(1);
});

it("lists media after an initial scan fails and shows scanning while linking a dropped folder", async () => {
  const failure = new Error("initial scan failed");
  const empty = { folders: [], scopes: [], items: [] };
  const linked = { ...empty, folders: [{ path: "/media", offline: false }] };
  let finishLink = () => {};
  let view: typeof linked = empty;
  vi.mocked(invoke).mockImplementation(async (_command, args) => {
    const request = args as { op: { op: string } };
    if (request.op.op === "refresh") throw failure;
    if (request.op.op === "link") {
      await new Promise<void>((resolve) => { finishLink = resolve; });
      view = linked;
    }
    return view;
  });

  render(<MediaLibrary />);
  await screen.findByText("vj.library.empty");
  expect(fail).toHaveBeenCalledWith(failure);
  const library = screen.getByRole("region", { name: "vj.library.title" });
  fireEvent(library, new CustomEvent(DROP_LIBRARY_FOLDERS, { detail: ["/media"] }));
  expect(screen.getByRole("status").textContent).toBe("vj.library.scanning");
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("vj_media_library", expect.objectContaining({
    op: { op: "link", paths: ["/media"] },
  })));
  finishLink();
  await screen.findByText("/media");
  expect(screen.getByRole("status").textContent).toBe("");
});
