// The editor's loading screen: shown on the first start and again whenever the project is switched,
// while the new one is prepared (clips probed, waveforms and tempos read, outputs connected).

import { create } from "zustand";

export type EditorPhase = "project" | "audio" | "clips" | "outputs";

/** How many clips of a VJ project are read. */
export interface ClipProgress {
  done: number;
  total: number;
}

export interface Loading {
  loading: boolean;
  phase: EditorPhase;
  clips: ClipProgress;
}

const IDLE: Loading = { loading: false, phase: "project", clips: { done: 0, total: 0 } };

export const useLoading = create<Loading>(() => IDLE);

export const beginLoading = () => useLoading.setState({ ...IDLE, loading: true });
export const endLoading = () => useLoading.setState(IDLE);
export const setPhase = (phase: EditorPhase, clips?: ClipProgress) =>
  useLoading.setState((state) => ({ phase, clips: clips ?? state.clips }));
