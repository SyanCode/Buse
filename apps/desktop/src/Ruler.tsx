import { useId, useMemo } from "react";
import type { Silhouette } from "./bridge";
import { drawing, marks } from "./follow";
import { length } from "./format";
import { useSpeech } from "./text";

/** The progress of a print, as a ruler in mm along the part: solid below, only drawn above. */
export function Ruler({ silhouette, done }: { silhouette: Silhouette; done: number }) {
  const { t, language } = useSpeech();
  const clip = useId();
  const { fill, outline } = useMemo(() => drawing(silhouette), [silhouette]);
  const { width, height } = silhouette;
  if (!height) return null;
  const printed = Math.min(done, height);
  const { small, large } = marks(height);
  // One unit is 1/100 of the height, so lines and numbers keep their size.
  const unit = height / 100;
  const scale = 16 * unit;
  const [left, right] = [-scale - 4 * unit, Math.max(width, 30 * unit)];
  const level = height - printed;
  const count = Math.floor(height / small + 1e-6);
  return (
    <svg
      className="ruler"
      viewBox={`${left} ${-5 * unit} ${right - left + unit} ${height + 10 * unit}`}
      role="progressbar"
      aria-label={t.follow.ruler}
      aria-valuemin={0}
      aria-valuemax={Math.round(height * 10) / 10}
      aria-valuenow={Math.round(printed * 10) / 10}
      aria-valuetext={t.follow.printed(length(printed, language), length(height, language))}
    >
      <clipPath id={clip}>
        <rect x={0} width={width} y={level} height={printed} />
      </clipPath>
      {Array.from({ length: count + 1 }, (_, index) => {
        const value = index * small;
        const isLarge = Math.abs(value / large - Math.round(value / large)) < 1e-6;
        const y = height - value;
        return (
          <g key={index} className={value <= printed ? "mark done" : "mark"}>
            <line x1={-(isLarge ? 6 : 3) * unit} x2={-2 * unit + unit} y1={y} y2={y} />
            {isLarge && (
              <text x={-7.5 * unit} y={y + 1.4 * unit} fontSize={4 * unit}>
                {value}
              </text>
            )}
          </g>
        );
      })}
      <path className="outline" d={outline} />
      <path className="fill" d={fill} clipPath={`url(#${clip})`} />
      <line className="level" x1={-unit} x2={right} y1={level} y2={level} />
    </svg>
  );
}
