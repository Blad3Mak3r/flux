import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

// Mirrors src-tauri/src/updater/.

/** Who updates this installation: the app itself from GitHub, the Microsoft Store, or nobody. */
export type UpdateChannel = "github" | "store" | "none";
/** A newer version. `mandatory` is only shown: Xhape never installs on its own. */
export type UpdateAvailable = { version: string; mandatory: boolean };

export const updateChannel = () => invoke<UpdateChannel>("update_channel");
/** The newer version, or `null` when the app is up to date. */
export const updateCheck = () => invoke<UpdateAvailable | null>("update_check");
/** Downloads what `updateCheck` found and installs it; the app restarts after it. */
export const updateInstall = () => invoke<void>("update_install");
/** Opens Xhape's page in the Microsoft Store app. */
export const updateOpenStore = () => invoke<void>("update_open_store");
/** Calls `onProgress` with how far the install is, `0..1`. Returns the function that stops listening. */
export const onUpdateProgress = (onProgress: (fraction: number) => void) =>
  listen<number>("update://progress", (event) => onProgress(event.payload));
