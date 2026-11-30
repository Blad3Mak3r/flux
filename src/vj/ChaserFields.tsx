// The inspector's controls of a chaser generator: its colour, timing, echoes, pattern and order, and which slices it chases.

import type { ReactNode } from "react";
import { Select } from "../components/Select";
import { useT } from "../i18n";
import type { VjChaserOrder, VjChaserPattern, VjClip, VjGenerator } from "../project/types";
import { ColourField } from "./controls";
import { GeneratorModPanel, GeneratorScrub } from "./Modulation";
import { SlicesField } from "./SlicesField";
import { edit, preview } from "./store";

type Chaser = Extract<VjGenerator, { kind: "chaser" }>;

const PATTERNS: VjChaserPattern[] = ["forward", "backward", "pingPong", "random", "oddEven", "all"];
const ORDERS: VjChaserOrder[] = ["list", "leftToRight", "topToBottom"];

type NumberKey = "beats" | "flash" | "fade" | "echoes";
type NumberProps = { label: string; shown: number; reset: number; unit: string; decimals?: number };

const NUMBERS: Record<NumberKey, NumberProps> = {
  beats: { label: "♩", shown: 1, reset: 1, unit: "", decimals: 2 },
  flash: { label: "⚡", shown: 100, reset: 0.5, unit: "%" },
  fade: { label: "↘", shown: 100, reset: 0, unit: "%" },
  echoes: { label: "≋", shown: 1, reset: 0, unit: "" },
};

export function ChaserFields({ clip, generator, modulation }: { clip: string; generator: Chaser; modulation: VjClip["modulation"] }) {
  const t = useT();
  const g = {
    colour: generator.colour ?? "#ffffff",
    beats: generator.beats ?? 1,
    flash: generator.flash ?? 0.5,
    fade: generator.fade ?? 0,
    echoes: generator.echoes ?? 0,
    pattern: generator.pattern ?? "forward",
    order: generator.order ?? "list",
    slices: generator.slices ?? [],
  };
  const move = (changed: Partial<Chaser>) => preview({ op: "clipGenerator", clip, generator: { ...generator, ...changed } });
  const keep = (changed: Partial<Chaser>) => void edit({ op: "clipGenerator", clip, generator: { ...generator, ...changed } });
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

  return (
    <>
      {row(t("vj.gen.colour"), <ColourField value={g.colour} label={t("vj.gen.colour")} onMove={(colour) => move({ colour })} onSet={(colour) => keep({ colour })} />)}
      {one("beats", t("vj.gen.beats"), t("vj.gen.beatsHint"))}
      {one("flash", t("vj.gen.flash"), t("vj.gen.flashHint"))}
      {one("fade", t("vj.gen.fade"), t("vj.gen.fadeHint"))}
      {one("echoes", t("vj.gen.echoes"), t("vj.gen.echoesHint"))}
      {row(t("vj.gen.pattern"),
        <Select className="vj-select wide" value={g.pattern} aria-label={t("vj.gen.pattern")} onChange={(pattern) => keep({ pattern: pattern as VjChaserPattern })}>
          {PATTERNS.map((o) => <option key={o} value={o}>{t(`vj.gen.pattern.${o}`)}</option>)}
        </Select>)}
      {row(t("vj.gen.order"),
        <Select className="vj-select wide" value={g.order} aria-label={t("vj.gen.order")} onChange={(order) => keep({ order: order as VjChaserOrder })}>
          {ORDERS.map((o) => <option key={o} value={o}>{t(`vj.gen.order.${o}`)}</option>)}
        </Select>)}
      {row(t("vj.gen.slices"), <SlicesField slices={g.slices} onChange={(slices) => keep({ slices })} />)}
    </>
  );
}
