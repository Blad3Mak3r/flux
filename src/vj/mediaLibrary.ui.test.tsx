import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, it, vi } from "vitest";
import { fail } from "../state/fail";
import { MediaLibrary } from "./MediaLibrary";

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
