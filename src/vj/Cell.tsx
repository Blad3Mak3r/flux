// A cell of the grid (a clip slot) and the head of a column.

import { memo, useState } from "react";
import { InlineName } from "../components/InlineName";
import { Marquee } from "../components/Marquee";
import { useT } from "../i18n";
import { MediaProgressBar } from "../media/progress";
import { focusMedia } from "../media/store";
import { clipItems, slotMenu } from "./ClipMenu";
import type { VjClip, VjColumn, VjGrid, VjLayer } from "../project/types";
import { useDoc } from "../state/store";
import { startDrag, useDropTarget } from "../state/pointerDrag";
import { openMenu } from "../state/ui";
import { edit, launch, launchColumn, release, selectClip, selectSlot, stopLayer, useVj } from "./store";
import { round2 } from "../format";
import { clipName } from "./names";
import { graphName } from "./generators";
import { mappable } from "./mapModel";
import { EffectBadge, carriesEffect, dropEffect } from "./EffectStack";
import { useVideoState, VideoState, Thumb } from "./VideoThumb";
import { NO_VIDEOS, DRAG } from "./shared";
import { NO_DROP, dropAtPoint, dropDragged, useGridDrop } from "./gridDrop";
import type { Dragged } from "./shared";
import { PlayTime } from "./LayerFader";

/** The clip of `layer` in the cell under `column`, the `at`-th of the deck shown. */
function clipAt(layer: VjLayer, column: VjColumn, at: number): VjClip | undefined {
  return layer.clips?.find((clip) => (layer.global ? clip.slot === at : clip.column === column.id));
}

/** `next` is the column after this one in the deck, if any. */
export const Cell = memo(function Cell({ layer, column, at, next, graphs }: { layer: VjLayer; column: VjColumn; at: number; next?: VjColumn; graphs: VjGrid["graphs"] }) {
  const t = useT();
  const videos = useDoc((doc) => doc.project.videos ?? NO_VIDEOS);
  const clip = clipAt(layer, column, at);
  // Only this clip's own strip, so a thumbnail arriving elsewhere does not draw every cell.
  const strip = useDoc((doc) => (clip?.asset ? doc.thumbs[clip.asset] : undefined));
  const [over, setOver] = useState(false);
  // Only the cell whose clip plays, or is selected, draws again when that changes.
  const selected = useVj((vj) => clip !== undefined && vj.clip === clip.id);
  const live = useVj((vj) => clip !== undefined && vj.play.playing.some((p) => p.layer === layer.id && p.clip === clip.id));
  const pending = useVj((vj) => clip !== undefined && vj.play.pending.includes(clip.id));
  const videoState = useVideoState(clip?.asset);
  const graph = clip?.generator?.kind === "graph" ? clip.generator.patch : null;
  const state = graph && !graphName(t, graph, graphs) ? "offline" : videoState;
  const [renaming, setRenaming] = useState(false);
  const slotSelected = useVj((vj) => vj.slot === `${layer.id}/${column.id}`);

  const dropping = useDropTarget({
    accepts: (data) => DRAG in data || (clip !== undefined && carriesEffect(data, { clip: clip.id })),
    over: (on, point, data) => {
      // A grid drag lights the cell or the gap by where the pointer is on it; an effect lights the cell.
      if (DRAG in data) useGridDrop.setState(on ? (dropAtPoint(point.x, point.y) ?? NO_DROP) : NO_DROP);
      else setOver(on);
    },
    drop: (data, point) => {
      // An effect lands on the clip of the cell, and on nothing in an empty one.
      if (clip && dropEffect(data, { clip: clip.id })) return;
      if (!(DRAG in data)) return;
      const dragged = JSON.parse(data[DRAG]) as Dragged;
      const where = dropAtPoint(point.x, point.y);
      const to = where?.at ?? { kind: "cell" as const, column: column.id };
      if ("clip" in dragged && dragged.clip === clip?.id && to.kind === "cell") return;
      void dropDragged(dragged, layer.id, to);
    },
  });
  const hover = useGridDrop((drop) => drop.layer === layer.id && drop.at?.kind === "cell" && drop.at.column === column.id);
  const before = useGridDrop((drop) => drop.layer === layer.id && drop.at?.kind === "before" && drop.at.column === column.id);
  const after = useGridDrop((drop) => drop.layer === layer.id && !next && !drop.zone && drop.at?.kind === "end");
  const lit = over || hover;
  const gap = `${before ? " ins-before" : ""}${after ? " ins-after" : ""}`;

  if (!clip) {
    // As on a media server, an empty cell stops its layer, over the layer's transition.
    return (
      <div className={`vj-slot${lit ? " over" : ""}${slotSelected ? " sel" : ""}${gap}`} data-drop-layer={layer.id} data-drop-column={column.id} data-drop-next={next?.id} ref={dropping}
        onContextMenu={(event) => {
          event.preventDefault();
          selectSlot(layer.id, column.id);
          openMenu({ x: event.clientX, y: event.clientY, items: slotMenu(t, layer.id, column.id) });
        }}>
        <div className="vj-slot-pic" title={t("vj.cell.empty")} onPointerDown={(event) => { if (event.button === 0) void stopLayer(layer.id); }} />
        <div className="vj-pick" title={t("vj.cell.select")} onPointerDown={(event) => { if (event.button === 0) selectSlot(layer.id, column.id); }} />
      </div>
    );
  }
  const name = clipName(t, clip, videos, graphs);
  const piano = clip.trigger === "piano";
  const motion = transportBadge(clip);
  return (
    <div
      className={`vj-clip${live ? " on-air" : ""}${pending ? " pending" : ""}${selected ? " sel" : ""}${lit ? " over" : ""}${state === "offline" ? " offline" : ""}${gap}`}
      {...mappable({ kind: "clipLaunch", clip: clip.id })}
      data-drop-layer={layer.id} data-drop-column={column.id} data-drop-next={next?.id}
      ref={dropping}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        startDrag(event, { [DRAG]: JSON.stringify({ clip: clip.id } satisfies Dragged) }, name);
        // An offline clip has nothing to play: its click opens the media page on it (a drag swallows the click).
        if (state !== "offline") void launch(clip.id, layer.id);
      }}
      onClick={() => { if (state === "offline" && clip.asset) focusMedia(clip.asset); }}
      onPointerUp={() => { if (piano) void release(clip.id); }}
      onPointerLeave={(event) => { if (piano && event.buttons === 1) void release(clip.id); }}
      onContextMenu={(event) => {
        event.preventDefault();
        selectClip(clip.id, layer.id);
        openMenu({ x: event.clientX, y: event.clientY, items: clipItems(t, { clip, layer, column: column.id, videos, offline: state === "offline", rename: () => setRenaming(true) }) });
      }}
    >
      <div className="vj-pic">
        <Thumb strip={strip} generator={clip.generator} />
        <span className="vj-shade" />
        <EffectBadge count={clip.effects?.length ?? 0} />
        {pending && <span className="vj-queued">{t("vj.quantize.pending")}</span>}
        {live && <PlayTime layer={layer.id} clip={clip.id} countdown="cell" />}
        {state && <VideoState state={state} asset={clip.asset} />}
        {clip.asset && <MediaProgressBar asset={clip.asset} />}
        {/* A folded row has no room to click the cell: its square launches the clip, as the cell does (the pointer reaches the cell). */}
        {layer.collapsed && (
          <button type="button" className={`vj-go${live ? " on" : ""}`} aria-pressed={live}
            title={t("vj.clip.launchNamed", { clip: name })} aria-label={t("vj.clip.launchNamed", { clip: name })}
            disabled={state === "offline"}
            onKeyDown={(event) => { if ((event.key === "Enter" || event.key === " ") && !event.repeat) { event.preventDefault(); void launch(clip.id, layer.id); } }}
            onKeyUp={(event) => { if (piano && (event.key === "Enter" || event.key === " ")) void release(clip.id); }} />
        )}
      </div>
      {/* The name strip selects the clip without launching it, and drags it as the picture does; a double click renames it. */}
      <div className="vj-pick" aria-label={t("vj.clip.select")}
        onPointerDown={(event) => {
          event.stopPropagation();
          if (event.button !== 0 || renaming) return;
          selectClip(clip.id, layer.id);
          startDrag(event, { [DRAG]: JSON.stringify({ clip: clip.id } satisfies Dragged) }, name);
        }}
        onPointerUp={(event) => event.stopPropagation()}
        onDoubleClick={() => { if (!renaming) setRenaming(true); }}>
        {renaming ? (
          <InlineName value={clip.name ?? ""} label={t("vj.clip.rename")} onDone={() => setRenaming(false)}
            onCommit={(text) => void edit({ op: "renameClip", clip: clip.id, name: text })} />
        ) : (
          <Marquee className="vj-cn">{name}</Marquee>
        )}
        <span className="vj-cm">{t(`vj.trigger.short.${clip.trigger ?? "normal"}`)}{clip.playback && clip.playback !== "loop" ? ` · ${t(`vj.playback.short.${clip.playback}`)}` : ""}{motion ? ` · ${motion}` : ""}</span>
      </div>
    </div>
  );
});

/** The zone after the last column of a layer's row: a drop on it adds columns at the end of the deck. */
export function EndZone({ layer }: { layer: VjLayer }) {
  const lit = useGridDrop((drop) => drop.layer === layer.id && drop.zone);
  const dropping = useDropTarget({
    accepts: (data) => DRAG in data,
    over: (on) => useGridDrop.setState(on ? { layer: layer.id, at: { kind: "end" }, zone: true } : NO_DROP),
    drop: (data) => void dropDragged(JSON.parse(data[DRAG]) as Dragged, layer.id, { kind: "end" }),
  });
  return <div className={`vj-end${lit ? " over" : ""}`} data-drop-layer={layer.id} data-drop-end ref={dropping} />;
}

/** What shows on a cell of a clip that does not play forwards at its own speed: ◀ or ❚❚, then × the speed or the beats of a pass. */
function transportBadge(clip: VjClip): string {
  const parts: string[] = [];
  if (clip.direction === "reverse") parts.push("◀");
  if (clip.direction === "pause") parts.push("❚❚");
  if (clip.tempo?.kind === "beats") parts.push(`${clip.tempo.beats}♩`);
  else if (clip.speed !== undefined && clip.speed !== 1) parts.push(`×${round2(clip.speed)}`);
  return parts.join(" ");
}

export function ColumnHead({ column, at, live }: { column: VjColumn; at: number; live: boolean }) {
  const t = useT();
  const [renaming, setRenaming] = useState(false);
  return (
    <button
      type="button"
      className={`vj-col${live ? " on-air" : ""}`}
      {...mappable({ kind: "columnLaunch", column: column.id })}
      title={t("vj.column.launch")}
      onClick={() => void launchColumn(column.id)}
      onDoubleClick={() => setRenaming(true)}
      onContextMenu={(event) => {
        event.preventDefault();
        openMenu({ x: event.clientX, y: event.clientY, items: [
          { label: t("vj.column.rename"), run: () => setRenaming(true) },
          { label: t("vj.column.remove"), run: () => void edit({ op: "removeColumn", column: column.id }) },
        ] });
      }}
    >
      <span className="vj-num">{at + 1}</span>
      {renaming ? (
        <InlineName value={column.name ?? ""} label={t("vj.column.rename")} onDone={() => setRenaming(false)}
          onCommit={(text) => void edit({ op: "renameColumn", column: column.id, name: text })} />
      ) : (
        <Marquee>{column.name ?? ""}</Marquee>
      )}
    </button>
  );
}
