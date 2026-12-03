import { Fragment, useEffect, useRef, useState } from "react";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import { emitTo, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import symbol from "../assets/xhape-symbol.svg";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { MenuHost } from "../components/Menu";
import { UnsavedDialog } from "../components/UnsavedDialog";
import { WindowControls, hasNativeWindow } from "../components/WindowControls";
import { I18nProvider, useT } from "../i18n";
import { graphPresetLabel } from "../vj/generators";
import { GraphCanvas, categoryLabel, nodeLabel } from "./GraphCanvas";
import type { GraphCanvasHandle } from "./GraphCanvas";
import { GraphGroupInspector } from "./GraphGroupInspector";
import { GraphInspector } from "./GraphInspector";
import { GraphPreview } from "./GraphPreview";
import {
  graphActivate, graphActive, graphCanvasEdit, graphCatalog, graphCopyPreset, graphDeactivate, graphExport, graphImport, graphKinds,
  graphConnectable, graphMacroRemove, graphMacroRename, graphMacroSave, graphMacros, graphPatches, graphProject, graphRemove, graphSave, graphTemplate,
} from "./api";
import type { GraphCanvasEdit, GraphClipboard, GraphKind, GraphMacro, GraphNodeType, GraphPatch } from "./api";
import { useScopeView } from "./scopeView";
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
  const [defaultShader, setDefaultShader] = useState("");
  const [draft, setDraft] = useState<Draft | null>(null);
  const [selection, setSelected] = useState<string[]>([]);
  const [clipboard, setClipboard] = useState<GraphClipboard | null>(null);
  const [query, setQuery] = useState("");
  const [template, setTemplate] = useState<GraphKind>("generator");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [leave, setLeave] = useState<LeaveRequest | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [macros, setMacros] = useState<GraphMacro[]>([]);
  const [macroToDelete, setMacroToDelete] = useState<GraphMacro | null>(null);
  /** The subgraph being edited, and the graph it is of (a different graph always starts at the top level). */
  const [inside, setInside] = useState<{ patch: string; group: string } | null>(null);
  /** Whether the canvas was just entered or left, so it takes the keyboard focus. */
  const navigated = useRef(false);
  const close = useRef<Action>(() => undefined);
  const closeRequest = useRef<(id: string) => void>(() => undefined);
  const history = useRef<(direction: HistoryDirection) => void>(() => undefined);
  const working = useRef(false);
  const canvas = useRef<GraphCanvasHandle>(null);
  /** The gesture the last edit belonged to (a scrub of one value), so the next of its changes are not new steps of history. */
  const gesture = useRef<string | null>(null);
  const [previewing, setPreviewing] = useState(true);
  const [showInput, setShowInput] = useState(false);

  useEffect(() => {
    let disposed = false;
    let request = 0;
    const refresh = async () => {
      const version = ++request;
      try {
        const id = await graphProject();
        const [patches, active, found] = id ? await Promise.all([graphPatches(), graphActive(), graphMacros()]) : [[], {}, []] as const;
        if (disposed || version !== request) return;
        setLibrary({ id, patches: [...patches], active });
        setMacros([...(found ?? [])]);
      } catch (err) {
        if (!disposed && version === request) setError(String(err));
      }
    };
    const subscriptions = [
      listen("graph-patches-changed", () => void refresh()),
      listen("graph-project-loaded", () => void refresh()),
      listen<GraphMacro[]>("graph-macros-changed", ({ payload }) => setMacros(payload ?? [])),
      listen<{ id: string }>("graph-close-request", ({ payload }) => closeRequest.current(payload.id)),
      getCurrentWindow().onCloseRequested((event) => {
        event.preventDefault();
        void close.current();
      }),
    ];
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.altKey || event.isComposing || !(event.ctrlKey || event.metaKey)) return;
      if ((event.target instanceof HTMLInputElement && event.target.type === "search") || event.target instanceof HTMLTextAreaElement) return;
      const key = event.key.toLowerCase();
      if (key !== "z" && key !== "y") return;
      event.preventDefault();
      history.current(key === "y" || event.shiftKey ? "redo" : "undo");
    };
    window.addEventListener("keydown", onKeyDown);
    void Promise.allSettled(subscriptions).then(refresh);
    void graphCatalog().then(({ nodes, presets, mixerPresets, effectPresets, defaultShader }) => {
      if (disposed) return;
      setDefaultShader(defaultShader);
      setTypes(new Map(nodes.map((node) => [node.kind, node])));
      setPresets([...presets, ...(mixerPresets ?? []), ...(effectPresets ?? [])]);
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
  const selected = selection.filter((id) =>
    patch?.nodes.some((node) => node.id === id) || patch?.comments?.some((comment) => comment.id === id)
    || patch?.groups?.some((group) => group.id === id));
  const scope = (inside?.patch === patch?.id && patch?.groups?.find((group) => group.id === inside?.group)?.id) || null;
  const view = useScopeView(patch, scope, macros);
  const selectedGroups = selected.filter((id) => patch?.groups?.some((group) => group.id === id));
  const group = selected.length === 1 ? patch?.groups?.find((item) => item.id === selected[0]) : undefined;
  const node = selected.length === 1 ? patch?.nodes.find((item) => item.id === selected[0]) : undefined;
  const comment = selected.length === 1 ? patch?.comments?.find((item) => item.id === selected[0]) : undefined;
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
      // A shader the GPU would not keep up with: the backend gives the numbers, the words are ours.
      const slow = /shader too slow \((\d+) ms a frame at (\d+x\d+), limit (\d+) ms\)/.exec(String(err));
      setError(slow ? t("graph.tooSlow", { ms: slow[1], size: slow[2], limit: slow[3] }) : String(err));
    } finally {
      working.current = false;
      setBusy(false);
    }
  }

  function openDraft(next: Draft | null) {
    setDraft(next);
    setSelected(next?.patch.output ? [next.patch.output] : []);
    setQuery("");
    setError("");
    setPreviewing(true);
    setShowInput(false);
    navigated.current = false;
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

  function update(changes: Partial<GraphPatch>, source = working.current ? null : current, merge?: string) {
    if (!source) return;
    const joined = merge !== undefined && gesture.current === merge && source.past.length > 0;
    gesture.current = merge ?? null;
    setDraft({
      ...source,
      patch: { ...source.patch, ...changes },
      past: joined ? source.past : [...source.past, source.patch].slice(-HISTORY_LIMIT),
      future: [],
    });
    setError("");
  }

  function stepHistory(direction: HistoryDirection) {
    if (!current || working.current || leave || confirmDelete) return;
    const { past, future, patch } = current;
    const next = direction === "undo" ? past[past.length - 1] : future[0];
    if (!next) return;
    gesture.current = null;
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
    const { x, y } = canvas.current?.insertionPoint() ?? { x: 42, y: 42 };
    const offset = patch.nodes.filter((item) => Math.abs(item.x - x) < 85 && Math.abs(item.y - y) < 100).length * 36;
    editCanvas({ type: "add", kind, x: x + offset, y: y + offset }, []);
  }

  /** Sets (or, as `undefined`, clears) the value of a node's input; the changes of one `gesture` are one step of history. */
  function setNodeValue(id: string, port: string, value: number | undefined, merge?: number) {
    const target = patch?.nodes.find((item) => item.id === id);
    if (!patch || !target || working.current) return;
    const values = { ...target.values };
    const exposed = patch.exposed?.some((field) => field.node === id && field.input === port);
    if (value === undefined && !exposed) delete values[port];
    else values[port] = value ?? types.get(target.kind)?.inputs.find((input) => input.name === port)?.default ?? 0;
    update({ nodes: patch.nodes.map((item) => item.id === id ? { ...item, values } : item) }, undefined,
      merge === undefined ? undefined : `${id}:${port}:${merge}`);
  }

  function editCanvas(edit: GraphCanvasEdit, ids = selected) {
    if (!current || leave || confirmDelete) return;
    void run(async () => {
      const result = await graphCanvasEdit(current.patch, ids, edit, scope);
      if (result.patch) {
        if (JSON.stringify(result.patch) !== JSON.stringify(current.patch)) update(result.patch, current);
        setSelected(result.selected);
      }
      if (result.clipboard) setClipboard(result.clipboard);
    });
  }

  function enter(id: string) {
    if (!patch) return;
    navigated.current = true;
    setError("");
    setInside({ patch: patch.id, group: id });
    setSelected([]);
  }

  function goBack() {
    navigated.current = true;
    setError("");
    setInside(null);
    setSelected(scope ? [scope] : []);
  }

  function groupSelection() {
    if (scope === null && selected.length) editCanvas({ type: "group", name: t("graph.subgraph") });
  }

  function ungroupSelection() {
    if (scope === null && selectedGroups.length) editCanvas({ type: "ungroup" });
  }

  /** What Save as macro and Update macro do: the library changes in the project, and the draft answers with its copies brought up to date. */
  function saveMacro(id: string, name: string) {
    const draftNow = current;
    if (!draftNow || !library?.id || !canSave) return;
    void run(async () => {
      const saved = await graphMacroSave(draftNow.patch, id, name, library.id!);
      setMacros(saved.macros);
      if (JSON.stringify(saved.patch) !== JSON.stringify(draftNow.patch)) update(saved.patch, draftNow);
    });
  }

  function insertMacro(id: string) {
    const point = canvas.current?.insertionPoint() ?? { x: 42, y: 42 };
    editCanvas({ type: "insertMacro", macro: id, ...point }, []);
  }

  function pasteSelection() {
    if (!clipboard) return;
    const point = canvas.current?.insertionPoint() ?? { x: 42, y: 42 };
    editCanvas({ type: "paste", clipboard, ...point });
  }

  function canvasShortcuts(event: ReactKeyboardEvent) {
    if (event.defaultPrevented || event.altKey || event.nativeEvent.isComposing ||
      (event.target as HTMLElement).closest("input, textarea, select, [contenteditable]")) return;
    const key = event.key.toLowerCase();
    const modifier = event.ctrlKey || event.metaKey;
    if (!modifier && key === "delete" && selected.length) editCanvas({ type: "delete" });
    else if (modifier && key === "a" && patch) {
      setSelected(view && scope === null ? [...view.nodes, ...view.groups.map(({ id }) => id), ...(patch.comments ?? []).map(({ id }) => id)]
        : view ? view.nodes : []);
    } else if (modifier && key === "c" && selected.length) editCanvas({ type: "copy" });
    else if (modifier && key === "v" && clipboard) pasteSelection();
    else if (modifier && key === "d" && selected.length) editCanvas({ type: "duplicate" });
    else if (modifier && key === "g") { if (event.shiftKey) ungroupSelection(); else groupSelection(); }
    else return;
    event.preventDefault();
  }

  const filter = { name: t("graph.exportFilter"), extensions: ["xhapegraph"] };
  const importFilter = { name: t("graph.importFilter"), extensions: ["xhapegraph", "fs", "frag", "isf"] };
  const catalog = [...types.values()].filter(({ kind, patchKinds }) =>
    patch && (!patchKinds?.length || patchKinds.includes(patch.kind))
    && nodeLabel(t, kind).toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));

  const foundMacros = patch ? macros.filter(({ name }) => name.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase())) : [];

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
                const path = await open({ multiple: false, filters: [importFilter] });
                if (path) openDraft(patchDraft(await graphImport(path), null, library?.id ?? null));
              })}>{t("graph.import")}</button>
            </div>
          </section>
          {library?.id && (
            <section aria-labelledby="graph-macros-title">
              <h2 id="graph-macros-title">{t("graph.macros")}</h2>
              {macros.length ? (
                <ul className="graph-macros">
                  {macros.map((item) => (
                    <li key={item.id}>
                      <input aria-label={t("graph.macroName")} defaultValue={item.name} key={item.name} maxLength={128} disabled={busy}
                        onBlur={(event) => {
                          const name = event.currentTarget.value.trim();
                          if (!name) event.currentTarget.value = item.name;
                          else if (name !== item.name) void run(async () => setMacros(await graphMacroRename(item.id, name, library.id!)));
                        }}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") event.currentTarget.blur();
                          else if (event.key === "Escape") { event.currentTarget.value = item.name; event.currentTarget.blur(); }
                        }} />
                      <button type="button" className="button danger" disabled={busy}
                        aria-label={`${t("graph.deleteMacro")}: ${item.name}`} onClick={() => setMacroToDelete(item)}>{t("graph.deleteMacro")}</button>
                    </li>
                  ))}
                </ul>
              ) : <p>{t("graph.macrosEmpty")}</p>}
            </section>
          )}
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
              {catalog.length || foundMacros.length ? <ul className="graph-catalog">
                {catalog.map(({ kind, category }, index) => <Fragment key={kind}>
                  {category !== catalog[index - 1]?.category && <li role="presentation" className="graph-catalog-group">{categoryLabel(t, category)}</li>}
                  <li>
                    <button type="button" className="button" disabled={busy} onClick={() => addNode(kind)}>
                      {nodeLabel(t, kind)}
                    </button>
                  </li>
                </Fragment>)}
                {foundMacros.length > 0 && <li role="presentation" className="graph-catalog-group">{t("graph.macros")}</li>}
                {foundMacros.map((item) => <li key={item.id}>
                  <button type="button" className="button" disabled={busy || scope !== null} onClick={() => insertMacro(item.id)}>{item.name}</button>
                </li>)}
              </ul> : <p>{t("graph.noNodes")}</p>}
            </section>
          )}
        </aside>
        <div className="graph-workspace" onKeyDown={canvasShortcuts}>
          {patch && current ? (
            <>
              <div className="graph-edit-tools" role="group" aria-label={t("graph.editTools")}>
                <button type="button" className="button" disabled={busy || !selected.length}
                  aria-keyshortcuts="Control+C Meta+C" onClick={() => editCanvas({ type: "copy" })}>{t("graph.copySelection")}</button>
                <button type="button" className="button" disabled={busy || !clipboard}
                  aria-keyshortcuts="Control+V Meta+V" onClick={pasteSelection}>{t("graph.pasteSelection")}</button>
                <button type="button" className="button" disabled={busy || !selected.length}
                  aria-keyshortcuts="Control+D Meta+D" onClick={() => editCanvas({ type: "duplicate" })}>{t("graph.duplicateSelection")}</button>
                <button type="button" className="button" disabled={busy || scope !== null || !selected.length}
                  aria-keyshortcuts="Control+G Meta+G" onClick={groupSelection}>{t("graph.group")}</button>
                <button type="button" className="button" disabled={busy || scope !== null || !selectedGroups.length}
                  aria-keyshortcuts="Control+Shift+G Meta+Shift+G" onClick={ungroupSelection}>{t("graph.ungroup")}</button>
                <button type="button" className="button" disabled={busy || selected.length < 2}
                  onClick={() => editCanvas({ type: "align", vertical: true })}>{t("graph.alignLeft")}</button>
                <button type="button" className="button" disabled={busy || selected.length < 2}
                  onClick={() => editCanvas({ type: "align", vertical: false })}>{t("graph.alignTop")}</button>
                <button type="button" className="button" disabled={busy || !selected.length}
                  aria-keyshortcuts="Delete" onClick={() => editCanvas({ type: "delete" })}>{t("graph.deleteSelection")}</button>
                <button type="button" className="button" disabled={busy || scope !== null} onClick={() => {
                  const point = canvas.current?.insertionPoint() ?? { x: 42, y: 42 };
                  editCanvas({ type: "addComment", ...point });
                }}>{t("graph.addComment")}</button>
              </div>
              {scope !== null && (
                <nav className="graph-path" aria-label={t("graph.path")}>
                  <button type="button" className="button" onClick={goBack}>{t("graph.pathRoot")}</button>
                  <span aria-hidden="true">›</span>
                  <span aria-current="page">{patch.groups?.find((item) => item.id === scope)?.name}</span>
                </nav>
              )}
              <GraphCanvas key={`${patch.id}:${scope ?? ""}`} ref={canvas} patch={patch} view={view} scope={scope}
                open={enter} back={goBack} autoFocus={navigated.current} types={types} selected={selected} select={setSelected}
                move={(ids, dx, dy) => editCanvas({ type: "move", dx, dy }, ids)}
                connect={(edge) => { if (!working.current) update({
                  edges: [...patch.edges.filter((item) => item.to !== edge.to || item.input !== edge.input), edge],
                  exposed: patch.exposed?.filter((field) => field.node !== edge.to || field.input !== edge.input),
                }); }}
                disconnect={(edge) => editCanvas({ type: "disconnect", node: edge.to, input: edge.input })}
                reconnect={(edge, toNode, toInput) => editCanvas({ type: "reconnect", node: edge.to, input: edge.input, toNode, toInput })}
                connectable={(from) => graphConnectable(patch, from)}
                addConnected={(kind, from, x, y) => editCanvas({ type: "addConnected", kind, from, x, y })}
                setValue={setNodeValue} live={previewing} showInput={showInput} />
              <footer className="graph-patch-bar">
                {current.projectId && !canSave && <p role="status">{t("graph.projectChanged")}</p>}
                <div className="graph-actions">
                  <button className="button" type="button" disabled={busy} onClick={() => void run(async () => {
                    const path = await save({ defaultPath: "graph.xhapegraph", filters: [filter] });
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
            {comment ? (
              <label className="graph-field graph-comment-field">
                <span>{t("graph.comment")}</span>
                <textarea value={comment.text} maxLength={1024} disabled={busy}
                  onChange={(event) => {
                    const text = event.currentTarget.value;
                    update({ comments: patch.comments?.map((item) => item.id === comment.id ? { ...item, text } : item) });
                  }} />
              </label>
            ) : selected.length > 1 ? <p role="status">{t("graph.selectionCount", { count: selected.length })}</p> : group ? (
              <GraphGroupInspector key={group.id} group={group} macro={view?.groups.find(({ id }) => id === group.id)?.macro ?? null}
                busy={busy} canSave={canSave}
                rename={(name) => editCanvas({ type: "renameGroup", group: group.id, name })}
                open={() => enter(group.id)}
                ungroup={ungroupSelection}
                saveMacro={(name) => saveMacro(group.id, name)}
                unlink={() => editCanvas({ type: "unlink", group: group.id })} />
            ) : (
            <GraphInspector patch={patch} node={node} definition={node && types.get(node.kind)} defaultShader={defaultShader}
              setMedia={(media) => {
                if (!node || working.current) return;
                update({ nodes: patch.nodes.map((item) => item.id === node.id ? { ...item, media } : item) });
              }}
              setCode={(code) => {
                if (!node || working.current) return;
                update({ nodes: patch.nodes.map((item) => item.id === node.id ? { ...item, code } : item) });
              }}
              setColour={(channels) => {
                if (!node || working.current) return;
                update({ nodes: patch.nodes.map((item) => item === node ? { ...node, values: { ...node.values, ...channels } } : item) });
              }}
              setValue={(port, value) => { if (node) setNodeValue(node.id, port, value); }}
              setExposure={(port, name) => {
                if (!node || working.current) return;
                const fields = patch.exposed ?? [];
                const current = fields.find((field) => field.node === node.id && field.input === port);
                if (current) {
                  update({ exposed: name === undefined ? fields.filter((field) => field !== current)
                    : fields.map((field) => field === current ? { ...field, name } : field) });
                } else if (name !== undefined) {
                  editCanvas({ type: "expose", node: node.id, input: port, name });
                }
              }}
              setControl={(port, control) => {
                if (node && !working.current) editCanvas({ type: "setControl", node: node.id, input: port, control });
              }}
              disconnect={(edge) => { if (!working.current) update({ edges: patch.edges.filter((item) => item !== edge) }); }}
              makeOutput={() => { if (node && !working.current) update({ output: node.id }); }}
              removeNode={() => editCanvas({ type: "delete" })} />
            )}
            <GraphPreview key={patch.id} patch={patch} playing={previewing} setPlaying={setPreviewing} showInput={showInput} setShowInput={setShowInput} />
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
      <ConfirmDialog open={!!macroToDelete} title={t("graph.deleteMacro")} body={t("graph.deleteMacroBody")}
        detail={macroToDelete?.name} confirmLabel={t("graph.deleteMacro")} onCancel={() => setMacroToDelete(null)}
        onConfirm={() => {
          const doomed = macroToDelete;
          setMacroToDelete(null);
          if (doomed && library?.id) void run(async () => setMacros(await graphMacroRemove(doomed.id, library.id!)));
        }} />
      <MenuHost />
    </main>
  );
}

export default function GraphWindow() {
  return <I18nProvider><GraphEditor /></I18nProvider>;
}
