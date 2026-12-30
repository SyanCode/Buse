import type { Silhouette } from "./bridge";

type Span = [number, number];

/** Where exactly one of the two rows is filled. */
function difference(a: Span[], b: Span[]): Span[] {
  const edges = [...a, ...b].flat().sort((x, y) => x - y);
  const spans: Span[] = [];
  for (let index = 0; index + 1 < edges.length; index += 2) {
    const [from, to] = [edges[index]!, edges[index + 1]!];
    if (to > from) spans.push([from, to]);
  }
  return spans;
}

const round = (value: number) => Math.round(value * 100) / 100;

/** The part as two SVG paths in mm, y going down: its filled shape and its outline. */
export function drawing({ width, height, rows }: Silhouette): { fill: string; outline: string } {
  const row = height / (rows.length || 1);
  let fill = "";
  let outline = "";
  for (let index = 0; index <= rows.length; index++) {
    const [spans, below] = [rows[index] ?? [], rows[index - 1] ?? []];
    const bottom = round(height - index * row);
    const top = round(bottom - row);
    for (const [from, to] of spans) {
      const [left, right] = [round(from * width), round(to * width)];
      // Rows overlap a little, so no line shows between them.
      fill += `M${left} ${bottom}V${round(top - 0.02)}H${right}V${bottom}Z`;
      outline += `M${left} ${bottom}V${top}M${right} ${bottom}V${top}`;
    }
    for (const [from, to] of difference(spans, below)) {
      outline += `M${round(from * width)} ${bottom}H${round(to * width)}`;
    }
  }
  return { fill, outline };
}

/** Marks of the ruler: a small one, and a larger one with its number. */
export function marks(height: number): { small: number; large: number } {
  if (height <= 12) return { small: 0.5, large: 2 };
  if (height <= 60) return { small: 1, large: 10 };
  return { small: 5, large: 20 };
}

/** Height of the last finished layer, from the tops of all layers. */
export function printedHeight(layers: number[], layer: number | null): number {
  if (!layer) return 0;
  // The layer being printed is not finished yet.
  return layers[Math.min(layer, layers.length) - 2] ?? 0;
}
