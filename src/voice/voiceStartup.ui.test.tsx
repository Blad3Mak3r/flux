import { act } from "@testing-library/react";
import * as core from "@tauri-apps/api/core";
import { expect, it, vi } from "vitest";
import type { ProjectMode } from "../project/types";
import { dispatch, useDoc } from "../state/store";
import { useUi } from "../state/ui";
import { resetStores, settle } from "../test/app";
import { answer, calls } from "../test/tauri";
import { bindVoice } from "./store";

it("refreshes voice only after a real project arrives and follows project replacements", async () => {
  resetStores();
  const native = vi.spyOn(core, "isTauri").mockReturnValue(true);
  const placeholder = useDoc.getState().project;
  const checkProject = ({ project }: Record<string, unknown>) => {
    if (project === placeholder) throw { code: "invalidInput" };
    return [];
  };
  answer("operator_views", checkProject);
  answer("voice_jobs", checkProject);
  const stop = bindVoice();
  try {
    await settle();
    expect(calls("operator_views")).toEqual([]);
    expect(calls("voice_jobs")).toEqual([]);

    const load = (mode: ProjectMode) => {
      const project = { ...placeholder, mode, meta: { ...placeholder.meta, id: `${mode}-show` } };
      act(() => dispatch({ type: "load", project, path: null, active: project.timelines[0].id }));
      return { project };
    };
    const vj = load("vj");
    const cue = load("timeline");
    await settle();
    expect(calls("operator_views")).toEqual([vj, cue]);
    expect(calls("voice_jobs")).toEqual([vj, cue]);
    expect(useUi.getState().errors).toEqual([]);

    answer("operator_views", () => { throw { code: "invalidInput" }; });
    load("timeline");
    await settle();
    expect(useUi.getState().errors).toHaveLength(1);
  } finally {
    stop();
    native.mockRestore();
  }
});
