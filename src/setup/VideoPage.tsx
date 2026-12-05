import { fail } from "../state/fail";
import { useEffect, useState } from "react";
import { useT } from "../i18n";
import type { Translate } from "../i18n/messages";
import { SelectField, TextField } from "../components/fields";
import { useDoc } from "../state/store";
import { ScreenSwitch } from "../video/ScreenSwitch";
import { MAIN_SCREEN, compositionSet, screenEdit, useComposition } from "../video/mapping";
import { exportOutputPreset, importOutputPreset } from "../video/outputPreset";
import { MappingEditor } from "./MappingEditor";
import { watch } from "../watch";

// Mirrors src-tauri/src/video_output.rs.
export interface Display {
  id: string;
  width: number;
  height: number;
  main: boolean;
}
export interface ScreenStatus {
  id: string;
  name: string;
  chosen: string | null;
  fullscreen: boolean | null;
  open: boolean;
  missing: boolean;
  error: string | null;
}
export interface VideoOutputStatus {
  displays: Display[];
  /** The main screen first. */
  screens: ScreenStatus[];
  /** `cpu`, or the GPU decoder's name; absent with no clip open. */
  decoding: string | null;
}

export const OFF = "";
/** The displays and the screens on them, followed while shown. */
export function useOutputStatus() {
  const [status, setStatus] = useState<VideoOutputStatus | null>(null);
  // Subscribe again for an immediate snapshot when a screen is added, renamed or removed.
  const screens = useDoc((doc) => doc.project.output.screens);
  useEffect(
    () => watch<VideoOutputStatus>("video_output_status_watch", setStatus, "onState", { onError: fail }),
    [screens],
  );
  return status;
}

/** How a display is named in its select. */
function displayLabel(t: Translate, display: Display, index: number): string {
  const name = t("setup.video.choice", { n: index + 1, width: display.width, height: display.height });
  return display.main ? t("setup.video.thisScreen", { name }) : name;
}

/** Display assignment and window mode for a screen, in either editor. */
export function ScreenPlacement({ current, displays }: { current: ScreenStatus; displays: Display[] }) {
  const t = useT();
  const chosen = current.chosen ?? OFF;
  const mode = current.fullscreen === null ? "auto" : current.fullscreen ? "fullscreen" : "windowed";
  return (
    <>
      <SelectField
        label={t("setup.video.display")}
        value={chosen}
        onChange={(id) => void screenEdit({ op: "display", id: current.id, display: id === OFF ? null : id })}
      >
        <option value={OFF}>{t("setup.video.off")}</option>
        {displays.map((display, index) => (
          <option key={display.id} value={display.id}>{displayLabel(t, display, index)}</option>
        ))}
        {current.missing && <option value={chosen}>{t("setup.video.disconnected", { display: chosen })}</option>}
      </SelectField>
      <SelectField
        label={t("setup.video.windowMode")}
        value={mode}
        hint={mode === "auto" ? t("setup.video.mainNote") : undefined}
        onChange={(mode) => void screenEdit({ op: "fullscreen", id: current.id, fullscreen: mode === "auto" ? null : mode === "fullscreen" })}
      >
        <option value="auto">{t("setup.video.automatic")}</option>
        <option value="fullscreen">{t("setup.video.fullscreen")}</option>
        <option value="windowed">{t("vj.menu.windowed")}</option>
      </SelectField>
      <p className="field-note" role="status">{screenNote(t, current)}</p>
    </>
  );
}

/** What a screen's window is doing, as a sentence. */
export function screenNote(t: Translate, screen: ScreenStatus): string {
  if (screen.error) return t("setup.video.error", { error: screen.error });
  if (screen.missing) return t("setup.video.missing");
  if (screen.open) return t("setup.video.open");
  return screen.chosen ? t("setup.video.closed") : t("setup.video.offNote");
}

/**
 * The screens of the video output, each on a display of its own with its own slices. The backend
 * opens, places and draws their windows.
 */
export function VideoPage() {
  const t = useT();
  const status = useOutputStatus();
  const [selected, setSelected] = useState(MAIN_SCREEN);
  const composition = useComposition();

  if (!status) return <p className="empty-note">{t("setup.video.loading")}</p>;

  const current =
    status.screens.find((s) => s.id === selected) ?? status.screens[0];
  if (!current) return null;
  const chosen = current.chosen ?? OFF;
  const screen =
    status.displays.find((display) => display.id === chosen) ?? null;

  return (
    <>
      <div className="setup-fields">
        <p className="setup-intro">{t("setup.video.intro")}</p>
        <div className="button-row">
          <button type="button" className="button" onClick={() => void importOutputPreset(t)}>
            {t("setup.video.presetImport")}
          </button>
          <button type="button" className="button" onClick={() => void exportOutputPreset(t)}>
            {t("setup.video.presetExport")}
          </button>
        </div>
        <h4 id="composition-title">{t("setup.video.composition")}</h4>
        <fieldset className="mapping-values" aria-labelledby="composition-title">
          <TextField
            label={t("setup.video.field.width")}
            inputMode="numeric"
            monospace
            value={String(composition.width)}
            onCommit={(width) => void compositionSet(width, String(composition.height))}
          />
          <TextField
            label={t("setup.video.field.height")}
            inputMode="numeric"
            monospace
            value={String(composition.height)}
            onCommit={(height) => void compositionSet(String(composition.width), height)}
          />
        </fieldset>
        <p className="field-note">
          {t(composition.set ? "setup.video.compositionSet" : "setup.video.compositionAuto")}
        </p>
        {composition.set && (
          <div className="button-row">
            <button type="button" className="button" onClick={() => void compositionSet("", "")}>
              {t("setup.video.compositionReset")}
            </button>
          </div>
        )}
        <div
          className="screen-tabs"
          role="group"
          aria-label={t("setup.video.screens")}
        >
          {status.screens.map((s) => (
            <button
              key={s.id}
              type="button"
              className="screen-tab"
              aria-pressed={s.id === current.id}
              data-open={s.open}
              onClick={() => setSelected(s.id)}
            >
              <span className="screen-dot" aria-hidden="true" />
              {s.name}
            </button>
          ))}
          <button
            type="button"
            className="button"
            onClick={() =>
              void screenEdit({ op: "add" }).then(() => {
                // The new screen is the last one: it is shown at once.
                const list = useDoc.getState().project.output.screens ?? [];
                const added = list[list.length - 1];
                if (added) setSelected(added.id);
              })
            }
          >
            {t("setup.video.addScreen")}
          </button>
        </div>
        <TextField
          label={t("setup.video.screenName")}
          value={current.name}
          onCommit={(name) =>
            void screenEdit({ op: "rename", id: current.id, name })
          }
        />
        <div className="field">
          <label htmlFor="screen-output">{t("vj.ao.screenOutput")}</label>
          <ScreenSwitch id={current.id} switchId="screen-output" />
        </div>
        <ScreenPlacement current={current} displays={status.displays} />
        {status.decoding && (
          <p className="field-note">
            {status.decoding === "cpu"
              ? t("setup.video.decodingCpu")
              : t("setup.video.decodingGpu", { device: status.decoding })}
          </p>
        )}
        {current.id !== MAIN_SCREEN && (
          <div className="button-row">
            <button
              type="button"
              className="button danger"
              onClick={() => {
                setSelected(MAIN_SCREEN);
                void screenEdit({ op: "remove", id: current.id });
              }}
            >
              {t("setup.video.removeScreen")}
            </button>
          </div>
        )}
      </div>
      <MappingEditor screenId={current.id} screen={screen} />
    </>
  );
}
