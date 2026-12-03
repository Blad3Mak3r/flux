import { useState } from "react";
import { useT } from "../i18n";
import type { GraphGroup, GraphGroupBox } from "./api";

/** The Inspector of a selected subgraph: its name, what it can do, and its macro. */
export function GraphGroupInspector({ group, macro, busy, canSave, rename, open, ungroup, saveMacro, unlink }: {
  group: GraphGroup;
  /** The macro it is a copy of, and whether the copy differs from it. */
  macro: GraphGroupBox["macro"];
  busy: boolean;
  /** Whether the draft belongs to the open project, which a macro is saved in. */
  canSave: boolean;
  rename: (name: string) => void;
  open: () => void;
  ungroup: () => void;
  /** Makes the subgraph a macro of this name, or brings the macro it is linked to up to date. */
  saveMacro: (name: string) => void;
  unlink: () => void;
}) {
  const t = useT();
  const [naming, setNaming] = useState(false);
  return (
    <section aria-labelledby="graph-inspector-title">
      <h2 id="graph-inspector-title">{t("graph.inspector")}</h2>
      <div className="graph-inspector-body">
        <label className="graph-field graph-field-stacked">
          <span>{t("graph.groupName")}</span>
          <input key={`${group.id}:${group.name}`} defaultValue={group.name} maxLength={128} disabled={busy}
            onBlur={(event) => {
              const name = event.currentTarget.value.trim();
              if (!name) event.currentTarget.value = group.name;
              else if (name !== group.name) rename(name);
            }}
            onKeyDown={(event) => { if (event.key === "Enter") event.currentTarget.blur(); }} />
        </label>
        <div className="graph-inspector-actions">
          <button type="button" className="button" onClick={open}>{t("graph.openGroup")}</button>
          <button type="button" className="button" disabled={busy} onClick={ungroup}>{t("graph.ungroup")}</button>
        </div>
        {macro ? (
          <>
            <p>{t("graph.linkedMacro", { name: macro.name })}{macro.changed && <> · {t("graph.macroEdited")}</>}</p>
            <div className="graph-inspector-actions">
              <button type="button" className="button primary" disabled={busy || !canSave || !macro.changed}
                onClick={() => saveMacro(macro.name)}>{t("graph.updateMacro")}</button>
              <button type="button" className="button" disabled={busy} onClick={unlink}>{t("graph.unlinkMacro")}</button>
            </div>
          </>
        ) : naming ? (
          <form className="graph-inspector-actions" onSubmit={(event) => {
            event.preventDefault();
            const name = String(new FormData(event.currentTarget).get("name") ?? "").trim();
            if (!name) return;
            setNaming(false);
            saveMacro(name);
          }}>
            <input name="name" aria-label={t("graph.macroName")} defaultValue={group.name} maxLength={128} autoFocus required />
            <button type="submit" className="button primary" disabled={busy || !canSave}>{t("graph.saveMacroConfirm")}</button>
          </form>
        ) : (
          <div className="graph-inspector-actions">
            <button type="button" className="button" disabled={busy || !canSave} onClick={() => setNaming(true)}>{t("graph.saveMacro")}</button>
          </div>
        )}
      </div>
    </section>
  );
}
