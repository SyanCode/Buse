import { expect, test } from "vitest";
import { en } from "./en";
import { fr } from "./fr";

const paths = (value: unknown, path = ""): string[] =>
  value && typeof value === "object"
    ? Object.entries(value).flatMap(([key, item]) => paths(item, `${path}.${key}`))
    : [path];

test("both languages say the same things", () => {
  expect(paths(en).sort()).toEqual(paths(fr).sort());
});

test("texts avoid the words of advertising", () => {
  const all = JSON.stringify([fr, en]).toLowerCase();
  for (const word of ["boost", "simplifi", "fluide", "seamless", "effortless", "!"]) {
    expect(all).not.toContain(word);
  }
});
