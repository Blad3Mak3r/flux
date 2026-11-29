export type Surface = { kind: "slice" | "mask"; id: string };
export type Stage = "input" | "output";

export interface OutputSelection {
  surfaces: Surface[];
  points: number[];
}

export const NO_SELECTION: OutputSelection = { surfaces: [], points: [] };

export const sameSurface = (a: Surface, b: Surface) => a.kind === b.kind && a.id === b.id;

export function pickSurface(selection: OutputSelection, surface: Surface, extend: boolean, preserveGroup = false): OutputSelection {
  const selected = selection.surfaces.some((item) => sameSurface(item, surface));
  if (extend) {
    const surfaces = selected ? selection.surfaces.filter((item) => !sameSurface(item, surface)) : [...selection.surfaces, surface];
    return { surfaces, points: [] };
  }
  return { surfaces: selected && preserveGroup ? selection.surfaces : [surface], points: [] };
}

export function pickPoint(selection: OutputSelection, surface: Surface, point: number, extend: boolean): OutputSelection {
  const same = selection.surfaces.length === 1 && sameSurface(selection.surfaces[0], surface);
  const points = same ? selection.points : [];
  const selected = points.includes(point);
  return {
    surfaces: [surface],
    points: extend ? (selected ? points.filter((item) => item !== point) : [...points, point]) : (selected ? points : [point]),
  };
}
