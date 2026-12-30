/**
 * The colour of the interface comes from the mounted filament. Any colour can be mounted, so it is
 * made lighter or darker until text in it, and on it, can be read.
 */

type Rgb = [number, number, number];

const READABLE = 4.5;
/** Below this, a filament is black, grey or white: it gives no colour to the interface. */
const COLOURLESS = 0.03;

const toLinear = (value: number) =>
  value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
const fromLinear = (value: number) =>
  value <= 0.0031308 ? value * 12.92 : 1.055 * value ** (1 / 2.4) - 0.055;

export function parse(hex: string): Rgb {
  const value = Number.parseInt(hex.replace("#", ""), 16);
  return [(value >> 16) / 255, ((value >> 8) & 255) / 255, (value & 255) / 255];
}

export function write([r, g, b]: Rgb): string {
  const part = (value: number) =>
    Math.round(Math.min(1, Math.max(0, value)) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${part(r)}${part(g)}${part(b)}`;
}

/** Björn Ottosson's Oklab, as lightness, chroma and hue. */
export function toOklch(rgb: Rgb): Rgb {
  const [r, g, b] = rgb.map(toLinear) as Rgb;
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const x = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const y = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    Math.hypot(x, y),
    Math.atan2(y, x),
  ];
}

export function fromOklch([lightness, chroma, hue]: Rgb): Rgb {
  const x = chroma * Math.cos(hue);
  const y = chroma * Math.sin(hue);
  const l = (lightness + 0.3963377774 * x + 0.2158037573 * y) ** 3;
  const m = (lightness - 0.1055613458 * x - 0.0638541728 * y) ** 3;
  const s = (lightness - 0.0894841775 * x - 1.291485548 * y) ** 3;
  return [
    fromLinear(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
    fromLinear(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
    fromLinear(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
  ].map((value) => Math.min(1, Math.max(0, value || 0))) as Rgb;
}

const luminance = (hex: string) => {
  const [r, g, b] = parse(hex).map(toLinear) as Rgb;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

export function contrast(a: string, b: string): number {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y) as [number, number];
  return (high + 0.05) / (low + 0.05);
}

export interface Accent {
  /** For lines, text and fills. */
  color: string;
  /** For text on top of it. */
  on: string;
}

/** `surfaces` are the backgrounds it is used on, `ink` the colour of plain text. */
export function accent(filament: string | null, surfaces: string[], ink: string): Accent {
  const paper = surfaces[0] ?? "#ffffff";
  const neutral = { color: ink, on: paper };
  if (!filament) return neutral;
  const [lightness, chroma, hue] = toOklch(parse(filament));
  if (chroma < COLOURLESS) return neutral;
  const step = luminance(ink) > luminance(paper) ? 0.01 : -0.01;
  for (let level = lightness; level > 0 && level < 1; level += step) {
    const color = write(fromOklch([level, chroma, hue]));
    if (surfaces.every((surface) => contrast(color, surface) >= READABLE)) {
      const on = contrast(color, "#ffffff") >= READABLE ? "#ffffff" : "#101112";
      return { color, on };
    }
  }
  return neutral;
}

/** The colour of the parts in 3D: pure black and pure white would hide their shape. */
export function shown(filament: string): string {
  const [lightness, chroma, hue] = toOklch(parse(filament));
  return write(fromOklch([Math.min(0.93, Math.max(0.3, lightness)), chroma, hue]));
}
