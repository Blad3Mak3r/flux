import { Channel, invoke } from "@tauri-apps/api/core";

/**
 * Opens a watch on the backend: `command` (a `*_watch` command taking `onValue`'s channel as `channel`) sends
 * the state down it whenever it changes. Returns the function that ends the watch.
 */
export function watch<T>(
  command: string,
  onValue: (value: T) => void,
  channel = "onState",
  options?: { args?: Record<string, unknown>; onError?: (err: unknown) => void },
): () => void {
  const lane = new Channel<T>();
  let stopped = false;
  lane.onmessage = (value) => {
    if (!stopped) onValue(value);
  };
  const started = invoke(command, { ...options?.args, [channel]: lane });
  void started.catch((err) => {
    if (!stopped) options?.onError?.(err);
  });
  return () => {
    stopped = true;
    void started.then(() => invoke("watch_stop", { id: lane.id })).catch(() => undefined);
  };
}

/** Opens a watch only while the document is visible. */
export function watchVisible(start: () => () => void): () => void {
  let stop: (() => void) | undefined;
  const visibility = () => {
    if (document.hidden) {
      stop?.();
      stop = undefined;
    } else {
      stop ??= start();
    }
  };
  document.addEventListener("visibilitychange", visibility);
  visibility();
  return () => {
    document.removeEventListener("visibilitychange", visibility);
    stop?.();
  };
}
