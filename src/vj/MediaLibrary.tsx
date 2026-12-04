import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useEffectEvent, useRef, useState } from "react";
import { CloseIcon, StarIcon } from "../components/icons";
import { Marquee } from "../components/Marquee";
import { Select } from "../components/Select";
import { useT } from "../i18n";
import { fail } from "../state/fail";
import { startDrag } from "../state/pointerDrag";
import { useDoc } from "../state/store";
import type { VideoStrip, VideoThumbs } from "../video/api";
import { Segments } from "./controls";
import { DRAG, DROP_LIBRARY_FOLDERS, NO_VIDEOS } from "./shared";
import type { Dragged } from "./shared";
import { Thumb, VideoState } from "./VideoThumb";

type Kind = "all" | "video" | "image";
const KINDS: Kind[] = ["all", "video", "image"];
type Operation = { op: "refresh" } | { op: "link"; paths: string[] } | { op: "unlink" | "favorite"; path: string };
interface Item {
  path: string;
  name: string;
  still: boolean;
  favorite: boolean;
  offline: boolean;
}
interface View {
  folders: { path: string; offline: boolean }[];
  scopes: { path: string; name: string }[];
  items: Item[];
}

let decoding = Promise.resolve();

function LibraryTile({ item, onFavorite, busy }: { item: Item; onFavorite: () => void; busy: boolean }) {
  const t = useT();
  const [hover, setHover] = useState(false);
  const [focus, setFocus] = useState(false);
  const [preview, setPreview] = useState<VideoStrip>();
  const active = (hover || focus) && !item.offline;
  useEffect(() => {
    if (!active) return;
    let current = true;
    const timer = window.setTimeout(() => {
      decoding = decoding.then(async () => {
        if (!current) return;
        try {
          const moving = !item.still && !matchMedia("(prefers-reduced-motion: reduce)").matches;
          const { data: url, ...strip } = await invoke<VideoThumbs>("vj_library_hover", { path: item.path, moving });
          if (current) setPreview({ ...strip, url });
        } catch {
          // Keep the file draggable if the optional preview cannot be read.
        }
      });
    }, 200);
    return () => { current = false; window.clearTimeout(timer); setPreview(undefined); };
  }, [active, item.path, item.still]);
  return (
    <figure className={`vj-m${item.offline ? " busy" : ""}`} title={item.path} tabIndex={0}
      onPointerEnter={(event) => { if (event.pointerType !== "touch" && event.buttons === 0) setHover(true); }}
      onPointerLeave={() => setHover(false)}
      onFocus={(event) => { if (event.currentTarget === event.target) setFocus(true); }}
      onBlur={() => setFocus(false)}
      onPointerDown={(event) => {
        if (item.offline) return;
        setHover(false);
        startDrag(event, { [DRAG]: JSON.stringify({ paths: [item.path] } satisfies Dragged) }, item.name);
      }}>
      <Thumb strip={preview} animate={active && !item.still}>
        {item.offline && <VideoState state="offline" />}
        <button type="button" className="vj-media-star"
          aria-label={t("vj.media.favoriteAsset", { name: item.name })} aria-pressed={item.favorite}
          disabled={busy} onPointerDown={(event) => event.stopPropagation()} onClick={onFavorite}>
          <StarIcon />
        </button>
      </Thumb>
      <figcaption><Marquee>{item.name}</Marquee><span className="vj-c">{t(item.still ? "vj.media.still" : "vj.media.kind.video")}</span></figcaption>
    </figure>
  );
}

export function MediaLibrary() {
  const t = useT();
  const videos = useDoc((doc) => doc.project.videos ?? NO_VIDEOS);
  const initialVideos = useRef(videos);
  const initialization = useRef<Promise<void> | null>(null);
  const mutations = useRef(Promise.resolve());
  const section = useRef<HTMLElement>(null);
  const [view, setView] = useState<{ key: string; data: View }>();
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<Kind>("all");
  const [favorites, setFavorites] = useState(false);
  const [scope, setScope] = useState("");
  const [expanded, setExpanded] = useState(false);
  const [initialScan, setInitialScan] = useState(true);
  const [operations, setOperations] = useState<Operation[]>([]);
  const busy = initialScan || operations.length > 0;
  const scanning = initialScan || operations.some(({ op }) => op === "link" || op === "refresh");
  const [revision, setRevision] = useState(0);
  const key = JSON.stringify([query, kind, favorites, scope, revision]);

  useEffect(() => {
    let active = true;
    initialization.current ??= invoke("vj_media_library", {
      op: { op: "refresh" }, query: "", kind: "all", favorites: false, legacy: initialVideos.current,
    }).then(() => undefined, fail);
    void initialization.current.then(() => {
      if (!active) return;
      setInitialScan(false);
      return invoke<View>("vj_media_library", { op: { op: "list" }, query, kind, favorites, scope: scope || undefined });
    }).then(
      (data) => { if (active && data) setView({ key, data }); },
      (error) => { if (active) { fail(error); setView({ key, data: { folders: [], scopes: [], items: [] } }); } },
    );
    return () => { active = false; };
  }, [key, query, kind, favorites, scope]);

  const change = (op: Operation) => {
    setOperations((current) => [...current, op]);
    // A folder can be dropped while the initial scan or another folder drop is still running.
    mutations.current = mutations.current.then(async () => {
      await initialization.current;
      try {
        const { scopes } = await invoke<View>("vj_media_library", {
          op, query, kind, favorites, scope: scope || undefined, legacy: op.op === "refresh" ? videos : undefined,
        });
        setScope((current) => scopes.some((folder) => folder.path === current) ? current : "");
        setRevision((value) => value + 1);
      } catch (error) {
        fail(error);
      } finally {
        setOperations((current) => current.filter((pending) => pending !== op));
      }
    });
    return mutations.current;
  };
  const link = async () => {
    try {
      const path = await open({ directory: true });
      if (path) await change({ op: "link", paths: [path] });
    } catch (error) { fail(error); }
  };
  const linkDropped = useEffectEvent((event: Event) => {
    const paths = (event as CustomEvent<string[]>).detail;
    if (paths.length > 0) void change({ op: "link", paths });
  });
  useEffect(() => {
    const target = section.current;
    const drop = (event: Event) => linkDropped(event);
    target?.addEventListener(DROP_LIBRARY_FOLDERS, drop);
    return () => target?.removeEventListener(DROP_LIBRARY_FOLDERS, drop);
  }, []);
  const pending = view?.key !== key;
  const folders = view?.data.folders ?? [];
  const scopes = view?.data.scopes ?? [];
  const items = pending ? [] : view?.data.items ?? [];
  return (
    <section className={`vj-library${expanded ? " expanded" : ""}`} aria-label={t("vj.library.title")}
      data-drop-library ref={section}>
      <header className="vj-ph vj-media-tools">
        <input type="search" className="vj-input vj-media-search" value={query} aria-label={t("vj.media.search")}
          placeholder={t("vj.media.search")} onChange={(event) => setQuery(event.target.value)} />
        {scopes.length > 0 && <Select className="vj-input vj-library-scope" aria-label={t("vj.library.folder")}
          value={scope} onChange={setScope}>
          <option value="">{t("vj.library.allFolders")}</option>
          {scopes.map((folder) => <option key={folder.path} value={folder.path}>{folder.name}</option>)}
        </Select>}
        <div className="vj-tools">
          <Segments options={KINDS} value={kind} label={(o) => t(`vj.media.kind.${o}`)} onPick={setKind} />
          <button type="button" className={`vj-tb${favorites ? " on" : ""}`} title={t("vj.media.favorites")}
            aria-label={t("vj.media.favorites")} aria-pressed={favorites} onClick={() => setFavorites(!favorites)}><StarIcon /></button>
          <button type="button" className="vj-tb" disabled={busy} onClick={() => void link()}>{t("vj.library.link")}</button>
          <button type="button" className="vj-tb" disabled={busy} onClick={() => void change({ op: "refresh" })}>{t("vj.library.refresh")}</button>
          <button type="button" className="vj-tb" aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
            {t(expanded ? "vj.library.shrink" : "vj.library.expand")}
          </button>
        </div>
      </header>
      {folders.length > 0 && <ul className="vj-library-folders">
        {folders.map((folder) => <li key={folder.path} title={folder.path}>
          <Marquee>{folder.path}</Marquee>
          {folder.offline && <span className="vj-library-offline">{t("vj.state.offline")}</span>}
          <button type="button" className="vj-tb" disabled={busy} aria-label={t("vj.library.unlink", { name: folder.path })}
            onClick={() => void change({ op: "unlink", path: folder.path })}><CloseIcon /></button>
        </li>)}
      </ul>}
      <div role="status">{scanning && <p className="vj-empty">{t("vj.library.scanning")}</p>}</div>
      <div className="vj-pb" aria-busy={pending || busy}>
        {scanning && items.length === 0 ? null
          : pending ? <p className="vj-empty">{t("vj.media.searching")}</p>
          : items.length === 0 ? <p className="vj-empty">{t(folders.length ? "vj.media.none" : "vj.library.empty")}</p>
            : <div className="vj-mg">{items.map((item) => <LibraryTile key={item.path} item={item} busy={busy}
              onFavorite={() => void change({ op: "favorite", path: item.path })} />)}</div>}
      </div>
    </section>
  );
}
