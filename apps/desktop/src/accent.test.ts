import { expect, test } from "vitest";
import { accent, contrast, fromOklch, parse, shown, toOklch, write } from "./accent";
import { INK } from "./theme";

test("a colour survives the trip through Oklch", () => {
  for (const color of ["#f07522", "#1c55d6", "#0f0f0f", "#ffffff"]) {
    expect(write(fromOklch(toOklch(parse(color))))).toBe(color);
  }
});

test("every filament gives a readable interface, in both themes", () => {
  const steps = ["00", "33", "66", "99", "cc", "ff"];
  for (const theme of [INK.light, INK.dark]) {
    for (const r of steps)
      for (const g of steps)
        for (const b of steps) {
          const { color, on } = accent(r + g + b, theme.surfaces, theme.ink);
          for (const surface of theme.surfaces) {
            expect(contrast(color, surface), `${r + g + b} on ${surface}`).toBeGreaterThanOrEqual(4.5);
          }
          expect(contrast(color, on), `text on ${r + g + b}`).toBeGreaterThanOrEqual(4.5);
        }
  }
});

test("black, white and grey filaments leave the interface neutral", () => {
  for (const color of ["000000", "FFFFFF", "8A8D8F"]) {
    expect(accent(color, INK.light.surfaces, INK.light.ink).color).toBe(INK.light.ink);
  }
});

test("a black part keeps a visible shape", () => {
  expect(shown("000000")).not.toBe("#000000");
});
