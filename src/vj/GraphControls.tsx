import type { GraphPatch } from "../graph/api";
import { useT } from "../i18n";
import { Scrub } from "./controls";
import { edit, preview } from "./store";

export function GraphControls({ patch }: { patch: GraphPatch | undefined }) {
  const t = useT();
  if (!patch?.exposed?.length) return null;
  return (
    <div className="vj-graph-controls">
      <p className="vj-dim">{t("graph.sharedParameters")}</p>
      {patch.exposed.map((field) => {
        const value = patch.nodes.find((node) => node.id === field.node)?.values[field.input];
        if (value === undefined) return null;
        const change = (value: number) => ({ op: "setGraphParameter" as const, patch: patch.id, node: field.node, input: field.input, value });
        return (
          <div className="vj-f" key={JSON.stringify([field.node, field.input])}>
            <span>{field.name}</span>
            <div className="vj-scrubs one">
              <Scrub label={t("graph.adjustValue")} name={field.name} value={value} shown={1} reset={value}
                unit="" decimals={3} step={0.01} perPixel={0.01} onMove={(next) => preview(change(next))}
                onSet={(next) => void edit(change(next))} onCancel={() => preview(change(value))} />
            </div>
          </div>
        );
      })}
    </div>
  );
}
