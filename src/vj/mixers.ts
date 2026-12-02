// The mixer graphs a layer, a group or a transition can be mixed with: the project's own, and the ones built in.

import { useEffect, useMemo, useState } from "react";
import { graphCatalog } from "../graph/api";
import type { GraphLibrary, GraphPatch } from "../graph/api";

let builtIn: Promise<GraphPatch[]> | undefined;

/** The built-in mixer graphs, asked of the backend once. */
const loadBuiltIn = () =>
  (builtIn ??= graphCatalog().then(
    ({ mixerPresets }) => mixerPresets ?? [],
    () => {
      builtIn = undefined;
      return [];
    },
  ));

/** Every mixer graph there is to pick: the built-in ones, then the project's. */
export function useMixers(library: GraphLibrary | undefined): GraphPatch[] {
  const [presets, setPresets] = useState<GraphPatch[]>([]);
  useEffect(() => {
    let live = true;
    void loadBuiltIn().then((list) => { if (live) setPresets(list); });
    return () => { live = false; };
  }, []);
  const patches = library?.patches;
  return useMemo(() => [...presets, ...(patches ?? []).filter((patch) => patch.kind === "mixer")], [presets, patches]);
}
