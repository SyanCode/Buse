import { expect, test } from "vitest";
import { parseStl } from "./parse";
import { extent, layOn, turn } from "./scene";

/** One triangle, 10 mm wide, 20 mm deep, 30 mm high. */
const positions = new Float32Array([0, 0, 0, 10, 0, 0, 0, 20, 30]);

test("a binary STL gives positions and bounds", () => {
  const file = new ArrayBuffer(84 + 50);
  const view = new DataView(file);
  view.setUint32(80, 1, true);
  positions.forEach((value, index) => view.setFloat32(96 + index * 4, value, true));
  const shape = parseStl(file);
  expect([...shape.positions]).toEqual([...positions]);
  expect(shape.min).toEqual([0, 0, 0]);
  expect(shape.max).toEqual([10, 20, 30]);
});

test("a turned part still rests on the plate", () => {
  const upright = extent(positions, { x: 0, y: 0, rotation: [0, 0, 0, 1], scale: 1 });
  expect(upright).toEqual({ x: 5, y: 10, lowest: 0 });
  const twice = turn(turn([0, 0, 0, 1], "x"), "x");
  const { lowest, y } = extent(positions, { x: 0, y: 0, rotation: twice, scale: 2 });
  // A quarter turn around x sends y up and z towards the front.
  expect(lowest).toBeCloseTo(0);
  expect(y).toBeCloseTo(-30);
});

test("the chosen face ends up facing down", () => {
  const rotation = layOn([0, 0, 0, 1], [1, 0, 0]);
  const { lowest } = extent(new Float32Array([7, 1, 2]), { x: 0, y: 0, rotation, scale: 1 });
  expect(lowest).toBeCloseTo(-7);
});
