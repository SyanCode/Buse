import { useEffect, useSyncExternalStore } from "react";
import { accent } from "./accent";
import type { Preferences, Spool } from "./bridge";

/** Must match the two themes in `style.css`: a test compares them. */
export const INK = {
  light: { surfaces: ["#ffffff", "#f5f5f2", "#ebebe7"], ink: "#1d1f21" },
  dark: { surfaces: ["#1f2224", "#17191b", "#2a2e31"], ink: "#ececea" },
};

const system = globalThis.matchMedia?.("(prefers-color-scheme: dark)");
const watchSystem = (changed: () => void) => {
  system.addEventListener("change", changed);
  return () => system.removeEventListener("change", changed);
};

/** Applies the theme and the colour of the mounted filament to the whole window. */
export function useTheme(theme: Preferences["theme"], spool: Spool | null): "light" | "dark" {
  const dark = useSyncExternalStore(watchSystem, () => system.matches);
  const used = theme ?? (dark ? "dark" : "light");
  const filament = spool && !spool.transparent ? spool.color : null;
  useEffect(() => {
    const { surfaces, ink } = INK[used];
    const { color, on } = accent(filament, surfaces, ink);
    const root = document.documentElement;
    root.dataset.theme = used;
    root.style.setProperty("--accent", color);
    root.style.setProperty("--on-accent", on);
  }, [used, filament]);
  return used;
}
