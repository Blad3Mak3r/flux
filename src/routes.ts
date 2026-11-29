import type { ProjectMode } from "./project/types";

export function subscribeRoute(listener: () => void) {
  window.addEventListener("popstate", listener);
  return () => window.removeEventListener("popstate", listener);
}

/** An open editor stays mounted when a newly loaded document changes its mode. */
export function showProjectRoute(mode: ProjectMode) {
  const pathname = mode === "vj" ? "/vj" : "/cue";
  if (window.location.pathname === pathname) return;
  window.history.replaceState(window.history.state, "", pathname + window.location.search);
  window.dispatchEvent(new PopStateEvent("popstate"));
}
