import { expect, test } from "vitest";
import { drawing, marks, printedHeight } from "./follow";

test("an L shape has one outline and no inner line", () => {
  const { outline, fill } = drawing({ width: 10, height: 20, rows: [[[0, 1]], [[0, 0.5]]] });
  // Base, sides of the first row, the step, sides of the second row, top.
  expect(outline).toBe("M0 20V10M10 20V10M0 20H10M0 10V0M5 10V0M5 10H10M0 0H5");
  expect(fill.match(/Z/g)).toHaveLength(2);
});

test("the printed height only counts finished layers", () => {
  const layers = [0.2, 0.4, 0.6];
  expect(printedHeight(layers, null)).toBe(0);
  expect(printedHeight(layers, 1)).toBe(0);
  expect(printedHeight(layers, 3)).toBe(0.4);
  expect(printedHeight(layers, 99)).toBe(0.4);
});

test("a ruler never has too many marks", () => {
  for (const height of [3, 12, 40, 60, 180]) expect(height / marks(height).small).toBeLessThan(61);
});
