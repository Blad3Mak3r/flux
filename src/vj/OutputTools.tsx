import type { FormEvent } from "react";
import { useT } from "../i18n";
import type { MappingTransform } from "../video/mapping";
import type { Stage } from "./outputSelection";

export type TransformMode = MappingTransform["gesture"]["kind"];

export interface OutputToolsSettings {
  grid: boolean;
  snap: boolean;
  guides: boolean;
  gridWidth: number;
  gridHeight: number;
  snapDistance: number;
}

const KEY = "xhape.vj.output-tools.v1";
const DEFAULTS: OutputToolsSettings = { grid: false, snap: false, guides: true, gridWidth: 100, gridHeight: 100, snapDistance: 8 };
const LIMITS = { gridWidth: 16384, gridHeight: 16384, snapDistance: 64 } as const;
type NumberSetting = keyof typeof LIMITS;
const inRange = (value: unknown, key: NumberSetting): value is number =>
  typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= LIMITS[key];

export function readOutputTools(): OutputToolsSettings {
  try {
    const saved: Partial<OutputToolsSettings> | null = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return {
      grid: saved?.grid === true,
      snap: saved?.snap === true,
      guides: saved?.guides !== false,
      gridWidth: inRange(saved?.gridWidth, "gridWidth") ? saved.gridWidth : DEFAULTS.gridWidth,
      gridHeight: inRange(saved?.gridHeight, "gridHeight") ? saved.gridHeight : DEFAULTS.gridHeight,
      snapDistance: inRange(saved?.snapDistance, "snapDistance") ? saved.snapDistance : DEFAULTS.snapDistance,
    };
  } catch {
    return DEFAULTS;
  }
}

export function saveOutputTools(settings: OutputToolsSettings) {
  try {
    localStorage.setItem(KEY, JSON.stringify(settings));
  } catch {
    // The active window still keeps its settings when storage is unavailable.
  }
}

export function OutputTools({ stage, settings, mode, onSettings, onMode }: {
  stage: Stage;
  settings: OutputToolsSettings;
  mode: TransformMode;
  onSettings: (settings: OutputToolsSettings) => void;
  onMode: (mode: TransformMode) => void;
}) {
  const t = useT();
  const onNumber = (event: FormEvent<HTMLInputElement>, key: NumberSetting) => {
    const input = event.currentTarget;
    if (inRange(input.valueAsNumber, key)) onSettings({ ...settings, [key]: input.valueAsNumber });
    else input.value = String(settings[key]);
  };

  return (
    <div className="vj-ao-tools">
      <div className="vj-segs" role="group" aria-label={t("vj.ao.selection")}>
        {(["move", "scale", "rotate"] as const).map((tool) => (
          <button className={tool === mode ? "on" : undefined} type="button" key={tool}
            aria-pressed={tool === mode} disabled={tool === "rotate" && stage === "input"} onClick={() => onMode(tool)}>
            {t(`vj.ao.${tool}`)}
          </button>
        ))}
      </div>
      <div className="vj-ao-grid-tools">
        {(["grid", "snap", "guides"] as const).map((key) => (
          <button type="button" className={`vj-tb${settings[key] ? " on" : ""}`} key={key}
            aria-pressed={settings[key]} onClick={() => onSettings({ ...settings, [key]: !settings[key] })}>
            {t(`vj.ao.${key}`)}
          </button>
        ))}
        {(["gridWidth", "gridHeight", "snapDistance"] as const).map((key, index) => (
          <label key={key} title={t(`vj.ao.${key}`)}>
            <span aria-hidden="true">{index === 0 ? "X" : index === 1 ? "Y" : t("vj.ao.snapDistance")}</span>
            <input type="number" className="vj-input vj-num" aria-label={t(`vj.ao.${key}`)} min={1} max={LIMITS[key]}
              defaultValue={settings[key]} onBlur={(event) => onNumber(event, key)} onKeyDown={(event) => {
                if (event.key === "Enter") event.currentTarget.blur();
                if (event.key === "Escape") {
                  event.stopPropagation();
                  event.preventDefault();
                  event.currentTarget.value = String(settings[key]);
                  event.currentTarget.blur();
                }
              }} />
          </label>
        ))}
      </div>
    </div>
  );
}
