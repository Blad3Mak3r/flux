import React, { Suspense, lazy, useSyncExternalStore } from "react";
import ReactDOM from "react-dom/client";
import { subscribeRoute } from "./routes";
import "./styles.css";

// Cue and VJ share document startup and choose their lazy surface from the loaded project.
const App = lazy(() => import("./App"));
const Welcome = lazy(() => import("./welcome/Welcome"));
const routes = new Map([
  ["/launcher", lazy(() => import("./launcher/Launcher"))],
  ["/", Welcome],
  ["/cue", App],
  ["/vj", App],
  ["/graph", lazy(() => import("./graph/GraphEditor"))],
  ["/advanced-video-output", lazy(() => import("./vj/AdvancedOutput"))],
]);

function Router() {
  const pathname = useSyncExternalStore(subscribeRoute, () => window.location.pathname);
  const Screen = routes.get(pathname) ?? Welcome;
  return <Screen />;
}

// The webview's own menu (Back, Reload, Inspect…) is not for the user; the app opens its own.
// Dev builds keep it so the devtools Inspect entry still works.
if (import.meta.env.PROD) window.addEventListener("contextmenu", (event) => event.preventDefault());

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Suspense fallback={null}>
      <Router />
    </Suspense>
  </React.StrictMode>,
);
