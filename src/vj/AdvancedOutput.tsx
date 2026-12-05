// The Advanced Output of a VJ show, as on a media server: the screens with their slices and masks on
// the left, the composition (Input selection) or one screen (Output transformation) in the middle,
// and what is selected on the right. The backend keeps the mapping and every number in bounds; this
// shows the live composition and a drag until it is let go.

import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { I18nProvider, useT } from "../i18n";
import { TextField } from "../components/fields";
import { EyeIcon, EyeOffIcon, MaskIcon, PlusIcon, ScreenIcon, SliceIcon } from "../components/icons";
import { useDoc } from "../state/store";
import { ErrorDialog } from "../components/ErrorDialog";
import { MenuHost } from "../components/Menu";
import { hasNativeWindow, WindowControls } from "../components/WindowControls";
import { fail } from "../state/fail";
import symbol from "../assets/xhape-symbol.svg";
import { followAdvancedOutput, outputHistory } from "../video/outputWindow";
import { DEFAULT_SIZE } from "../setup/MappingEditor";
import { MaskFields, SliceFields } from "../setup/SliceFields";
import { OFF, ScreenPlacement, screenNote, useOutputStatus } from "../setup/VideoPage";
import { MAIN_SCREEN, compositionSet, maskEdit, mappingEdit, screenEdit, showTestPattern, useComposition } from "../video/mapping";
import { ScreenSwitch } from "../video/ScreenSwitch";
import type { Mask, Size, Slice, VideoScreen } from "../video/mapping";
import { TestCardFields } from "./TestCardFields";
import { shortcutOf } from "./shortcuts";
import { useLivePicture } from "./OutputPreview";
import { Stages } from "./OutputStages";
import { OutputTools, readOutputTools, saveOutputTools } from "./OutputTools";
import type { OutputToolsSettings, TransformMode } from "./OutputTools";
import { NO_SELECTION, pickSurface, sameSurface } from "./outputSelection";
import type { OutputSelection, Stage, Surface } from "./outputSelection";
import "./vj.css";

const NO_SCREENS: VideoScreen[] = [];

const NO_SLICES: Slice[] = [];

const NO_MASKS: Mask[] = [];

function AdvancedOutput() {
  const t = useT();
  const native = hasNativeWindow();
  const [ready, setReady] = useState(false);
  useEffect(() => followAdvancedOutput(() => setReady(true)), []);
  return (
    <main className="vj-ao" aria-labelledby="vj-ao-title">
      <header className="menubar vj-ao-titlebar" data-tauri-drag-region>
        <div className="menubar-start" data-tauri-drag-region>
          <img src={symbol} alt="" draggable={false} data-tauri-drag-region />
          <h1 id="vj-ao-title" data-tauri-drag-region>{t("vj.ao.title")}</h1>
        </div>
        <div className="menubar-end" data-tauri-drag-region>
          {native && <WindowControls />}
        </div>
      </header>
      {ready ? <OutputEditor /> : <p className="vj-empty">{t("setup.video.loading")}</p>}
      <MenuHost />
      <ErrorDialog />
    </main>
  );
}

function OutputEditor() {
  const t = useT();
  const status = useOutputStatus();
  const screens = useDoc((doc) => doc.project.output.screens ?? NO_SCREENS);
  const composition = useComposition();
  const [stage, setStage] = useState<Stage>("input");
  const [screenId, setScreenId] = useState(MAIN_SCREEN);
  const [picked, setSelection] = useState<OutputSelection>(NO_SELECTION);
  const [settings, setSettings] = useState(readOutputTools);
  const [mode, setMode] = useState<TransformMode>("move");
  const [pattern, setPattern] = useState(false);

  const listed = status?.screens ?? [];
  const current = listed.find((s) => s.id === screenId) ?? listed[0];
  const live = useLivePicture(current?.id ?? MAIN_SCREEN);
  const screen = screens.find((s) => s.id === current?.id);
  const slices = screen?.slices ?? NO_SLICES;
  const masks = screen?.masks ?? NO_MASKS;
  const surfaces = picked.surfaces.filter(({ kind, id }) =>
    kind === "slice" ? slices.some((slice) => slice.id === id) : stage === "output" && masks.some((mask) => mask.id === id));
  const item = surfaces.length === 1 ? surfaces[0] : undefined;
  const slice = item?.kind === "slice" ? slices.find((s) => s.id === item.id) : undefined;
  const mask = item?.kind === "mask" ? masks.find((m) => m.id === item.id) : undefined;
  const points = picked.points.filter((index) => index < (mask?.points.length ?? slice?.corners.length ?? 0));
  const selection = { surfaces, points };
  const point = selection.points[selection.points.length - 1] ?? 0;
  const chosen = current?.chosen ?? OFF;
  const display: Size = status?.displays.find((d) => d.id === chosen) ?? DEFAULT_SIZE;
  const picture: Size = { width: composition.width, height: composition.height };

  const select = (screen: string, surface?: Surface, extend = false) => {
    setScreenId(screen);
    setSelection(surface ? pickSurface(current?.id === screen ? selection : NO_SELECTION, surface, extend) : NO_SELECTION);
    if (surface?.kind === "mask") setStage("output");
  };
  const selectStage = (next: Stage) => {
    setStage(next);
    if (next === "input" && mode === "rotate") setMode("move");
    setSelection({ surfaces: next === "input" ? surfaces.filter(({ kind }) => kind === "slice") : surfaces, points: [] });
  };
  const changeSettings = (next: OutputToolsSettings) => {
    setSettings(next);
    saveOutputTools(next);
  };
  /** The last slice or mask of `screen` once an add has landed, selected. */
  const selectAdded = (screen: string, kind: "slice" | "mask") => {
    const found = useDoc.getState().project.output.screens?.find((s) => s.id === screen);
    const list = kind === "slice" ? found?.slices : found?.masks;
    const added = list?.[list.length - 1];
    if (added) select(screen, { kind, id: added.id });
  };

  return (
    <div className="vj-ao-editor"
      onKeyDown={(event) => {
        const target = event.target;
        if (target instanceof HTMLElement && (target.isContentEditable || target.matches("input, select, textarea"))) return;
        const action = shortcutOf(event.nativeEvent);
        if (action !== "undo" && action !== "redo") return;
        event.preventDefault();
        setSelection({ surfaces, points: [] });
        void outputHistory(action).catch(fail);
      }}>
      <header className="vj-ao-head">
        <div className="vj-segs" role="tablist" aria-label={t("vj.ao.stage")}>
          {(["input", "output"] as const).map((id) => (
            <button key={id} type="button" role="tab" aria-selected={stage === id} className={stage === id ? "on" : undefined} onClick={() => selectStage(id)}>
              {t(id === "input" ? "vj.ao.input" : "vj.ao.output")}
            </button>
          ))}
        </div>
        <div className="vj-ao-comp">
          <span>{t("setup.video.composition")}</span>
          <TextField
            label={t("setup.video.field.width")}
            inputMode="numeric"
            monospace
            value={String(composition.width)}
            onCommit={(width) => void compositionSet(width, String(composition.height))}
          />
          <span aria-hidden="true">×</span>
          <TextField
            label={t("setup.video.field.height")}
            inputMode="numeric"
            monospace
            value={String(composition.height)}
            onCommit={(height) => void compositionSet(String(composition.width), height)}
          />
        </div>
        <button
          type="button"
          className="button"
          aria-pressed={pattern}
          title={t("vj.ao.patternNote")}
          onClick={() => {
            setPattern(!pattern);
            void showTestPattern(!pattern);
          }}
        >
          {t("setup.video.pattern")}
        </button>
      </header>
      <div className="vj-ao-body">
        <nav className="vj-ao-tree" aria-label={t("setup.video.screens")}>
          <header className="vj-ao-ph">
            <h3>{t("setup.video.screens")}</h3>
            <button
              type="button"
              className="vj-tb"
              onClick={() =>
                void screenEdit({ op: "add" }).then(() => {
                  const list = useDoc.getState().project.output.screens ?? [];
                  const added = list[list.length - 1];
                  if (added) select(added.id);
                })
              }
            >
              <PlusIcon />
              {t("vj.ao.screen")}
            </button>
          </header>
          {!status && <p className="vj-empty">{t("setup.video.loading")}</p>}
          <ul className="vj-ao-screens">
            {listed.map((s) => {
              const own = screens.find((x) => x.id === s.id);
              const on = s.id === current?.id;
              return (
                <li key={s.id} data-off={own?.enabled === false}>
                  <div className="vj-ao-item">
                    <ScreenSwitch id={s.id} />
                    <button
                      type="button"
                      className="vj-ao-row vj-ao-screen"
                      aria-current={on && surfaces.length === 0 ? "true" : undefined}
                      data-open={s.open}
                      onClick={() => select(s.id)}
                    >
                      <ScreenIcon />
                      <span className="vj-ao-name">{s.name}</span>
                      <span className="screen-dot" title={screenNote(t, s)} />
                    </button>
                  </div>
                  <ul>
                    {(own?.slices ?? NO_SLICES).map((x) => (
                      <TreeRow
                        key={x.id}
                        icon={<SliceIcon />}
                        name={x.name}
                        hidden={x.hidden ?? false}
                        selected={on && surfaces.some((surface) => sameSurface(surface, { kind: "slice", id: x.id }))}
                        onSelect={(extend) => select(s.id, { kind: "slice", id: x.id }, extend)}
                        onHide={() => void mappingEdit(s.id, { op: "setHidden", id: x.id, hidden: !x.hidden })}
                      />
                    ))}
                    {(own?.masks ?? NO_MASKS).map((x) => (
                      <TreeRow
                        key={x.id}
                        icon={<MaskIcon />}
                        name={x.name}
                        hidden={x.hidden ?? false}
                        selected={on && surfaces.some((surface) => sameSurface(surface, { kind: "mask", id: x.id }))}
                        onSelect={(extend) => select(s.id, { kind: "mask", id: x.id }, extend)}
                        onHide={() => void maskEdit(s.id, { op: "setHidden", id: x.id, hidden: !x.hidden })}
                      />
                    ))}
                  </ul>
                  {on && (
                    <div className="vj-ao-adds">
                      <button type="button" className="vj-tb" onClick={() => void mappingEdit(s.id, { op: "add" }).then(() => selectAdded(s.id, "slice"))}>
                        <PlusIcon />
                        {t("vj.ao.slice")}
                      </button>
                      <button type="button" className="vj-tb" onClick={() => void maskEdit(s.id, { op: "add" }).then(() => selectAdded(s.id, "mask"))}>
                        <PlusIcon />
                        {t("vj.ao.mask")}
                      </button>
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        </nav>
        <section className="vj-ao-stage" aria-label={t(stage === "input" ? "vj.ao.input" : "vj.ao.output")}>
          <OutputTools stage={stage} settings={settings} mode={mode} onSettings={changeSettings} onMode={setMode} />
          {current && (
            <Stages
              key={`${current.id}-${stage}`}
              stage={stage}
              screen={screen ?? { id: current.id, name: current.name }}
              size={stage === "input" ? picture : display}
              live={live}
              selection={selection}
              settings={settings}
              mode={mode}
              onSelection={setSelection}
            />
          )}
          <p className="vj-ao-hint">
            {stage === "input"
              ? t(slices.length ? "vj.ao.inputHint" : "vj.ao.noSlices")
              : t("vj.ao.outputHint", { width: display.width, height: display.height })}
            {(stage === "output" || slices.length > 0) && <span>{t("vj.ao.selectHint")}</span>}
          </p>
        </section>
        <aside className="vj-ao-props" aria-label={t("vj.ao.properties")}>
          {current && slice && (
            <>
              <SliceFields screenId={current.id} slice={slice} picture={picture} display={display} />
              <TestCardFields screenId={current.id} slice={slice} index={Math.max(0, slices.filter((s) => !s.hidden).findIndex((s) => s.id === slice.id))} />
            </>
          )}
          {current && mask && (
            <MaskFields screenId={current.id} mask={mask} point={point}
              setPoint={(index) => setSelection({ surfaces, points: [index] })} onRemoved={() => setSelection(NO_SELECTION)} />
          )}
          {surfaces.length > 1 && <p role="status" className="field-note">{t("vj.ao.selectionCount", { count: surfaces.length })}</p>}
          {current && surfaces.length === 0 && (
            <div className="mapping-slice">
              <TextField label={t("setup.video.screenName")} value={current.name} onCommit={(name) => void screenEdit({ op: "rename", id: current.id, name })} />
              <div className="field">
                <label htmlFor="screen-output">{t("vj.ao.screenOutput")}</label>
                <ScreenSwitch id={current.id} switchId="screen-output" />
              </div>
              <ScreenPlacement current={current} displays={status?.displays ?? []} />
              <dl className="vj-meta">
                <div>
                  <dt>{t("vj.ao.slices")}</dt>
                  <dd className="vj-num">{slices.length}</dd>
                </div>
                <div>
                  <dt>{t("vj.ao.masks")}</dt>
                  <dd className="vj-num">{masks.length}</dd>
                </div>
              </dl>
              {status?.decoding && (
                <p className="field-note">
                  {status.decoding === "cpu" ? t("setup.video.decodingCpu") : t("setup.video.decodingGpu", { device: status.decoding })}
                </p>
              )}
              {current.id !== MAIN_SCREEN && (
                <div className="button-row">
                  <button
                    type="button"
                    className="button danger"
                    onClick={() => {
                      select(MAIN_SCREEN);
                      void screenEdit({ op: "remove", id: current.id });
                    }}
                  >
                    {t("setup.video.removeScreen")}
                  </button>
                </div>
              )}
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}

function TreeRow({
  icon,
  name,
  hidden,
  selected,
  onSelect,
  onHide,
}: {
  icon: ReactNode;
  name: string;
  hidden: boolean;
  selected: boolean;
  onSelect: (extend: boolean) => void;
  onHide: () => void;
}) {
  const t = useT();
  return (
    <li className="vj-ao-item" data-hidden={hidden}>
      <button type="button" className="vj-ao-row" aria-pressed={selected} onClick={(event) => onSelect(event.shiftKey)}>
        {icon}
        <span className="vj-ao-name">{name}</span>
      </button>
      <button
        type="button"
        className="vj-ao-eye"
        aria-pressed={!hidden}
        aria-label={t(hidden ? "vj.ao.show" : "setup.video.hide")}
        title={t(hidden ? "vj.ao.show" : "setup.video.hide")}
        onClick={onHide}
      >
        {hidden ? <EyeOffIcon /> : <EyeIcon />}
      </button>
    </li>
  );
}

export default function AdvancedOutputWindow() {
  return <I18nProvider><AdvancedOutput /></I18nProvider>;
}
