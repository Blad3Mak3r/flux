// The inspector's controls of a media node: which file, camera or text it shows. The backend lists the files and the devices
// and validates the node; one that is missing is a normal state, shown as such, never an error.

import { useEffect, useState } from "react";
import { Select } from "../components/Select";
import { useT } from "../i18n";
import type { VjCaptureDevice } from "../project/types";
import { vjCaptureDevices } from "../vj/api";
import { useFonts } from "../vj/fonts";
import { graphMediaAssets } from "./api";
import type { GraphMediaAsset, GraphNode, GraphNodeMedia } from "./api";

type Text = Extract<GraphNodeMedia, { type: "text" }>;

/** What a new Text node says, and what its box starts with. */
export const DEFAULT_TEXT: Text = { type: "text", text: "Text", font: "Inter", size: 0.12, colour: "#ffffff", align: "center" };
const ALIGNS = ["left", "center", "right"] as const;

export function GraphMediaFields({ node, setMedia }: { node: GraphNode; setMedia: (media: GraphNodeMedia | undefined) => void }) {
  if (node.kind === "media") return <AssetField media={node.media} setMedia={setMedia} />;
  if (node.kind === "liveInput") return <DeviceField media={node.media} setMedia={setMedia} />;
  if (node.kind === "text") return <TextField id={node.id} media={node.media} setMedia={setMedia} />;
  return null;
}

type Fields = { media: GraphNodeMedia | undefined; setMedia: (media: GraphNodeMedia | undefined) => void };

function AssetField({ media, setMedia }: Fields) {
  const t = useT();
  // `null` until the backend has answered, so "not in this project" is not claimed before.
  const [assets, setAssets] = useState<GraphMediaAsset[] | null>(null);
  useEffect(() => {
    let live = true;
    graphMediaAssets().catch(() => [] as GraphMediaAsset[]).then((list) => live && setAssets(list));
    return () => {
      live = false;
    };
  }, []);
  const asset = media?.type === "asset" ? media.asset : "";
  const missing = asset !== "" && assets !== null && !assets.some((item) => item.id === asset);
  return (
    <div className="graph-field graph-field-stacked">
      <span>{t("graph.mediaFile")}</span>
      <Select className="graph-select" value={asset} aria-label={t("graph.mediaFile")}
        onChange={(id) => setMedia(id ? { type: "asset", asset: id } : undefined)}>
        <option value="">{t("graph.mediaNone")}</option>
        {missing && <option value={asset}>{asset}</option>}
        {assets?.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
      </Select>
      {missing && <small role="status">{t("graph.mediaMissing")}</small>}
      {assets?.length === 0 && <small role="status">{t("graph.mediaEmpty")}</small>}
    </div>
  );
}

function DeviceField({ media, setMedia }: Fields) {
  const t = useT();
  const [devices, setDevices] = useState<VjCaptureDevice[] | null>(null);
  useEffect(() => {
    let live = true;
    vjCaptureDevices().catch(() => [] as VjCaptureDevice[]).then((list) => live && setDevices(list));
    return () => {
      live = false;
    };
  }, []);
  const device = media?.type === "live" ? media.device : "";
  const missing = device !== "" && devices !== null && !devices.some((item) => item.name === device);
  return (
    <div className="graph-field graph-field-stacked">
      <span>{t("vj.gen.device")}</span>
      <Select className="graph-select" value={device} aria-label={t("vj.gen.device")}
        onChange={(name) => setMedia(name ? { type: "live", device: name } : undefined)}>
        <option value="">{t("vj.gen.deviceNone")}</option>
        {missing && <option value={device}>{device}</option>}
        {devices?.map((item) => <option key={item.name} value={item.name}>{item.name === "default" ? t("vj.gen.deviceDefault") : item.label}</option>)}
      </Select>
      {missing && <small role="status">{t("graph.deviceMissing")}</small>}
      {devices?.length === 0 && device === "" && <small role="status">{t("vj.gen.deviceEmpty")}</small>}
    </div>
  );
}

function TextField({ id, media, setMedia }: Fields & { id: string }) {
  const t = useT();
  const fonts = useFonts();
  const text = media?.type === "text" ? media : DEFAULT_TEXT;
  const change = (next: Partial<Text>) => setMedia({ ...text, ...next });
  const families = fonts.some((font) => font.name === text.font) ? fonts : [{ name: text.font, styles: [] }, ...fonts];
  return (
    <>
      <label className="graph-field graph-field-stacked">
        <span>{t("vj.gen.text")}</span>
        <textarea key={`${id}:${text.text}`} defaultValue={text.text} rows={3} maxLength={4000}
          onBlur={(event) => { if (event.currentTarget.value !== text.text) change({ text: event.currentTarget.value }); }} />
      </label>
      <label className="graph-field graph-field-stacked">
        <span>{t("vj.gen.font")}</span>
        <Select className="graph-select" value={text.font} onChange={(font) => change({ font })}>
          {families.map((font) => <option key={font.name} value={font.name}>{font.name}</option>)}
        </Select>
      </label>
      <label className="graph-field">
        <span>{t("vj.gen.size")}</span>
        <input type="number" step={0.01} min={0.01} max={2} defaultValue={text.size} key={`${id}:${text.size}`} aria-describedby="graph-text-size-hint"
          onBlur={(event) => {
            const size = event.currentTarget.valueAsNumber;
            if (Number.isFinite(size) && size !== text.size) change({ size });
            else event.currentTarget.value = String(text.size);
          }}
          onKeyDown={(event) => { if (event.key === "Enter") event.currentTarget.blur(); }} />
      </label>
      <small id="graph-text-size-hint">{t("graph.textSizeHint")}</small>
      <label className="graph-field">
        <span>{t("vj.gen.colour")}</span>
        <input type="color" value={text.colour} onChange={(event) => change({ colour: event.currentTarget.value })} />
      </label>
      <label className="graph-field graph-field-stacked">
        <span>{t("vj.gen.align")}</span>
        <Select className="graph-select" value={text.align} onChange={(align) => change({ align: align as Text["align"] })}>
          {ALIGNS.map((align) => <option key={align} value={align}>{t(`vj.gen.align.${align}`)}</option>)}
        </Select>
      </label>
    </>
  );
}
