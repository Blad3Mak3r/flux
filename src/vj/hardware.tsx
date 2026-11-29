import { create } from "zustand";
import { useT } from "../i18n";
import { watch } from "../watch";
import {
  HARDWARE_STATS_KEY,
  formatFps,
  formatGiB,
  formatPercent,
  ramPercent,
  readHardwareStatsShown,
} from "./hardwareModel";

/** Mirrors `VjHardwareStats` in the Tauri backend. */
export interface VjHardwareStats {
  fps: number | null;
  gpuPercent: number | null;
  cpuPercent: number | null;
  ramUsedBytes: number | null;
  ramTotalBytes: number | null;
  gpuNames: string[];
}

interface HardwareState {
  shown: boolean;
  stats: VjHardwareStats | null;
}

export const useHardwareStats = create<HardwareState>()(() => ({
  shown: readHardwareStatsShown(),
  stats: null,
}));

export function toggleHardwareStats(): void {
  const shown = !useHardwareStats.getState().shown;
  useHardwareStats.setState({ shown });
  try {
    localStorage.setItem(HARDWARE_STATS_KEY, shown ? "1" : "0");
  } catch {
    // Storage is optional; the choice still applies for this session.
  }
}

/** Keeps the last backend sample while the VJ screen is open and statistics are shown. */
export function bindHardwareStats(): () => void {
  const stop = watch<VjHardwareStats>("vj_hardware_watch", (stats) => useHardwareStats.setState({ stats }), "onStats");
  return () => {
    stop();
    useHardwareStats.setState({ stats: null });
  };
}

/** The compact Resolume-style reading at the right of the status bar. */
export function VjHardwareReadout() {
  const t = useT();
  const stats = useHardwareStats((state) => state.stats);
  const fps = formatFps(stats?.fps ?? null);
  const gpu = formatPercent(stats?.gpuPercent ?? null);
  const cpu = formatPercent(stats?.cpuPercent ?? null);
  const ram = formatPercent(ramPercent(stats?.ramUsedBytes ?? null, stats?.ramTotalBytes ?? null));
  const names = stats?.gpuNames.join(", ") ?? "";
  const gpuTitle = names ? t("vj.stats.gpuDetail", { names }) : t("vj.stats.unavailable");
  const ramTitle = stats?.ramUsedBytes != null && stats.ramTotalBytes != null
    ? t("vj.stats.ramDetail", { used: formatGiB(stats.ramUsedBytes), total: formatGiB(stats.ramTotalBytes) })
    : t("vj.stats.unavailable");
  const summary = t("vj.stats.summary", { fps, gpu, cpu, ram });
  const accessible = `${summary}. ${gpuTitle}. ${ramTitle}`;

  return (
    <span className="vj-stats" aria-label={accessible}>
      <span><span>{t("vj.stats.fps")}</span><b>{fps}</b></span>
      <i aria-hidden="true">·</i>
      <span title={gpuTitle}><span>{t("vj.stats.gpu")}</span><b>{gpu}</b></span>
      <i aria-hidden="true">·</i>
      <span><span>{t("vj.stats.cpu")}</span><b>{cpu}</b></span>
      <i aria-hidden="true">·</i>
      <span title={ramTitle}><span>{t("vj.stats.ram")}</span><b>{ram}</b></span>
    </span>
  );
}
