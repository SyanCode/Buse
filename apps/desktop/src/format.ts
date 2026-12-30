/** Numbers as people read them. A space that must not break is written `\u00a0`. */

export type Language = "fr" | "en";

const number = (value: number, digits: number, language: Language) =>
  value.toLocaleString(language, { maximumFractionDigits: digits }).replaceAll("\u202f", "\u00a0");

/** `2 h 10`, `45 min` */
export function duration(seconds: number, language: Language): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 60) return `${minutes}\u00a0min`;
  const [hours, rest] = [Math.floor(minutes / 60), String(minutes % 60).padStart(2, "0")];
  return language === "fr" ? `${hours}\u00a0h\u00a0${rest}` : `${hours}\u00a0h\u00a0${rest}\u00a0min`;
}

export const weight = (grams: number, language: Language) =>
  `${number(grams, grams < 100 ? 1 : 0, language)}\u00a0g`;

export const length = (mm: number, language: Language, digits = 1) =>
  `${number(mm, digits, language)}\u00a0mm`;

export const degrees = (value: number) => `${Math.round(value)}\u00a0°C`;

export const size = (values: number[], language: Language) =>
  `${values.map((value) => number(value, 1, language)).join("\u00a0×\u00a0")}\u00a0mm`;

export const megabytes = (bytes: number) => Math.round(bytes / 1e6);

export const clock = (at: number, language: Language) =>
  new Date(at).toLocaleTimeString(language, { hour: "2-digit", minute: "2-digit" });

export const day = (at: number, language: Language) =>
  new Date(at).toLocaleDateString(language, { day: "numeric", month: "long", year: "numeric" });

/** `+ 22 min`, `− 8 min`, or nothing when it makes no difference. */
export function difference(seconds: number, language: Language): string | null {
  if (Math.abs(seconds) < 30) return null;
  return `${seconds > 0 ? "+" : "−"}\u00a0${duration(Math.abs(seconds), language)}`;
}

/** French spacing before double punctuation, and around units. */
export const typography = (text: string) =>
  text
    .replace(/ ([?!:;»%])/g, "\u00a0$1")
    .replace(/« /g, "«\u00a0")
    .replace(/(\d) (?=(mm|cm|g|h|min|s|Mo|°C|%)(\W|$))/g, "$1\u00a0")
    .replaceAll("'", "’");
