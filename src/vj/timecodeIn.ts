// The external timecode the VJ clock shows, decoded by the backend from the input in Preferences.

import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { FrameRate } from "../project/types";
import { watch } from "../watch";

export type TimecodeInSource = "ltc" | "mtc";
export type TimecodeInState = "unset" | "missing" | "listening" | "error";

export interface TimecodeInStatus {
  state: TimecodeInState;
  /** What came in last: frames since midnight at its rate, and whether it runs. */
  reading: { frame: number; rate: FrameRate; running: boolean } | null;
}

/** Where the external timecode of `source` is; `null` leaves it unwatched. */
export function useTimecodeIn(source: TimecodeInSource | null): TimecodeInStatus | null {
  const [status, setStatus] = useState<TimecodeInStatus | null>(null);
  useEffect(() => {
    setStatus(null);
    if (source === null || !isTauri()) return;
    return watch<TimecodeInStatus>("timecode_in_watch", setStatus, "onState", {
      args: { source },
      onError: () => setStatus({ state: "error", reading: null }),
    });
  }, [source]);
  return status;
}

export const listTimecodeMidiInputs = () => invoke<string[]>("timecode_midi_inputs");
