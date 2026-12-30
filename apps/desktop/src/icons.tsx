/** Drawn for Buse on a 20 px grid, with one line width. */
const SHAPES = {
  nozzle: "M6 3h8v5H6zM7 8l1.6 5h2.8L13 8M10 13v1.5M5 17.5h10",
  spool: "M10 2.75a7.25 7.25 0 1 0 0 14.5a7.25 7.25 0 1 0 0-14.5M10 7.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5M17.25 10v7.25H13",
  plate: "M3 12.5l7-4 7 4-7 4zM10 3v5.5M7.5 6L10 8.5 12.5 6",
  brim: "M7 4h6v9H7zM2.5 16.5h15M4.5 13.5h11",
  camera: "M2.75 6h10.5v8.5H2.75zM13.25 9l4-2.25v7L13.25 11.5",
  light: "M7.5 14.5h5M8.25 17h3.5M7.5 14.5c0-2-2.25-2.75-2.25-6a4.75 4.75 0 0 1 9.5 0c0 3.25-2.25 4-2.25 6",
  ok: "M4 10.5l4 4 8-9",
  warn: "M10 3L18 17H2zM10 8v4.5M10 14.6v.4",
  ask: "M7 7.5a3 3 0 1 1 4.4 2.65c-.95.5-1.4 1-1.4 2.1M10 14.9v.4",
  block: "M5 5l10 10M15 5L5 15",
  plus: "M10 4v12M4 10h12",
  copy: "M7 7h9.5v9.5H7zM13 7V3.5H3.5V13H7",
  trash: "M3.5 5.5h13M8 5.5v-2h4v2M5 5.5l.75 11.5h8.5L15 5.5M8.5 8.5v5.5M11.5 8.5v5.5",
  turn: "M15.5 6.5A6.75 6.75 0 1 0 16.75 10M16 3v4h-4",
  lay: "M3 16.5h14M6 13.5L4 5.5l9-2 2 8zM10 9.5v4",
  undo: "M4 8h8a4.25 4.25 0 0 1 0 8.5H7M7 4.5L3.5 8 7 11.5",
  search: "M9 3.5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0-11M13 13l4 4",
  pause: "M7 4v12M13 4v12",
  resume: "M6 4l10 6-10 6z",
  stop: "M5 5h10v10H5z",
  back: "M12 4l-6 6 6 6",
  next: "M8 4l6 6-6 6",
  open: "M2.75 15.5v-11H8l1.5 2h7.75v9z",
  link: "M11 4h5v5M16 4l-7 7M13.5 11.5V16H4V6.5h4.5",
} as const;

export type IconName = keyof typeof SHAPES;

export function Icon({ name, label }: { name: IconName; label?: string }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 20 20"
      width="20"
      height="20"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      <path d={SHAPES[name]} />
    </svg>
  );
}
