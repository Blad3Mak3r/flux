// The slices checklist of the generators that draw the Advanced Output's slices (outline, chaser): none chosen means all.

import { useT } from "../i18n";
import { useDoc } from "../state/store";
import type { VideoScreen } from "../video/mapping";

const NO_SCREENS: VideoScreen[] = [];

export function SlicesField({ slices, onChange }: { slices: string[]; onChange: (slices: string[]) => void }) {
  const t = useT();
  const screens = useDoc((doc) => doc.project.output.screens ?? NO_SCREENS);
  const listed = screens.filter((screen) => screen.slices?.length);
  const toggle = (id: string) => onChange(slices.includes(id) ? slices.filter((s) => s !== id) : [...slices, id]);
  if (listed.length === 0) return <p className="vj-empty vj-outline-hint">{t("vj.gen.slicesNone")}</p>;
  return (
    <div className="vj-outline-slices">
      <label className="check-row">
        <input type="checkbox" checked={slices.length === 0} disabled={slices.length === 0} onChange={() => onChange([])} />
        <span>{t("vj.gen.slicesAll")}</span>
      </label>
      {listed.map((screen) => (
        <fieldset key={screen.id}>
          <legend>{screen.name}</legend>
          {screen.slices?.map((slice) => (
            <label key={slice.id} className="check-row">
              <input type="checkbox" checked={slices.includes(slice.id)} onChange={() => toggle(slice.id)} />
              <span>{slice.name}</span>
            </label>
          ))}
        </fieldset>
      ))}
    </div>
  );
}
