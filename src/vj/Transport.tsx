// The transport of a clip in the Inspector: its timeline strip with the region, the playhead and the cues, its
// direction, speed and tempo, and its eight cues. The backend owns where the playhead is and how it moves; this draws
// what the play state says and forwards what the hand does.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Frame } from "./VideoThumb";
import type { PointerEvent, ReactElement, RefObject } from "react";
import { ClipWave } from "../components/ClipWave";
import { PauseIcon, PlayIcon } from "../components/icons";
import { useT } from "../i18n";
import { useDoc } from "../state/store";
import { ensureSound } from "../state/video";
import type { VjClip, VjDirection } from "../project/types";
import type { VideoStrip } from "../video/api";
import { Scrub, Segments } from "./controls";
import { cue, edit, launch, preview, scrub, useVj } from "./store";

const DIRECTIONS: VjDirection[] = ["reverse", "pause", "forward"];
/** The lengths of one pass the backend offers (`TEMPO_BEATS` in vj.rs), or free. */
const TEMPOS = ["free", "1", "2", "4", "8", "16", "32", "64", "128"] as const;
type TempoChoice = (typeof TEMPOS)[number];
const CUES = 8;
const percent = (fraction: number) => `${fraction * 100}%`;

/** The mirror of the play icon, for backwards. */
const ReverseIcon = () => (
  <svg className="icon" viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" style={{ transform: "scaleX(-1)" }}>
    <path d="M4.5 3 L13 8 L4.5 13 Z" fill="currentColor" />
  </svg>
);

const DIRECTION_ICON: Record<VjDirection, () => ReactElement> = { reverse: ReverseIcon, pause: PauseIcon, forward: PlayIcon };

/**
 * The waveform of a clip's video over its whole length, or `null` for a clip without sound (a generator, a still,
 * a video with no audio stream). The backend decodes it (`video_sound`, shared with the timeline); asked once, on
 * first selection.
 */
function useClipWave(clip: VjClip, bar: RefObject<HTMLDivElement | null>) {
  const asset = clip.asset;
  const video = useDoc((doc) => doc.project.videos?.find((v) => v.id === asset));
  const probe = useDoc((doc) => (asset ? doc.video[asset] : undefined));
  const sound = useDoc((doc) => (asset ? doc.audio[asset] : undefined));
  const [size, setSize] = useState({ width: 0, height: 0 });
  const hasAudio = video !== undefined && probe !== undefined && !probe.still;
  useEffect(() => { if (hasAudio) ensureSound(video); }, [hasAudio, video]);
  useEffect(() => {
    const node = bar.current;
    if (!node) return;
    const measure = () => setSize({ width: node.clientWidth, height: node.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, [bar]);
  const seconds = probe ? (probe.frames * probe.rateDen) / probe.rateNum : sound?.seconds;
  if (!hasAudio || !sound?.peaks || !seconds || size.width <= 0) return null;
  return { ...size, peaks: sound.peaks, seconds };
}

/**
 * The playhead of the clip on its strip. It alone follows the position pushed many times a second, so the strip
 * (tiles, waveform, handles) is not drawn again; the slider's value is written on the strip's element from here.
 */
function Playhead({ clip, bar }: { clip: string; bar: RefObject<HTMLDivElement | null> }) {
  const position = useVj((vj) => vj.play.playing.find((p) => p.clip === clip && !p.stopping)?.position ?? null);
  useLayoutEffect(() => {
    bar.current?.setAttribute("aria-valuenow", String(Math.round((position ?? 0) * 100)));
  }, [bar, position]);
  return position != null ? <u className="vj-head" style={{ left: percent(position) }} /> : null;
}

/** The strip of the clip: its region with in and out handles, the cues and the playhead; a click or a drag on it moves the playhead. */
function Strip({ clip, layer, strip }: { clip: VjClip; layer: string; strip: VideoStrip | undefined }) {
  const t = useT();
  const bar = useRef<HTMLDivElement>(null);
  const playing = useVj((vj) => vj.play.playing.some((p) => p.clip === clip.id && !p.stopping));
  const [held, setHeld] = useState<{ which: "start" | "end"; start: number; end: number } | null>(null);
  const [scrubbing, setScrubbing] = useState(false);
  const wave = useClipWave(clip, bar);
  const [box, setBox] = useState({ width: 0, height: 0 });
  useEffect(() => {
    const node = bar.current;
    if (!node) return;
    const measure = () => setBox({ width: node.clientWidth, height: node.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  // Tiles at the frame's own aspect, as high as the strip, repeated across its width (the last one clipped); each shows the frame nearest its time.
  const tileWidth = strip && strip.height > 0 ? (box.height * strip.width) / strip.height : 0;
  const tiles = tileWidth > 0 && box.width > 0 ? Math.ceil(box.width / tileWidth) : 0;
  const region = held ?? clip.region ?? { start: 0, end: 1 };
  const cues = clip.cues ?? [];
  const at = (event: { clientX: number }) => {
    const box = bar.current?.getBoundingClientRect();
    return box && box.width > 0 ? Math.min(1, Math.max(0, (event.clientX - box.left) / box.width)) : 0;
  };
  const moveTo = (position: number) => {
    // A clip that is not playing is launched where the hand lands.
    if (playing) scrub(layer, position);
    else void launch(clip.id, layer).then(() => scrub(layer, position));
  };
  const handle = (which: "start" | "end") => ({
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      event.stopPropagation();
      event.currentTarget.setPointerCapture(event.pointerId);
      setHeld({ which, ...region });
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      if (!held || held.which !== which) return;
      const v = at(event);
      // The ends cannot cross; the backend keeps the least span between them.
      const next = which === "start" ? { start: Math.min(v, held.end), end: held.end } : { start: held.start, end: Math.max(v, held.start) };
      setHeld({ which, ...next });
      preview({ op: "clipRegion", clip: clip.id, ...next });
    },
    onPointerUp: () => {
      if (!held) return;
      const { start, end } = held;
      setHeld(null);
      void edit({ op: "clipRegion", clip: clip.id, start, end });
    },
    onPointerCancel: () => setHeld(null),
  });
  return (
    <div
      ref={bar}
      className={`vj-strip${scrubbing ? " scrubbing" : ""}`}
      role="slider"
      aria-label={t("vj.transport.bar")}
      aria-valuemin={0}
      aria-valuemax={100}
      title={t("vj.transport.bar")}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        setScrubbing(true);
        moveTo(at(event));
      }}
      onPointerMove={(event) => { if (scrubbing) moveTo(at(event)); }}
      onPointerUp={() => setScrubbing(false)}
      onPointerCancel={() => setScrubbing(false)}
    >
      {strip && (
        <span className="vj-tiles" aria-hidden="true">
          {Array.from({ length: tiles }, (_, index) => (
            <span key={index} className="vj-tile cover" style={{ width: tileWidth }}>
              <Frame strip={strip} index={Math.min(strip.count - 1, Math.floor(((index + 0.5) * tileWidth) / box.width * strip.count))} />
            </span>
          ))}
        </span>
      )}
      {wave && (
        <span className="vj-wave" aria-hidden="true">
          <ClipWave seed={clip.asset ?? ""} width={wave.width} height={wave.height} origin={0} whole color="currentColor"
            peaks={wave.peaks} pxPerSecond={wave.width / wave.seconds} startSeconds={0} />
        </span>
      )}
      <i className="vj-outside left" style={{ width: percent(region.start) }} />
      <i className="vj-outside right" style={{ width: percent(1 - region.end) }} />
      {cues.map((position, index) => position != null && (
        <b key={index} className="vj-cuemark" style={{ left: percent(position) }}>{index + 1}</b>
      ))}
      <Playhead clip={clip.id} bar={bar} />
      <span className="vj-handle start" style={{ left: percent(region.start) }} role="separator" aria-orientation="vertical"
        aria-label={t("vj.transport.in")} title={t("vj.transport.in")} {...handle("start")} />
      <span className="vj-handle end" style={{ left: percent(region.end) }} role="separator" aria-orientation="vertical"
        aria-label={t("vj.transport.out")} title={t("vj.transport.out")} {...handle("end")} />
    </div>
  );
}

/** The transport of a clip. A generator and a still image have no file to run over: their duration is the length of it. */
export function Transport({ clip, layer, strip, still = false }: { clip: VjClip; layer: string; strip: VideoStrip | undefined; still?: boolean }) {
  const t = useT();
  const timed = clip.generator !== undefined || still;
  // Primitives, so the play state polled twenty times a second draws this only when the pass length changes.
  const passSeconds = useVj((vj) => vj.play.playing.find((p) => p.clip === clip.id && !p.stopping)?.passSeconds ?? null);
  const speed = clip.speed ?? 1;
  const direction = clip.direction ?? "forward";
  const beats = clip.tempo?.kind === "beats" ? clip.tempo.beats : null;
  const tempo: TempoChoice = beats === null ? "free" : (String(beats) as TempoChoice);
  const cues = clip.cues ?? [];
  const setCue = (index: number) => {
    // At the playhead; a clip that does not play puts it at the start of its region.
    const playing = useVj.getState().play.playing.find((p) => p.clip === clip.id && !p.stopping);
    const position = playing?.position ?? clip.region?.start ?? 0;
    void edit({ op: "clipCue", clip: clip.id, index, position });
  };
  return (
    <div className="vj-transport">
      <div className="vj-tlegend">{t("vj.transport.title")}</div>
      <Strip clip={clip} layer={layer} strip={strip} />
      {timed && (
        <div className="vj-f" title={t("vj.transport.durationHint")}><span>{t("vj.transport.duration")}</span>
          <div className="vj-scrubs one">
            <Scrub label="⏱" name={t("vj.transport.duration")} value={clip.duration ?? 10} shown={1} reset={10} unit="s" decimals={1} perPixel={0.1} step={1}
              onMove={(value) => preview({ op: "clipDuration", clip: clip.id, value })}
              onSet={(value) => void edit({ op: "clipDuration", clip: clip.id, value })} />
          </div>
        </div>
      )}
      <div className="vj-f"><span>{t("vj.transport.direction")}</span>
        <Segments options={DIRECTIONS} value={direction} title={(o) => t(`vj.transport.direction.${o}`)}
          label={(o) => { const Glyph = DIRECTION_ICON[o]; return <Glyph />; }}
          onPick={(next) => void edit({ op: "clipDirection", clip: clip.id, direction: next })} />
      </div>
      <div className={`vj-f${beats !== null ? " off" : ""}`} title={beats !== null ? t("vj.transport.speedOff") : undefined}>
        <span>{t("vj.transport.speed")}</span>
        <div className="vj-speed">
          <Scrub label="×" map={{ kind: "clipSpeed", clip: clip.id }} name={t("vj.transport.speed")} value={speed} shown={1} reset={1} unit="×" decimals={2} perPixel={0.02} step={0.05}
            onMove={(value) => preview({ op: "clipSpeed", clip: clip.id, value })}
            onSet={(value) => void edit({ op: "clipSpeed", clip: clip.id, value })} />
          <button type="button" className="vj-reset" disabled={speed === 1} title={t("vj.transport.speedReset")} aria-label={t("vj.transport.speedReset")}
            onClick={() => void edit({ op: "clipSpeed", clip: clip.id, value: 1 })}>1×</button>
        </div>
      </div>
      <div className="vj-f"><span>{t("vj.transport.tempo")}</span>
        <div className="vj-tempo">
          <Segments options={[...TEMPOS]} value={tempo}
            label={(o) => (o === "free" ? t("vj.transport.free") : o)}
            title={(o) => (o === "free" ? t("vj.transport.free") : t("vj.transport.beats", { n: o }))}
            onPick={(next) => void edit({ op: "clipTempo", clip: clip.id, tempo: next === "free" ? { kind: "free" } : { kind: "beats", beats: Number(next) } })} />
          <span className="vj-pass vj-mono">
            {beats === null ? "" : passSeconds != null ? t("vj.transport.pass", { seconds: passSeconds.toFixed(2) }) : t("vj.transport.passIdle")}
          </span>
        </div>
      </div>
      <div className="vj-f"><span>{t("vj.transport.cues")}</span>
        <div className="vj-cues" role="group" aria-label={t("vj.transport.cues")}>
          {Array.from({ length: CUES }, (_, index) => {
            const set = cues[index] != null;
            const n = index + 1;
            return (
              <span key={index} className={`vj-cue${set ? " set" : ""}`}>
                <button type="button"
                  title={t(set ? "vj.transport.cue.jump" : "vj.transport.cue.set", { n })}
                  aria-label={t(set ? "vj.transport.cue.jump" : "vj.transport.cue.set", { n })}
                  onClick={(event) => {
                    if (!set) setCue(index);
                    else if (event.altKey) void edit({ op: "clipCue", clip: clip.id, index, position: null });
                    else void cue(clip.id, index);
                  }}>{set ? n : <>{n}<small>{t("vj.transport.cue.empty")}</small></>}</button>
                {set && (
                  <button type="button" className="vj-cue-x" title={t("vj.transport.cue.clear", { n })} aria-label={t("vj.transport.cue.clear", { n })}
                    onClick={() => void edit({ op: "clipCue", clip: clip.id, index, position: null })}>×</button>
                )}
              </span>
            );
          })}
        </div>
      </div>
    </div>
  );
}
