import { useEffect, useRef, useState } from "react";
import { emitTo, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import symbol from "../assets/fxtc-symbol.svg";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { UnsavedDialog } from "../components/UnsavedDialog";
import { WindowControls, hasNativeWindow } from "../components/WindowControls";
import { I18nProvider, useT } from "../i18n";
import { graphPresetLabel } from "../vj/generators";
import { GraphCanvas, nodeLabel } from "./GraphCanvas";
import { GraphInspector } from "./GraphInspector";
import {
  graphActivate, graphActive, graphCatalog, graphCopyPreset, graphDeactivate, graphExport, graphImport, graphKinds,
  graphPatches, graphPreview, graphProject, graphRemove, graphSave, graphTemplate,
} from "./api";
import type { GraphKind, GraphNodeType, GraphPatch } from "./api";
import { picture } from "../vj/picture";
import "./graph.css";

interface Draft {
  patch: GraphPatch;
  base: GraphPatch | null;
  projectId: string | null;
  past: GraphPatch[];
  future: GraphPatch[];
}

interface Library {
  id: string | null;
  patches: GraphPatch[];
  active: Partial<Record<GraphKind, string>>;
}

type Action = () => void | Promise<void>;
type HistoryDirection = "undo" | "redo";
interface LeaveRequest {
  next: Action;
  cancel?: Action;
}

const patchDraft = (patch: GraphPatch, base: GraphPatch | null, projectId: string | null): Draft =>
  ({ patch, base, projectId, past: [], future: [] });
const HISTORY_LIMIT = 200;

export function GraphEditor() {
  const t = useT();
  const [library, setLibrary] = useState<Library | null>(null);
  const [types, setTypes] = useState<Map<string, GraphNodeType>>(new Map());
  const [presets, setPresets] = useState<GraphPatch[]>([]);
  const [presetId, setPresetId] = useState("");
  const [draft, setDraft] = useState<Draft | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [template, setTemplate] = useState<GraphKind>("generator");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [leave, setLeave] = useState<LeaveRequest | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [preview, setPreview] = useState<{ patch: GraphPatch; image: ImageData } | null>(null);
  const close = useRef<Action>(() => undefined);
  const closeRequest = useRef<(id: string) => void>(() => undefined);
  const history = useRef<(direction: HistoryDirection) => void>(() => undefined);
  const working = useRef(false);
  const canvas = useRef<HTMLDivElement>(null);
  const monitor = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    let disposed = false;
    let request = 0;
    const refresh = async () => {
      const version = ++request;
      try {
        const id = await graphProject();
        const [patches, active] = id ? await Promise.all([graphPatches(), graphActive()]) : [[], {}] as const;
        if (disposed || version !== request) return;
        setLibrary({ id, patches: [...patches], active });
      } catch (err) {
        if (!disposed && version === request) setError(String(err));
      }
    };
    const subscriptions = [
      listen("graph-patches-changed", () => void refresh()),
      listen("graph-project-loaded", () => void refresh()),
      listen<{ id: string }>("graph-close-request", ({ payload }) => closeRequest.current(payload.id)),
      getCurrentWindow().onCloseRequested((event) => {
        event.preventDefault();
        void close.current();
      }),
    ];
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.altKey || event.isComposing || !(event.ctrlKey || event.metaKey)) return;
      if (event.target instanceof HTMLInputElement && event.target.type === "search") return;
      const key = event.key.toLowerCase();
      if (key !== "z" && key !== "y") return;
      event.preventDefault();
      history.current(key === "y" || event.shiftKey ? "redo" : "undo");
    };
    window.addEventListener("keydown", onKeyDown);
    void Promise.allSettled(subscriptions).then(refresh);
    void graphCatalog().then(({ nodes, presets }) => {
      if (disposed) return;
      setTypes(new Map(nodes.map((node) => [node.kind, node])));
      setPresets(presets);
    }).catch((err) => { if (!disposed) setError(String(err)); });
    return () => {
      disposed = true;
      window.removeEventListener("keydown", onKeyDown);
      subscriptions.forEach((listening) => void listening.then((unlisten) => unlisten(), () => undefined));
    };
  }, []);

  let current = draft;
  if (draft?.base && draft.patch === draft.base) {
    const latest = library?.id === draft.projectId
      ? library.patches.find((item) => item.id === draft.patch.id) : undefined;
    if (!latest) current = null;
    else if (JSON.stringify(latest) !== JSON.stringify(draft.base)) {
      current = patchDraft(latest, latest, draft.projectId);
    }
  }
  const patch = current?.patch;
  const dirty = !!current && current.patch !== current.base;
  const node = patch?.nodes.find((item) => item.id === selected);
  const active = patch && library?.active[patch.kind] === patch.id;
  const canSave = !!library?.id && !!current && (current.projectId === null || current.projectId === library.id);

  async function run(action: Action) {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (err) {
      setError(String(err));
    } finally {
      working.current = false;
      setBusy(false);
    }
  }

  function openDraft(next: Draft | null) {
    setDraft(next);
    setSelected(next?.patch.output ?? null);
    setQuery("");
    setError("");
  }

  function protect(action: Action) {
    if (working.current) return;
    if (dirty) setLeave({ next: action });
    else void run(action);
  }

  useEffect(() => {
    history.current = stepHistory;
    close.current = () => protect(() => getCurrentWindow().destroy());
    closeRequest.current = (id) => {
      const respond = (safe: boolean | null) => emitTo("main", "graph-close-response", { id, safe });
      if (working.current || leave) {
        void respond(false);
      } else if (dirty) {
        void respond(null);
        const window = getCurrentWindow();
        void window.unminimize().then(() => window.setFocus()).catch(() => undefined);
        setLeave({
          next: () => respond(true),
          cancel: () => respond(false),
        });
      } else {
        void respond(true);
      }
    };
  });

  useEffect(() => {
    if (preview && monitor.current) monitor.current.getContext("2d")?.putImageData(preview.image, 0, 0);
  }, [preview, patch]);

  function update(changes: Partial<GraphPatch>) {
    if (!current || working.current) return;
    setDraft({
      ...current,
      patch: { ...current.patch, ...changes },
      past: [...current.past, current.patch].slice(-HISTORY_LIMIT),
      future: [],
    });
    setError("");
  }

  function stepHistory(direction: HistoryDirection) {
    if (!current || working.current || leave || confirmDelete) return;
    const { past, future, patch } = current;
    const next = direction === "undo" ? past[past.length - 1] : future[0];
    if (!next) return;
    setDraft(direction === "undo"
      ? { ...current, patch: next, past: past.slice(0, -1), future: [patch, ...future] }
      : { ...current, patch: next, past: [...past, patch], future: future.slice(1) });
    setError("");
  }

  async function apply() {
    if (!current || !library?.id || !canSave) return false;
    const applied = await graphSave(current.patch, current.base, library.id);
    setLibrary((previous) => {
      if (previous?.id !== library.id) return previous;
      const patches = previous.patches.some((item) => item.id === applied.id)
        ? previous.patches.map((item) => item.id === applied.id ? applied : item)
        : [...previous.patches, applied];
      return { ...previous, patches };
    });
    setDraft({ ...current, patch: applied, base: applied, projectId: library.id });
    return true;
  }

  function addNode(kind: string) {
    if (!patch) return;
    const viewport = canvas.current?.querySelector(".graph-board");
    const x = (viewport?.scrollLeft ?? 0) + 42;
    const y = (viewport?.scrollTop ?? 0) + 42;
    const offset = patch.nodes.filter((item) => Math.abs(item.x - x) < 85 && Math.abs(item.y - y) < 100).length * 36;
    const id = crypto.randomUUID();
    update({ nodes: [...patch.nodes, { id, kind, x: x + offset, y: y + offset, values: {} }] });
    setSelected(id);
  }

  const filter = { name: t("graph.exportFilter"), extensions: ["flxgraph"] };
  const catalog = [...types.values()].filter(({ kind, patchKinds }) =>
    patch && (!patchKinds?.length || patchKinds.includes(patch.kind))
    && nodeLabel(t, kind).toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));

  return (
    <main className="graph-editor" aria-labelledby="graph-title">
      <header className="menubar graph-titlebar" data-tauri-drag-region>
        <div className="menubar-start" data-tauri-drag-region>
          <img src={symbol} alt="" draggable={false} data-tauri-drag-region />
          <h1 id="graph-title" data-tauri-drag-region>{t("graph.windowTitle")}</h1>
        </div>
        <div className="menubar-end" data-tauri-drag-region>
          {hasNativeWindow() ? <WindowControls /> : null}
        </div>
      </header>
      {patch && current && (
        <div className="graph-editor-bar">
          <input className="graph-name" aria-label={t("graph.name")} value={patch.name} disabled={busy}
            onChange={(event) => update({ name: event.currentTarget.value })} />
          <span className="graph-kind">{t(`graph.${patch.kind}`)}</span>
          <span className="graph-save-state" role="status">{t(dirty ? "graph.unsaved" : "graph.saved")}</span>
          <button className="button" type="button" disabled={busy || !current.past.length}
            aria-keyshortcuts="Control+Z Meta+Z" onClick={() => stepHistory("undo")}>{t("menu.undo")}</button>
          <button className="button" type="button" disabled={busy || !current.future.length}
            aria-keyshortcuts="Control+Shift+Z Meta+Shift+Z Control+Y Meta+Y" onClick={() => stepHistory("redo")}>{t("menu.redo")}</button>
          <button className="button primary" type="button" disabled={busy || !canSave || !dirty}
            onClick={() => void run(async () => { await apply(); })}>{t("graph.save")}</button>
        </div>
      )}
      <div className="graph-layout">
        <aside className="graph-library">
          <section aria-labelledby="graph-library-title">
            <h2 id="graph-library-title">{t("graph.library")}</h2>
            {!library && !error && <p role="status">{t("graph.loading")}</p>}
            {library?.id === null && <p>{t("graph.projectMissing")}</p>}
            <div className="graph-patches">
              {library?.patches.map((item) => (
                <button type="button" key={item.id} aria-pressed={patch?.id === item.id}
                  onClick={() => { if (patch?.id !== item.id) protect(() => openDraft(patchDraft(item, item, library.id))); }}>
                  <span>{item.name}</span>
                  <small>{t(`graph.${item.kind}`)}
                    {library.active[item.kind] === item.id && <> · {t("graph.active")}</>}</small>
                </button>
              ))}
            </div>
            <div className="graph-library-actions">
              <select aria-label={t("graph.chooseTemplate")} value={template} disabled={busy}
                onChange={(event) => setTemplate(event.currentTarget.value as GraphKind)}>
                {graphKinds.map((kind) => <option key={kind} value={kind}>{t(`graph.${kind}`)}</option>)}
              </select>
              <button className="button" type="button" disabled={busy} onClick={() => protect(async () => {
                const item = await graphTemplate(template);
                openDraft(patchDraft({ ...item, name: t(`graph.${template}`) }, null, library?.id ?? null));
              })}>{t("graph.new")}</button>
              <button className="button" type="button" disabled={busy} onClick={() => protect(async () => {
                const path = await open({ multiple: false, filters: [filter] });
                if (path) openDraft(patchDraft(await graphImport(path), null, library?.id ?? null));
              })}>{t("graph.import")}</button>
            </div>
          </section>
          {presets.length > 0 && (
            <section aria-labelledby="graph-preset-title">
              <h2 id="graph-preset-title">{t("graph.builtInPresets")}</h2>
              <div className="graph-library-actions">
                <select aria-labelledby="graph-preset-title" value={presetId} disabled={busy}
                  onChange={(event) => setPresetId(event.currentTarget.value)}>
                  <option value="" disabled>{t("graph.choosePreset")}</option>
                  {presets.map(({ id, name }) => <option key={id} value={id}>{graphPresetLabel(t, id) ?? name}</option>)}
                </select>
                <button className="button" type="button" disabled={busy || !presetId} onClick={() => protect(async () => {
                  const item = await graphCopyPreset(presetId);
                  const name = graphPresetLabel(t, presetId) ?? item.name;
                  openDraft(patchDraft({ ...item, name: t("graph.copyName", { name }) }, null, library?.id ?? null));
                })}>{t("graph.editCopy")}</button>
              </div>
            </section>
          )}
          {patch && (
            <section aria-labelledby="graph-catalog-title">
              <h2 id="graph-catalog-title">{t("graph.addNode")}</h2>
              <input type="search" aria-label={t("graph.search")} placeholder={t("graph.search")} value={query}
                onChange={(event) => setQuery(event.currentTarget.value)} />
              {catalog.length ? <ul className="graph-catalog">
                {catalog.map(({ kind }) => <li key={kind}>
                  <button type="button" className="button" disabled={busy} onClick={() => addNode(kind)}>
                    {nodeLabel(t, kind)}
                  </button>
                </li>)}
              </ul> : <p>{t("graph.noNodes")}</p>}
            </section>
          )}
        </aside>
        <div className="graph-workspace" ref={canvas}>
          {patch && current ? (
            <>
              <GraphCanvas key={patch.id} patch={patch} types={types} selected={selected} select={setSelected}
                move={(id, x, y) => { if (!working.current) update({ nodes: patch.nodes.map((item) => item.id === id ? { ...item, x, y } : item) }); }}
                connect={(edge) => { if (!working.current) update({ edges: [...patch.edges.filter((item) => item.to !== edge.to || item.input !== edge.input), edge] }); }} />
              <footer className="graph-patch-bar">
                {current.projectId && !canSave && <p role="status">{t("graph.projectChanged")}</p>}
                <div className="graph-actions">
                  <button className="button" type="button" disabled={busy} onClick={() => void run(async () => {
                    const path = await save({ defaultPath: "graph.flxgraph", filters: [filter] });
                    if (path) await graphExport(path, patch);
                  })}>{t("graph.export")}</button>
                  {current.base && (
                    <>
                      {patch.kind === "mixer" && <button className="button" type="button" disabled={busy || !canSave || dirty}
                        onClick={() => void run(async () => {
                          if (!library?.id) return;
                          if (active) await graphDeactivate(patch.kind, library.id);
                          else await graphActivate(patch.id, library.id);
                        })}>{t(active ? "graph.deactivate" : "graph.activate")}</button>}
                      <button className="button danger" type="button" disabled={busy || !canSave || dirty}
                        onClick={() => setConfirmDelete(true)}>{t("graph.delete")}</button>
                    </>
                  )}
                </div>
              </footer>
            </>
          ) : <p className="graph-empty">{t("graph.empty")}</p>}
        </div>
        {patch && (
          <aside className="graph-inspector">
            {patch.kind === "generator" && (
              <label className="graph-field graph-duration">
                <span>{t("graph.duration")}</span>
                <input type="number" step="any" value={patch.duration || ""} disabled={busy}
                  onChange={(event) => update({ duration: event.currentTarget.valueAsNumber || 0 })} />
              </label>
            )}
            <GraphInspector patch={patch} node={node} definition={node && types.get(node.kind)}
              setValue={(port, value) => {
                if (!node || working.current) return;
                const values = { ...node.values };
                if (value === undefined) delete values[port];
                else values[port] = value;
                update({ nodes: patch.nodes.map((item) => item.id === node.id ? { ...item, values } : item) });
              }}
              disconnect={(edge) => { if (!working.current) update({ edges: patch.edges.filter((item) => item !== edge) }); }}
              makeOutput={() => { if (node && !working.current) update({ output: node.id }); }}
              removeNode={() => {
                if (!node || working.current) return;
                update({
                  nodes: patch.nodes.filter((item) => item.id !== node.id),
                  edges: patch.edges.filter((item) => item.to !== node.id && item.from !== node.id),
                  output: patch.output === node.id ? "" : patch.output,
                });
                setSelected(null);
              }} />
            <section className="graph-preview" aria-labelledby="graph-preview-title">
              <h2 id="graph-preview-title">{t("graph.preview")}</h2>
              <div className="graph-monitor">
                {preview && preview.patch === patch
                  ? <canvas ref={monitor} width={preview.image.width} height={preview.image.height}
                    aria-label={t("graph.preview")} role="img" />
                  : <p>{t("graph.previewEmpty")}</p>}
              </div>
              {patch.kind !== "generator" && <p>{t("graph.previewInputs")}</p>}
              <button type="button" className="button" disabled={busy} onClick={() => void run(async () => {
                const image = picture(await graphPreview(patch));
                if (!image) throw new Error(t("graph.previewError"));
                setPreview({ patch, image });
              })}>{t("graph.refreshPreview")}</button>
            </section>
          </aside>
        )}
      </div>
      {error && <div className="graph-error" role="alert"><strong>{t("graph.operationError")}</strong> {error}</div>}
      <UnsavedDialog name={patch?.name || t("graph.new")} open={!!leave} saveDisabled={!canSave} saveLabel={t("graph.save")}
        onCancel={() => { void leave?.cancel?.(); setLeave(null); }}
        onDiscard={() => {
          const next = leave?.next;
          setLeave(null);
          if (next) void run(next);
        }}
        onSave={() => {
          const request = leave;
          setLeave(null);
          if (request && canSave) void run(async () => {
            try {
              if (await apply()) await request.next();
              else await request.cancel?.();
            } catch (err) {
              await request.cancel?.();
              throw err;
            }
          });
        }} />
      <ConfirmDialog open={confirmDelete} title={t("graph.delete")} body={t("graph.deleteBody")}
        detail={patch?.name} confirmLabel={t("graph.delete")} onCancel={() => setConfirmDelete(false)}
        onConfirm={() => {
          setConfirmDelete(false);
          if (!current?.base || !library?.id) return;
          const { base } = current;
          void run(async () => { await graphRemove(base.id, base, library.id!); openDraft(null); });
        }} />
    </main>
  );
}

export default function GraphWindow() {
  return <I18nProvider><GraphEditor /></I18nProvider>;
}
