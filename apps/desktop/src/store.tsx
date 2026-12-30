import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import {
  ask,
  getCatalogue,
  getPicture,
  getView,
  onPicture,
  onView,
  type Catalogue,
  type Failure,
  type Print,
  type Request,
  type Spool,
  type View,
} from "./bridge";
import { speech, systemLanguage, type Speech } from "./text";

export type Panel =
  | { name: "history" | "guides" | "preferences" | "connect" | "spools" | "engine" | "settings" }
  | { name: "guide"; guide: "load" | "clean" | "stuck" };

export interface Buse {
  view: View;
  catalogue: Catalogue;
  speech: Speech;
  /** Asks the core. `undefined` means it refused, and the reason is already on screen. */
  act: (request: Request) => Promise<string | null | undefined>;
  attempt: <T>(work: Promise<T>) => Promise<T | undefined>;
  open: (panel: Panel | null) => void;
  mounted: Spool | null;
}

export const BuseContext = createContext<Buse | null>(null);

export function useBuse(): Buse {
  const buse = useContext(BuseContext);
  if (!buse) throw new Error("used outside of the window");
  return buse;
}

/** Follows the core for as long as the window lives. */
export function useCore() {
  const [view, setView] = useState<View | null>(null);
  const [catalogue, setCatalogue] = useState<Catalogue | null>(null);
  const [failure, setFailure] = useState<Failure | null>(null);
  useEffect(() => {
    void getCatalogue().then(setCatalogue);
    // Listen first: nothing that changes meanwhile is missed.
    const stop = onView(setView);
    void stop.then(getView).then((first) => setView((latest) => latest ?? first));
    return () => void stop.then((stop) => stop());
  }, []);
  const attempt = async <T,>(work: Promise<T>): Promise<T | undefined> => {
    try {
      const result = await work;
      setFailure(null);
      return result;
    } catch (failure) {
      const known = typeof failure === "object" && failure !== null && "kind" in failure;
      setFailure(known ? (failure as Failure) : { kind: "invalid" });
      return undefined;
    }
  };
  const act = (request: Request) => attempt(ask(request));
  return { view, catalogue, failure, dismissFailure: () => setFailure(null), attempt, act };
}

export const languageOf = (view: View): Speech =>
  speech(view.preferences.language ?? systemLanguage());

export const mountedSpool = (view: View): Spool | null =>
  view.spools.find((spool) => spool.id === view.mounted?.id) ?? null;

export interface Picture {
  url: string;
  at: number;
}

const PictureContext = createContext<Picture | null>(null);
export const usePicture = () => useContext(PictureContext);

/** Keeps the last image of the camera, and when it came. */
export function PictureProvider({ children }: { children: ReactNode }) {
  const [picture, setPicture] = useState<Picture | null>(null);
  useEffect(() => {
    const stop = onPicture(async () => {
      const jpeg = await getPicture();
      if (!jpeg.byteLength) return;
      const url = URL.createObjectURL(new Blob([jpeg], { type: "image/jpeg" }));
      setPicture((last) => {
        // The image on screen still needs the last address until the next one is drawn.
        if (last) setTimeout(() => URL.revokeObjectURL(last.url), 1000);
        return { url, at: Date.now() };
      });
    });
    return () => void stop.then((stop) => stop());
  }, []);
  return <PictureContext value={picture}>{children}</PictureContext>;
}

/** The material and colour, as said on the box. */
export function spoolName({ t }: Speech, spool: Spool | Print["spool"]): string {
  const name = [t.material[spool.material], spool.colorName.toLowerCase()].filter(Boolean);
  return name.join(" ");
}
