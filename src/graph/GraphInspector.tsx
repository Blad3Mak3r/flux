import { useT } from "../i18n";
import type { GraphEdge, GraphNode, GraphNodeType, GraphPatch } from "./api";
import { inputLabel, nodeLabel } from "./GraphCanvas";

export function GraphInspector({ patch, node, definition, setValue, disconnect, makeOutput, removeNode }: {
  patch: GraphPatch;
  node: GraphNode | undefined;
  definition: GraphNodeType | undefined;
  setValue: (port: string, value: number | undefined) => void;
  disconnect: (edge: GraphEdge) => void;
  makeOutput: () => void;
  removeNode: () => void;
}) {
  const t = useT();
  return (
    <section aria-labelledby="graph-inspector-title">
      <h2 id="graph-inspector-title">{t("graph.inspector")}</h2>
      {node && definition ? (
        <div className="graph-inspector-body">
          <h3>{nodeLabel(t, node.kind)}</h3>
          {patch.output === node.id && <p className="graph-output-label">{t("graph.patchOutput")}</p>}
          {definition.inputs.map((input) => {
            const edge = patch.edges.find((item) => item.to === node.id && item.input === input.name);
            const from = edge ? patch.nodes.find((item) => item.id === edge.from) : undefined;
            const label = inputLabel(t, input.name);
            if (edge && from) return (
              <div key={input.name} className="graph-connected">
                <span>{label}</span>
                <span>{t("graph.connected", { node: nodeLabel(t, from.kind) })}</span>
                <button type="button" className="button" onClick={() => disconnect(edge)}>{t("graph.removeEdge")}</button>
              </div>
            );
            if (input.type === "image") return <p key={input.name}>{label} · {t("graph.imagePort")}</p>;
            return (
              <label key={input.name} className="graph-field">
                <span>{label}</span>
                <input type="number" step="any" value={node.values[input.name] ?? ""}
                  placeholder={input.default == null ? undefined : String(input.default)}
                  onChange={(event) => {
                    const value = event.currentTarget.valueAsNumber;
                    if (Number.isFinite(value) || !event.currentTarget.validity.badInput) {
                      setValue(input.name, Number.isFinite(value) ? value : undefined);
                    }
                  }} />
              </label>
            );
          })}
          <div className="graph-inspector-actions">
            {definition.output === "image" && patch.output !== node.id &&
              <button type="button" className="button" onClick={makeOutput}>{t("graph.makeOutput")}</button>}
            <button type="button" className="button danger" onClick={removeNode}>{t("graph.removeNode")}</button>
          </div>
        </div>
      ) : <p>{t("graph.selectNode")}</p>}
    </section>
  );
}
