/** The per-computer choice of whether VJ hardware statistics are visible. */
export const HARDWARE_STATS_KEY = "xhape.vj.hardwareStats";

type StorageReader = Pick<Storage, "getItem">;

/** Hardware statistics start visible; storage failures keep that safe default. */
export function readHardwareStatsShown(storage?: StorageReader): boolean {
  try {
    const source = storage ?? globalThis.localStorage;
    return source.getItem(HARDWARE_STATS_KEY) !== "0";
  } catch {
    return true;
  }
}

const finite = (value: number | null): value is number => value !== null && Number.isFinite(value);
const percent = (value: number) => Math.min(100, Math.max(0, value));

export const formatFps = (value: number | null): string => finite(value) ? Math.max(0, value).toFixed(1) : "—";
export const formatPercent = (value: number | null): string => finite(value) ? `${Math.round(percent(value))}%` : "—";

export function ramPercent(used: number | null, total: number | null): number | null {
  return finite(used) && finite(total) && total > 0 ? percent((used / total) * 100) : null;
}

export function formatGiB(bytes: number): string {
  return (bytes / (1024 ** 3)).toFixed(1);
}
