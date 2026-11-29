import assert from "node:assert/strict";
import { test } from "node:test";
import { NO_SELECTION, pickPoint, pickSurface } from "./outputSelection.ts";

const slice = { kind: "slice", id: "slice" };
const mask = { kind: "mask", id: "mask" };

test("a drag keeps a mixed selection and Shift toggles one surface at a time", () => {
  const initial = pickSurface(NO_SELECTION, slice, false);
  const group = pickSurface(initial, mask, true);
  assert.deepEqual(group.surfaces, [slice, mask]);
  assert.deepEqual(pickSurface(group, slice, false, true), group);
  assert.deepEqual(pickSurface(group, mask, true), initial);
});

test("point selection stays within one surface and dragging a selected point keeps the subset", () => {
  const point = pickPoint(NO_SELECTION, slice, 0, false);
  const subset = pickPoint(point, slice, 2, true);
  assert.deepEqual(subset.points, [0, 2]);
  assert.deepEqual(pickPoint(subset, slice, 2, false), subset);
  assert.deepEqual(pickPoint(subset, slice, 2, true), point);
  assert.deepEqual(pickPoint(subset, mask, 1, true), { surfaces: [mask], points: [1] });
});
