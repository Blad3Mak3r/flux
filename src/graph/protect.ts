import { emitTo, listen } from "@tauri-apps/api/event";
import { Window } from "@tauri-apps/api/window";
import { hasNativeWindow } from "../components/WindowControls";
import { initialLocale, translator } from "../i18n/messages";
import { fail } from "../state/fail";
import { sayError } from "../state/ui";

let checking: Promise<boolean> | null = null;

async function checkDraft(): Promise<boolean> {
  const unavailable = () => sayError(translator(initialLocale())("graph.operationError"));
  const id = crypto.randomUUID();
  let finish!: (safe: boolean) => void;
  const answer = new Promise<boolean>((resolve) => { finish = resolve; });
  let timer: number | undefined;
  const listeners = await Promise.allSettled([
    listen<{ id: string; safe: boolean | null }>("graph-close-response", ({ payload }) => {
      if (payload.id !== id) return;
      window.clearTimeout(timer);
      if (payload.safe !== null) finish(payload.safe);
    }),
    listen("graph-window-closed", () => finish(true)),
  ]);
  try {
    if (listeners.some((result) => result.status === "rejected")) {
      unavailable();
      return false;
    }
    if (!await Window.getByLabel("graph")) return true;
    // Only the acknowledgement is timed. The operator has as long as needed to answer.
    timer = window.setTimeout(() => {
      unavailable();
      finish(false);
    }, 5_000);
    await emitTo("graph", "graph-close-request", { id });
    return await answer;
  } finally {
    window.clearTimeout(timer);
    for (const result of listeners) {
      if (result.status === "fulfilled") result.value();
    }
  }
}

export function protectGraphWork(): Promise<boolean> {
  if (!hasNativeWindow()) return Promise.resolve(true);
  if (checking) return Promise.resolve(false);
  checking = checkDraft().catch((error) => { fail(error); return false; })
    .finally(() => { checking = null; });
  return checking;
}
