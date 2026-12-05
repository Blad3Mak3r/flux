import { invoke } from "@tauri-apps/api/core";
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import type { Translate } from "../i18n/messages";
import type { ProjectState } from "../project/types";
import { fail } from "../state/fail";
import { flushDocumentSync, queueProjectEdit } from "../state/persist";
import { dispatch, useDoc } from "../state/store";
import { say } from "../state/ui";

const extension = "xhapeoutput";

const filter = (t: Translate) => ({ name: t("setup.video.presetFormat"), extensions: [extension] });

export async function exportOutputPreset(t: Translate): Promise<void> {
  const { project } = useDoc.getState();
  try {
    const path = await save({ filters: [filter(t)], defaultPath: `${project.name}.${extension}` });
    if (!path) return;
    await invoke("video_output_preset_export", { project, path });
    say("setup.video.presetExported");
  } catch (error) {
    fail(error);
  }
}

export async function importOutputPreset(t: Translate): Promise<void> {
  const { project: before } = useDoc.getState();
  try {
    const path = await open({ filters: [filter(t)] });
    if (!path || Array.isArray(path)) return;
    if (!await ask(t("setup.video.presetReplace"), {
      title: t("setup.video.presetImport"),
      okLabel: t("setup.video.presetApply"),
      cancelLabel: t("dialog.cancel"),
    })) return;
    await queueProjectEdit(async () => {
      await flushDocumentSync();
      const { project } = useDoc.getState();
      if (project.meta.id !== before.meta.id) return;
      const state = await invoke<ProjectState>("video_output_preset_import", { project, path });
      if (useDoc.getState().project.meta.id !== state.project.meta.id) return;
      dispatch({ type: "apply", ...state });
      say("setup.video.presetImported");
    });
  } catch (error) {
    fail(error);
  }
}
