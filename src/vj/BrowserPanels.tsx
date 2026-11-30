// The media, generators and effects browsers.

import { useEffect, useState } from "react";
import type { MouseEvent } from "react";
import { fail } from "../state/fail";
import { Marquee } from "../components/Marquee";
import { ImportIcon } from "../components/icons";
import { useT } from "../i18n";
import { pickMediaPaths } from "../project/api";
import type { VjGenerator, VjGrid, VjLayer } from "../project/types";
import { graphCatalog } from "../graph/api";
import type { GraphPatch } from "../graph/api";
import { useDoc } from "../state/store";
import { startDrag } from "../state/pointerDrag";
import { addMedia, showMedia, useVj } from "./store";
import type { MediaKind } from "./store";
import { GENERATORS, graphPresetLabel } from "./generators";
import { Segments } from "./controls";
import { EffectBrowser } from "./EffectStack";
import type { EffectTarget } from "./EffectStack";
import { VideoState, clock, Thumb, MediaState } from "./VideoThumb";
import { NO_VIDEOS, DRAG } from "./shared";
import type { Dragged } from "./shared";

const MEDIA_KINDS: MediaKind[] = ["all", "video", "image"];

/** The fallback effect target: the selected layer, else the first of the deck. */
function useBrowserLayer(grid: VjGrid): VjLayer {
  const layerId = useVj((vj) => vj.layer);
  return grid.layers.find((l) => l.id === layerId) ?? grid.layers.find((l) => !l.global) ?? grid.layers[0];
}

export function FilesPanel({ grid }: { grid: VjGrid }) {
  const t = useT();
  const videos = useDoc((doc) => doc.project.videos ?? NO_VIDEOS);
  const probes = useDoc((doc) => doc.video);
  const thumbs = useDoc((doc) => doc.thumbs);
  // The clips playing as one string, so the panel draws again only when they change, not on every poll.
  const playingClips = useVj((vj) => vj.play.playing.map((p) => p.clip).join(" "));
  const onAir = new Set(grid.layers.flatMap((l) =>
    (l.clips ?? []).filter((c) => playingClips.split(" ").includes(c.id)).map((c) => c.asset)));
  const importing = useVj((vj) => vj.importing);
  const kind = useVj((vj) => vj.media);
  // A video still being read is listed under "All" only, until the backend says what it is.
  const shown = kind === "all" ? videos : videos.filter((video) => {
    const still = probes[video.id]?.still;
    return still !== undefined && still === (kind === "image");
  });
  // The files picked in the panel, to be dragged together; `anchor` is where a Shift click starts its range.
  const [picked, setPicked] = useState<string[]>([]);
  const [anchor, setAnchor] = useState<string | null>(null);
  const pick = (event: MouseEvent, id: string) => {
    if (event.ctrlKey || event.metaKey) {
      setPicked((now) => (now.includes(id) ? now.filter((p) => p !== id) : [...now, id]));
      setAnchor(id);
    } else if (event.shiftKey && anchor) {
      const ids = shown.map((video) => video.id);
      const [from, to] = [ids.indexOf(anchor), ids.indexOf(id)].sort((a, b) => a - b);
      setPicked(from < 0 ? [id] : ids.slice(from, to + 1));
    } else {
      setPicked([id]);
      setAnchor(id);
    }
  };
  // What a press on a file drags: all the picked files in the panel's order when it is one of them, else only it.
  const dragFrom = (event: MouseEvent, id: string, name: string) => {
    const ids = picked.includes(id) ? shown.filter((video) => picked.includes(video.id)).map((video) => video.id) : [id];
    startDrag(event, { [DRAG]: JSON.stringify({ assets: ids } satisfies Dragged) }, ids.length > 1 ? t("vj.media.dragCount", { count: ids.length }) : name);
  };
  const importFiles = async () => {
    try {
      await addMedia(await pickMediaPaths());
    } catch (err) {
      fail(err);
    }
  };
  return (
    <>
      <header className="vj-ph">
        <div className="vj-tools">
          <Segments options={MEDIA_KINDS} value={kind} label={(o) => t(`vj.media.kind.${o}`)} onPick={showMedia} />
          <button type="button" className="vj-tb" title={t("vj.media.importNote")}
            onClick={() => void importFiles()}><ImportIcon />{t("vj.media.import")}</button>
        </div>
      </header>
      <div className="vj-pb">
        {videos.length === 0 && importing.length === 0 ? (
          <p className="vj-empty">{t("vj.media.empty")}</p>
        ) : (
          <div className="vj-mg">
            {shown.length === 0 && importing.length === 0 && <p className="vj-empty">{t("vj.media.none")}</p>}
            {shown.map((video) => {
              const probe = probes[video.id];
              return (
                <figure key={video.id} className={`vj-m${onAir.has(video.id) ? " using" : ""}${picked.includes(video.id) ? " sel" : ""}`}
                  aria-selected={picked.includes(video.id)}
                  onClick={(event) => pick(event, video.id)}
                  onPointerDown={(event) => dragFrom(event, video.id, video.name)}>
                  <Thumb strip={thumbs[video.id]}>
                    {probe && <span className="vj-d">{probe.vector ? t("vj.media.vector") : probe.still ? t("vj.media.still") : clock(probe.frames * probe.rateDen / probe.rateNum)}</span>}
                    <MediaState asset={video.id} />
                  </Thumb>
                  <figcaption><Marquee>{video.name}</Marquee><span className="vj-c">{probe?.codec ?? ""}</span></figcaption>
                </figure>
              );
            })}
            {importing.map((item) => (
              <figure key={item.key} className="vj-m busy">
                <Thumb strip={undefined}><VideoState state="importing" /></Thumb>
                <figcaption><Marquee>{item.name}</Marquee></figcaption>
              </figure>
            ))}
          </div>
        )}
      </div>
    </>
  );
}

function GeneratorTile({ generator, name }: { generator: VjGenerator; name: string }) {
  const t = useT();
  return (
    <figure className="vj-m" title={t("vj.generators.note")}
      onPointerDown={(event) => startDrag(event, { [DRAG]: JSON.stringify({ generator } satisfies Dragged) }, name)}>
      <Thumb strip={undefined} generator={generator} />
      <figcaption><Marquee>{name}</Marquee></figcaption>
    </figure>
  );
}

export function GeneratorsPanel({ grid }: { grid: VjGrid }) {
  const t = useT();
  const [presets, setPresets] = useState<GraphPatch[]>([]);
  useEffect(() => {
    let live = true;
    void graphCatalog().then(
      ({ presets }) => { if (live && presets) setPresets(presets); },
      (error) => { if (live) fail(error); },
    );
    return () => { live = false; };
  }, []);
  const saved = grid.graphs?.patches.filter((patch) => patch.kind === "generator") ?? [];
  return (
    <>
      <header className="vj-ph"><span className="vj-dim">{t("vj.generators.note")}</span></header>
      <div className="vj-pb">
        <div className="vj-mg">
          <h3 className="vj-generator-heading">{t("vj.generators.standard")}</h3>
          {GENERATORS.map((kind) => (
            <GeneratorTile key={kind} generator={{ kind }} name={t(`vj.generator.${kind}`)} />
          ))}
          <h3 className="vj-generator-heading">{t("vj.generators.graphs")}</h3>
          {[...presets, ...saved].map(({ id, name }) => (
            <GeneratorTile key={id} generator={{ kind: "graph", patch: id }} name={graphPresetLabel(t, id) ?? name} />
          ))}
        </div>
      </div>
    </>
  );
}

export function EffectsPanel({ grid }: { grid: VjGrid }) {
  const t = useT();
  const target = useBrowserLayer(grid);
  const selectedClip = useVj((vj) => vj.clip);
  const selectedGroup = useVj((vj) => vj.group);
  const tab = useVj((vj) => vj.tab);
  let effectTarget: EffectTarget = { layer: target.id };
  if (tab === "composition") {
    effectTarget = "composition";
  } else if (tab === "group" && selectedGroup && grid.groups?.some((group) => group.id === selectedGroup)) {
    effectTarget = { group: selectedGroup };
  } else if (tab !== "layer" && selectedClip && grid.layers.some((layer) => layer.clips?.some((clip) => clip.id === selectedClip))) {
    effectTarget = { clip: selectedClip };
  }
  return (
    <>
      <header className="vj-ph"><span className="vj-dim">{t("vj.effects.note")}</span></header>
      <div className="vj-pb"><EffectBrowser target={effectTarget} graphs={grid.graphs} /></div>
    </>
  );
}
