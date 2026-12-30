import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { contrast } from "./accent";
import { INK } from "./theme";

const css = readFileSync(new URL("./style.css", import.meta.url), "utf8");

function tokens(theme: "light" | "dark") {
  const start = css.indexOf(theme === "light" ? ":root {" : ':root[data-theme="dark"] {');
  const block = css.slice(start, css.indexOf("}", start));
  return (name: string) => {
    const value = new RegExp(`--${name}:\\s*(#[0-9a-f]{6})`).exec(block)?.[1];
    if (!value) throw new Error(`--${name} is missing in the ${theme} theme`);
    return value;
  };
}

for (const theme of ["light", "dark"] as const) {
  test(`the ${theme} theme is the one colours are computed for`, () => {
    const token = tokens(theme);
    expect([token("surface"), token("ground"), token("sunken")]).toEqual(INK[theme].surfaces);
    expect(token("ink")).toBe(INK[theme].ink);
  });

  test(`text can be read in the ${theme} theme`, () => {
    const token = tokens(theme);
    for (const surface of ["surface", "ground", "sunken"].map(token)) {
      for (const text of ["ink", "quiet", "bad", "warn"].map(token)) {
        expect(contrast(text, surface), `${text} on ${surface}`).toBeGreaterThanOrEqual(4.5);
      }
      // The outline of fields and controls.
      expect(contrast(token("edge"), surface)).toBeGreaterThanOrEqual(3);
    }
  });
}
