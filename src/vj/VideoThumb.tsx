// A clip's picture and the state of its video: the thumbnail strip, and what shows over it while the file is read, missing or unreadable.

import type { CSSProperties, ReactNode } from "react";
import { useT } from "../i18n";
import { useMedia } from "../media/store";
import { useVideoErrors, useVideoSounds } from "../state/video";
import type { VjClip, VjGenerator } from "../project/types";
import { useDoc } from "../state/store";
import type { VideoStrip } from "../video/api";
import { pad2 } from "../format";
import { swatch } from "./generators";

/** Whether a video can be shown yet: `offline` when its file is gone, `failed` when the backend cannot read it, `processing` while it reads it. */
export function useVideoState(asset: string | undefined): "offline" | "failed" | "processing" | null {
  const error = useVideoErrors((errors) => (asset ? errors[asset] : undefined));
  const offline = useMedia((media) => asset !== undefined && media.offline.has(asset));
  const vj = useDoc((doc) => doc.project.mode === "vj");
  const sound = useVideoSounds((sounds) => !asset || !vj || asset in sounds);
  const ready = useDoc((doc) => !asset || (asset in doc.video && asset in doc.thumbs)) && sound;
  if (offline) return "offline";
  if (error) return "failed";
  return ready ? null : "processing";
}

/** The state of a clip's video over its picture: importing, processing or unreadable. */
export function VideoState({ state, asset }: { state: "importing" | "processing" | "failed" | "offline"; asset?: string }) {
  const t = useT();
  const error = useVideoErrors((errors) => (asset === undefined ? undefined : errors[asset]));
  return (
    <span className={`vj-state ${state}`} title={error}>
      {state !== "failed" && state !== "offline" && <i className="vj-spin" aria-hidden="true" />}
      {t(`vj.state.${state}`)}
    </span>
  );
}

/** `mm:ss` of a count of seconds. */
export function clock(seconds: number): string {
  const whole = Math.max(0, Math.ceil(seconds));
  return `${pad2(Math.floor(whole / 60))}:${pad2(whole % 60)}`;
}

/** The thumbnails of a clip's video; a generator has none. */
export const stripOf = (thumbs: Record<string, VideoStrip>, clip: VjClip | undefined) =>
  clip?.asset ? thumbs[clip.asset] : undefined;

/** One picture of a video's thumbnail strip, at `position` (0 to 1) of the video, or what a generator draws. */
export function Thumb({ strip, generator, position = 0.3, children, className, animate = false }: {
  strip: VideoStrip | undefined;
  generator?: VjGenerator;
  position?: number;
  children?: ReactNode;
  className?: string;
  animate?: boolean;
}) {
  const style: CSSProperties = generator ? swatch(generator) : {};
  const index = strip ? Math.min(strip.count - 1, Math.max(0, Math.floor(position * strip.count))) : 0;
  const shown = strip && !generator;
  return (
    <div className={`vj-thumb${shown ? " fit" : ""} ${className ?? ""}`} style={style}>
      {shown && <Frame strip={strip} index={animate ? 0 : index} animate={animate} />}
      {children}
    </div>
  );
}

/** Frame `index` of a thumbnail strip at its own aspect: the box that holds it fits it (`.fit`) or covers with it (`.cover`) without stretching it. */
export function Frame({ strip, index, animate = false }: { strip: VideoStrip; index: number; animate?: boolean }) {
  const style = {
    "--a": strip.width / strip.height,
    backgroundImage: `url(${strip.url})`,
    backgroundSize: `${strip.count * 100}% 100%`,
    backgroundPosition: strip.count > 1 ? `${(index / (strip.count - 1)) * 100}% 0` : "0 0",
    ...(animate && strip.count > 1 ? {
      animationTimingFunction: `steps(${strip.count}, jump-none)`,
      animationDuration: `${strip.count * strip.seconds}s`,
    } : {}),
  } as CSSProperties;
  return <i className={animate && strip.count > 1 ? "vj-frame vj-motion-preview" : "vj-frame"} style={style} />;
}

export function MediaState({ asset }: { asset: string }) {
  const state = useVideoState(asset);
  return state && <VideoState state={state} asset={asset} />;
}
