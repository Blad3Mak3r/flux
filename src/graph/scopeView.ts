import { useEffect, useMemo, useRef, useState } from "react";
import { graphView } from "./api";
import type { GraphMacro, GraphPatch, GraphScopeView } from "./api";

/** A patch with no subgraphs is drawn as it is: every node, every wire. */
const flat = (patch: GraphPatch): GraphScopeView => ({
  nodes: patch.nodes.map(({ id }) => id),
  groups: [],
  inlets: [],
  outlets: [],
  edges: patch.edges.map(({ from, to, input }) => ({ from: { item: from, node: from }, to: { item: to, node: to, port: input } })),
});

/**
 * What the canvas draws of the draft at `scope` (a subgraph id, or `null` for the top level), as the
 * backend answers it. It is asked again only when the topology changes (wires, subgraphs, the set of
 * nodes, and the values of linked copies, which tell whether they differ from their macro); positions
 * never matter, so a drag does not ask. The previous answer is kept until the next arrives, and an
 * answer to an older question is dropped. `null` until the first answer of a patch that has subgraphs.
 */
export function useScopeView(patch: GraphPatch | undefined, scope: string | null, macros: GraphMacro[]): GraphScopeView | null {
  const [answer, setAnswer] = useState<{ patch: string; view: GraphScopeView } | null>(null);
  const latest = useRef(patch);
  latest.current = patch;
  const grouped = !!patch?.groups?.length;
  const key = useMemo(() => {
    if (!patch || !grouped) return "";
    const linked = patch.groups?.some((group) => group.macro);
    return JSON.stringify([patch.id, scope, patch.edges, patch.output,
      patch.groups?.map(({ x: _x, y: _y, ...group }) => group),
      patch.nodes.map(({ x: _x, y: _y, ...node }) => linked ? node : node.id), macros]);
  }, [patch?.id, patch?.edges, patch?.output, patch?.groups, patch?.nodes, scope, macros, grouped]);

  useEffect(() => {
    const draft = latest.current;
    if (!key || !draft) return;
    let stale = false;
    graphView(draft, scope).then((view) => { if (!stale && view) setAnswer({ patch: draft.id, view }); }, () => undefined);
    return () => { stale = true; };
  }, [key]);

  if (!patch) return null;
  if (!grouped && scope === null) return flat(patch);
  return answer?.patch === patch.id ? answer.view : null;
}
