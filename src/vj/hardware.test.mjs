// Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { formatFps, formatGiB, formatPercent, ramPercent, readHardwareStatsShown } from "./hardwareModel.ts";

test("hardware statistics are visible until the user hides them", () => {
  assert.equal(readHardwareStatsShown({ getItem: () => null }), true);
  assert.equal(readHardwareStatsShown({ getItem: () => "1" }), true);
  assert.equal(readHardwareStatsShown({ getItem: () => "0" }), false);
});

test("hardware readings format values and unavailable measurements compactly", () => {
  assert.equal(formatFps(59.94), "59.9");
  assert.equal(formatFps(null), "—");
  assert.equal(formatPercent(41.6), "42%");
  assert.equal(formatPercent(null), "—");
});

test("hardware percentages stay bounded and RAM uses binary gigabytes", () => {
  assert.equal(formatPercent(120), "100%");
  assert.equal(formatPercent(-1), "0%");
  assert.equal(ramPercent(12, 16), 75);
  assert.equal(ramPercent(1, 0), null);
  assert.equal(formatGiB(3 * 1024 ** 3), "3.0");
});
