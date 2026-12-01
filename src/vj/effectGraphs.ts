// The effect graphs an effects stack can hold: the ones built in, and the project's own.

import { useEffect, useMemo, useState } from "react";
import { graphCatalog } from "../graph/api";
import type { GraphLibrary, GraphPatch } from "../graph/api";

let builtIn: Promise<GraphPatch[]> | undefined;

/** The built-in effect graphs, asked of the backend once. */
const loadBuiltIn = () =>
  (builtIn ??= graphCatalog().then(
    (catalog) => catalog?.effectPresets ?? [],
    () => {
      builtIn = undefined;
      return [];
    },
  ));

/** Every effect graph there is to add: the built-in ones, then the project's. */
export function useEffectGraphs(library: GraphLibrary | undefined): GraphPatch[] {
  const [presets, setPresets] = useState<GraphPatch[]>([]);
  useEffect(() => {
    let live = true;
    void loadBuiltIn().then((list) => { if (live) setPresets(list); });
    return () => { live = false; };
  }, []);
  const patches = library?.patches;
  return useMemo(() => [...presets, ...(patches ?? []).filter((patch) => patch.kind === "effect")], [presets, patches]);
}
