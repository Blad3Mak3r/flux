import { Select } from "../components/Select";
import { useT } from "../i18n";
import type { GraphControl, GraphEdge, GraphNode, GraphNodeMedia, GraphNodeType, GraphPatch } from "./api";
import { GraphMediaFields } from "./GraphMediaFields";
import { inputLabel, nodeLabel, optionLabel } from "./GraphCanvas";

const RGB = ["red", "green", "blue"] as const;

export function GraphInspector({ patch, node, definition, defaultShader, setCode, setMedia, setValue, setColour, setExposure, setControl, disconnect, makeOutput, removeNode }: {
  patch: GraphPatch;
  node: GraphNode | undefined;
  definition: GraphNodeType | undefined;
  /** What a Shader node runs until it has code of its own. */
  defaultShader: string;
  setCode: (code: string | undefined) => void;
  /** What a media node shows; `undefined` leaves it showing nothing. */
  setMedia: (media: GraphNodeMedia | undefined) => void;
  setValue: (port: string, value: number | undefined) => void;
  setColour: (values: Record<string, number>) => void;
  setExposure: (port: string, name: string | undefined) => void;
  setControl: (port: string, control: GraphControl) => void;
  disconnect: (edge: GraphEdge) => void;
  makeOutput: () => void;
  removeNode: () => void;
}) {
  const t = useT();
  const colour = node && definition && (node.kind === "color" || node.kind === "tint" || node.kind === "chromaKey")
    && !patch.edges.some((edge) => edge.to === node.id && RGB.some((input) => edge.input === input))
    ? "#" + RGB.map((input) => {
      const value = node.values[input] ?? definition.inputs.find((item) => item.name === input)?.default ?? 1;
      return Math.round(Math.max(0, Math.min(1, value)) * 255).toString(16).padStart(2, "0");
    }).join("")
    : undefined;
  return (
    <section aria-labelledby="graph-inspector-title">
      <h2 id="graph-inspector-title">{t("graph.inspector")}</h2>
      {node && definition ? (
        <div className="graph-inspector-body">
          <h3>{nodeLabel(t, node.kind)}</h3>
          {patch.output === node.id && <p className="graph-output-label">{t("graph.patchOutput")}</p>}
          {colour && (
            <label className="graph-field">
              <span>{t("graph.colour")}</span>
              <input type="color" value={colour} onChange={(event) => {
                const hex = event.currentTarget.value;
                setColour(Object.fromEntries(RGB.map((input, i) => [input, parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16) / 255])));
              }} />
            </label>
          )}
          {node.kind === "shader" && (
            <label className="graph-field graph-field-stacked graph-code">
              <span>{t("graph.shaderCode")}</span>
              <textarea key={`${node.id}:${node.code ?? ""}`} defaultValue={node.code ?? defaultShader}
                spellCheck={false} autoCapitalize="off" autoCorrect="off" wrap="off" aria-describedby="graph-code-hint"
                maxLength={32768}
                onBlur={(event) => {
                  const code = event.currentTarget.value;
                  if (code !== (node.code ?? defaultShader)) setCode(code === defaultShader ? undefined : code);
                }}
                onKeyDown={(event) => { if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) event.currentTarget.blur(); }} />
              <small id="graph-code-hint">{t("graph.shaderCodeHint")}</small>
            </label>
          )}
          <GraphMediaFields node={node} setMedia={setMedia} />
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
            const exposed = patch.exposed?.find((field) => field.node === node.id && field.input === input.name);
            const control = exposed?.control;
            return (
              <div key={input.name} className="graph-parameter">
                {control?.type === "toggle" ? (
                  <div className="graph-field">
                    <span>{label}</span>
                    <button type="button" role="switch" aria-checked={(node.values[input.name] ?? input.default ?? 0) >= 0.5}
                      className={`vj-sw${(node.values[input.name] ?? input.default ?? 0) >= 0.5 ? " on" : ""}`} aria-label={label}
                      onClick={() => setValue(input.name, (node.values[input.name] ?? input.default ?? 0) >= 0.5 ? 0 : 1)}>
                      <i />
                    </button>
                  </div>
                ) : input.options?.length ? (
                  <label className="graph-field graph-field-stacked">
                    <span>{label}</span>
                    <Select className="graph-select" value={String(Math.round(node.values[input.name] ?? input.default ?? 0))}
                      onChange={(value) => setValue(input.name, Number(value))}>
                      {input.options.map((option, index) => <option key={option} value={index}>{optionLabel(t, node.kind, option)}</option>)}
                    </Select>
                  </label>
                ) : (
                  <>
                <label className="graph-field">
                  <span>{label}</span>
                  <input type="number" step={input.step ?? "any"} value={node.values[input.name] ?? ""}
                    placeholder={input.default == null ? undefined : String(input.default)}
                    onChange={(event) => {
                      const value = event.currentTarget.valueAsNumber;
                      if (Number.isFinite(value) || !event.currentTarget.validity.badInput) {
                        setValue(input.name, Number.isFinite(value) ? value : undefined);
                      }
                    }} />
                </label>
                {input.range && (
                  <input className="graph-parameter-range" type="range" aria-label={label}
                    min={input.range[0]} max={input.range[1]} step={input.step}
                    value={node.values[input.name] ?? input.default ?? input.range[0]}
                    onChange={(event) => setValue(input.name, event.currentTarget.valueAsNumber)} />
                )}
                  </>
                )}
                <label className="graph-expose">
                  <input type="checkbox" checked={!!exposed} aria-label={t("graph.exposePort", { port: label })}
                    onChange={(event) => setExposure(input.name, event.currentTarget.checked ? label : undefined)} />
                  {t("graph.expose")}
                </label>
                {exposed && (
                  <label className="graph-field">
                    <span>{t("graph.parameterName")}</span>
                    <input value={exposed.name} maxLength={128} onChange={(event) => setExposure(input.name, event.currentTarget.value)} />
                  </label>
                )}
                {control && (
                  <>
                    <label className="graph-field graph-field-stacked">
                      <span>{t("graph.controlType")}</span>
                      <Select className="graph-select" value={control.type}
                        onChange={(value) => setControl(input.name, value === "toggle" ? { type: "toggle" } : { type: "number", min: 0, max: 1 })}>
                        <option value="number">{t("graph.controlNumber")}</option>
                        <option value="toggle">{t("graph.controlToggle")}</option>
                      </Select>
                    </label>
                    {control.type === "number" && (["min", "max"] as const).map((bound) => (
                      <label key={bound} className="graph-field">
                        <span>{t(bound === "min" ? "graph.controlMin" : "graph.controlMax")}</span>
                        <input type="number" step="any" defaultValue={control[bound]} key={control[bound]}
                          onBlur={(event) => {
                            const value = event.currentTarget.valueAsNumber;
                            if (Number.isFinite(value) && value !== control[bound]) setControl(input.name, { ...control, [bound]: value });
                            else event.currentTarget.value = String(control[bound]);
                          }}
                          onKeyDown={(event) => { if (event.key === "Enter") event.currentTarget.blur(); }} />
                      </label>
                    ))}
                  </>
                )}
              </div>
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
