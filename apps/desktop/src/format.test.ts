import { expect, test } from "vitest";
import { difference, duration, typography, weight } from "./format";

test("durations", () => {
  expect(duration(7800, "fr")).toBe("2 h 10".replaceAll(" ", "\u00a0"));
  expect(duration(7800, "en")).toBe("2 h 10 min".replaceAll(" ", "\u00a0"));
  expect(duration(3, "fr")).toBe("1\u00a0min");
  expect(duration(3600, "fr")).toBe("1\u00a0h\u00a000");
});

test("differences", () => {
  expect(difference(1320, "fr")).toBe("+\u00a022\u00a0min");
  expect(difference(-480, "fr")).toBe("−\u00a08\u00a0min");
  expect(difference(10, "fr")).toBeNull();
});

test("weights use the decimal mark of the language", () => {
  expect(weight(12.34, "fr")).toBe("12,3\u00a0g");
  expect(weight(12.34, "en")).toBe("12.3\u00a0g");
});

test("French typography", () => {
  expect(typography("C'est bien du PETG ?")).toBe("C’est bien du PETG\u00a0?");
  expect(typography("« Solide » : 30 %")).toBe("«\u00a0Solide\u00a0»\u00a0: 30\u00a0%");
});
