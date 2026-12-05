import { useEffect, useRef, useState } from "react";
import { useT } from "../i18n";
import { Select } from "../components/Select";
import { picture } from "../vj/picture";
import { graphPreview, type GraphPatch } from "./api";

type PreviewStatus = "loading" | "ready" | "noInput" | "error";
const FRAME_EVERY = 1000 / 30;

/** The preview of the draft; whether it plays and what it draws on are the editor's, as the node thumbnails follow them too. */
export function GraphPreview({ patch, playing, setPlaying, showInput, setShowInput }: {
  patch: GraphPatch;
  playing: boolean;
  setPlaying: (playing: boolean) => void;
  showInput: boolean;
  setShowInput: (showInput: boolean) => void;
}) {
  const t = useT();
  const [status, setStatus] = useState<PreviewStatus>("loading");
  const [error, setError] = useState("");
  const canvas = useRef<HTMLCanvasElement>(null);
  const draft = useRef(patch);
  const pending = useRef(false);

  useEffect(() => {
    draft.current = patch;
  }, [patch]);

  useEffect(() => {
    if (!playing) return;
    let active = true;
    let timer: number | undefined;
    let failed: GraphPatch | null = null;

    const next = (delay: number) => {
      if (active && timer === undefined && document.visibilityState === "visible") {
        timer = window.setTimeout(draw, delay);
      }
    };
    async function draw() {
      timer = undefined;
      if (!active || document.visibilityState !== "visible") return;
      const patch = draft.current;
      if (pending.current || failed === patch) {
        next(FRAME_EVERY);
        return;
      }
      const started = performance.now();
      pending.current = true;
      try {
        const bytes = await graphPreview(patch, showInput);
        if (!active || document.visibilityState !== "visible") return;
        // A single byte means the show source has no picture. Empty means the GPU is still rendering.
        if (bytes.byteLength === 1) {
          setStatus("noInput");
          return;
        }
        const image = picture(bytes);
        const monitor = canvas.current;
        if (!image || !monitor) return;
        if (monitor.width !== image.width) monitor.width = image.width;
        if (monitor.height !== image.height) monitor.height = image.height;
        monitor.getContext("2d")?.putImageData(image, 0, 0);
        setStatus("ready");
      } catch (error) {
        if (!active || patch !== draft.current) return;
        failed = patch;
        setError(String(error));
        setStatus("error");
      } finally {
        pending.current = false;
        next(Math.max(0, FRAME_EVERY - (performance.now() - started)));
      }
    }
    const visibility = () => {
      window.clearTimeout(timer);
      timer = undefined;
      next(0);
    };
    document.addEventListener("visibilitychange", visibility);
    next(0);
    return () => {
      active = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", visibility);
    };
  }, [playing, showInput]);

  return (
    <section className="graph-preview" aria-labelledby="graph-preview-title">
      <h2 id="graph-preview-title">{t("graph.preview")}</h2>
      <div className="graph-preview-controls">
        <button type="button" className="button" onClick={() => setPlaying(!playing)}>
          {t(playing ? "graph.previewPause" : "graph.previewResume")}
        </button>
        {patch.kind !== "generator" && <Select aria-label={t("graph.previewSource")}
          value={showInput ? "show" : "sample"} onChange={(value) => {
            setShowInput(value === "show");
            setStatus("loading");
          }}>
          <option value="sample">{t("graph.previewSample")}</option>
          <option value="show">{t("graph.previewShow")}</option>
        </Select>}
      </div>
      <div className="graph-monitor">
        <canvas ref={canvas} hidden={status !== "ready"} aria-label={t("graph.preview")} role="img" />
        {status !== "ready" && <p role="status">{
          status === "error" ? error : t(!playing ? "graph.previewPaused" :
            status === "noInput" ? "graph.previewNoInput" : "graph.previewLoading")
        }</p>}
      </div>
    </section>
  );
}
