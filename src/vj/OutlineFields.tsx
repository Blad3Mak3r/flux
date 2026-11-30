// The inspector's controls of an outline generator: its colour, line, snake and position, and which slices it draws.

import type { ReactNode } from "react";
import { useT } from "../i18n";
import type { VjClip, VjGenerator, VjOutlinePosition } from "../project/types";
import { useDoc } from "../state/store";
import type { VideoScreen } from "../video/mapping";
import { ColourField, Segments } from "./controls";
import { GeneratorModPanel, GeneratorScrub } from "./Modulation";
import { edit, preview } from "./store";

type Outline = Extract<VjGenerator, { kind: "outline" }>;

const POSITIONS: VjOutlinePosition[] = ["inside", "center", "outside"];
const NO_SCREENS: VideoScreen[] = [];

type NumberKey = "lineWidth" | "radius" | "fill" | "length" | "offset";
type NumberProps = { label: string; shown: number; reset: number; unit: string };

const NUMBERS: Record<NumberKey, NumberProps> = {
  lineWidth: { label: "▭", shown: 1, reset: 4, unit: "px" },
  radius: { label: "◜", shown: 1, reset: 0, unit: "px" },
  fill: { label: "■", shown: 100, reset: 0, unit: "%" },
  length: { label: "↔", shown: 100, reset: 1, unit: "%" },
  offset: { label: "↻", shown: 100, reset: 0, unit: "%" },
};

export function OutlineFields({ clip, generator, modulation }: { clip: string; generator: Outline; modulation: VjClip["modulation"] }) {
  const t = useT();
  const screens = useDoc((doc) => doc.project.output.screens ?? NO_SCREENS);
  const g = {
    colour: generator.colour ?? "#ffffff",
    lineWidth: generator.lineWidth ?? 4,
    radius: generator.radius ?? 0,
    fill: generator.fill ?? 0,
    length: generator.length ?? 1,
    offset: generator.offset ?? 0,
    position: generator.position ?? "inside",
    slices: generator.slices ?? [],
  };
  const move = (changed: Partial<Outline>) => preview({ op: "clipGenerator", clip, generator: { ...generator, ...changed } });
  const keep = (changed: Partial<Outline>) => void edit({ op: "clipGenerator", clip, generator: { ...generator, ...changed } });
  const row = (name: string, control: ReactNode, hint?: string) => (
    <div className="vj-f" title={hint}><span>{name}</span>{control}</div>
  );
  const one = (key: NumberKey, name: string, hint?: string) => (
    <>
      {row(name,
        <div className="vj-scrubs one">
          <GeneratorScrub {...NUMBERS[key]} name={name} clip={clip} modulation={modulation} field={key} value={g[key]}
            onMove={(v) => move({ [key]: v })} onSet={(v) => keep({ [key]: v })} />
        </div>, hint)}
      <GeneratorModPanel clip={clip} modulation={modulation} field={key} shown={NUMBERS[key].shown} unit={NUMBERS[key].unit} />
    </>
  );
  const toggle = (id: string) => keep({ slices: g.slices.includes(id) ? g.slices.filter((s) => s !== id) : [...g.slices, id] });
  const listed = screens.filter((screen) => screen.slices?.length);

  return (
    <>
      {row(t("vj.gen.colour"), <ColourField value={g.colour} label={t("vj.gen.colour")} onMove={(colour) => move({ colour })} onSet={(colour) => keep({ colour })} />)}
      {one("lineWidth", t("vj.gen.lineWidth"))}
      {one("radius", t("vj.gen.radius"))}
      {one("fill", t("vj.gen.fill"))}
      {one("length", t("vj.gen.length"), t("vj.gen.lengthHint"))}
      {one("offset", t("vj.gen.offset"), t("vj.gen.offsetHint"))}
      {row(t("vj.gen.position"), <Segments options={POSITIONS} value={g.position} label={(o) => t(`vj.gen.position.${o}`)} onPick={(position) => keep({ position })} />)}
      {row(t("vj.gen.slices"),
        listed.length === 0 ? (
          <p className="vj-empty vj-outline-hint">{t("vj.gen.slicesNone")}</p>
        ) : (
          <div className="vj-outline-slices">
            <label className="check-row">
              <input type="checkbox" checked={g.slices.length === 0} disabled={g.slices.length === 0} onChange={() => keep({ slices: [] })} />
              <span>{t("vj.gen.slicesAll")}</span>
            </label>
            {listed.map((screen) => (
              <fieldset key={screen.id}>
                <legend>{screen.name}</legend>
                {screen.slices?.map((slice) => (
                  <label key={slice.id} className="check-row">
                    <input type="checkbox" checked={g.slices.includes(slice.id)} onChange={() => toggle(slice.id)} />
                    <span>{slice.name}</span>
                  </label>
                ))}
              </fieldset>
            ))}
          </div>
        ))}
    </>
  );
}
