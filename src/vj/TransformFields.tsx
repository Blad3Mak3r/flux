import { useT } from "../i18n";
import type { VjClip, VjLayer } from "../project/types";
import type { CropEdge, TransformField, VjModulationCatalog, VjOp } from "./api";
import { Scrub } from "./controls";
import { fieldRange, ModPanel, ModScrub } from "./Modulation";
import { edit, preview } from "./store";

type Props = { clip: VjClip; catalog?: VjModulationCatalog; layer?: never }
  | { layer: VjLayer; clip?: never; catalog?: never };

const CROP_EDGES = ["left", "top", "right", "bottom"] as const;

export function TransformFields({ clip, layer, catalog }: Props) {
  const t = useT();
  const transform = layer?.transform ?? clip;
  const scrub = (makeOp: (value: number) => VjOp, name: string, label: string, value: number, reset: number, degrees = false) => ({
    name, label, value, reset,
    shown: degrees ? 1 : 100,
    unit: degrees ? "°" : "%",
    onMove: (next: number) => preview(makeOp(next)),
    onSet: (next: number) => void edit(makeOp(next)),
    onCancel: () => preview(makeOp(value)),
  });
  const field = (key: TransformField, name: string, label: string, value: number | undefined, reset = 0) => {
    const makeOp = (value: number): VjOp => clip
      ? { op: "clipTransform", clip: clip.id, field: key, value }
      : { op: "layerTransform", layer: layer.id, field: key, value };
    const props = scrub(makeOp, name, label, value ?? reset, reset, key === "rotation");
    const range = fieldRange(catalog, "clip", key);
    return clip && range
      ? <ModScrub {...props} target={{ clip: clip.id, field: key }} modulation={clip.modulation?.[key]} range={range} />
      : <Scrub {...props} />;
  };
  const panel = (key: TransformField) => {
    const range = fieldRange(catalog, "clip", key);
    return clip && range && <ModPanel key={key} target={{ clip: clip.id, field: key }} modulation={clip.modulation?.[key]} range={range} />;
  };
  const crop = (id: string, edge: CropEdge, index: number) => (
    <Scrub key={edge} {...scrub(
      (value) => ({ op: "clipCrop", clip: id, edge, value }),
      t(`vj.transform.${edge}`), t(`vj.transform.${edge}Short`), clip?.crop?.[index] ?? 0, 0,
    )} />
  );
  return (
    <>
      <div className="vj-f"><span>{t("vj.clip.scale")}</span>
        <div className="vj-scrubs one">{field("scale", t("vj.clip.scale"), "%", transform?.scale, 1)}</div>
      </div>
      {panel("scale")}
      <div className="vj-f"><span>{t("vj.transform.axisScale")}</span>
        <div className="vj-scrubs">
          {field("scaleX", t("vj.transform.scaleX"), "X", transform?.scaleX, 1)}
          {field("scaleY", t("vj.transform.scaleY"), "Y", transform?.scaleY, 1)}
        </div>
      </div>
      <div className="vj-f"><span>{t("vj.clip.position")}</span>
        <div className="vj-scrubs">
          {field("positionX", t("vj.clip.x"), "X", transform?.position?.[0])}
          {field("positionY", t("vj.clip.y"), "Y", transform?.position?.[1])}
        </div>
      </div>
      {panel("positionX")}
      {panel("positionY")}
      <div className="vj-f"><span>{t("vj.transform.rotation")}</span>
        <div className="vj-scrubs one">{field("rotation", t("vj.transform.rotation"), "°", transform?.rotation)}</div>
      </div>
      <div className="vj-f"><span>{t("vj.transform.anchor")}</span>
        <div className="vj-scrubs">
          {field("anchorX", t("vj.transform.anchorX"), "X", transform?.anchor?.[0])}
          {field("anchorY", t("vj.transform.anchorY"), "Y", transform?.anchor?.[1])}
        </div>
      </div>
      {clip && <div className="vj-f"><span>{t("vj.transform.crop")}</span>
        <div className="vj-scrubs">{CROP_EDGES.map((edge, index) => crop(clip.id, edge, index))}</div>
      </div>}
    </>
  );
}
