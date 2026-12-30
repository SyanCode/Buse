/** The only door to the core. Its types mirror `crates/core/src/app`. */

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";

export type Quality = "fast" | "normal" | "strong";
export type Hold = "auto" | "brim";
export type Material = "pla" | "plaMatte" | "plaSilk" | "petg" | "petgHf" | "tpu";
export type Level = "ok" | "warn" | "ask" | "block";
export type Quaternion = [number, number, number, number];
export type Triple = [number, number, number];

export interface Heat {
  nozzle: number;
  nozzleMin: number;
  nozzleMax: number;
  bed: number;
}

export type Kind =
  | { type: "switch" }
  | { type: "number"; min: number; max: number }
  | { type: "percent"; max: number }
  | { type: "choice"; values: string[] };

export interface Catalogue {
  materials: { id: Material; family: string; heat: Heat }[];
  qualities: Record<Quality, Record<string, string>>;
  settings: { key: string; kind: Kind; common: boolean }[];
  volume: Triple;
  engine: { version: string; size: number | null };
  version: string;
}

export interface Spool {
  id: number;
  material: Material;
  brand: string;
  colorName: string;
  color: string;
  transparent: boolean;
  remaining: number;
  nozzle: number | null;
}

export type Phase =
  | { kind: "idle" | "preparing" | "printing" | "paused" | "finished" | "failed" }
  | { kind: "other"; raw: string };

export interface PrinterState {
  phase: Phase;
  nozzle: number | null;
  nozzleTarget: number | null;
  bed: number | null;
  bedTarget: number | null;
  layer: number | null;
  totalLayers: number | null;
  percent: number | null;
  remainingMinutes: number | null;
  job: string | null;
  spool: { material: string; color: string | null } | null;
  light: boolean | null;
  error: string | null;
  developerMode: "looksOn" | "looksOff" | "unknown";
}

export interface Printer {
  serial: string;
  host: string;
  simulated: boolean;
  link: "connecting" | "online" | "lost" | "codeRefused" | "wrongPrinter";
  heardAt: number | null;
  state: PrinterState | null;
  cameraError: string | null;
}

export interface Transform {
  x: number;
  y: number;
  rotation: Quaternion;
  scale: number;
}

export interface Item {
  id: number;
  name: string;
  model: string;
  transform: Transform;
  size: Triple;
  fits: boolean;
}

export interface Change {
  key: string;
  value: string;
  origin: "file" | "hand";
}

export interface SliceResult {
  seconds: number;
  grams: number;
  layers: number;
  height: number | null;
  nozzle: number;
  bed: number;
  overhangs: boolean;
  supports: boolean;
}

export type SliceError =
  | { kind: "setting"; key: string }
  | { kind: "engine" | "unreadable"; log: string }
  | { kind: "tooBig" | "timedOut" }
  | { kind: "failed"; code: number | null; log: string };

export type InstallError =
  | { kind: "notAvailable" | "altered" }
  | { kind: "download" | "unpack"; detail: string };

export type Check = { level: Level } & (
  | { id: "printer"; online: boolean; free: boolean }
  | { id: "access"; known: boolean }
  | {
      id: "filament";
      file: string;
      spool: string | null;
      nozzle: number;
      nozzleMin: number;
      nozzleMax: number;
    }
  | { id: "declared"; material: string | null; color: string | null }
  | { id: "machine"; nozzle: number | null; plate: string }
  | { id: "quantity"; needed: number; left: number }
  | { id: "volume" | "overhangs" | "rightSpool" | "flowing" | "emptyPlate" }
);

export type Launch =
  | { kind: "sending"; sent: number; total: number }
  | { kind: "starting" | "changed" | "unconfirmed" }
  | { kind: "notSent"; detail: string }
  | { kind: "refused"; code: string | null };

export interface Print {
  id: number;
  title: string;
  started: number;
  ended: number | null;
  status: "running" | "finished" | "failed" | "stopped" | "unknown";
  simulated: boolean;
  spool: Spool;
  quality: Quality;
  changes: Change[];
  seconds: number;
  grams: number;
  lastLayer: number;
  layerCount: number;
  photo: boolean;
  verdict: "good" | "bad" | null;
  reason: string;
}

export interface Silhouette {
  width: number;
  height: number;
  rows: [number, number][][];
}

export interface Job extends Print {
  layers: number[];
  silhouette: Silhouette;
  sticks: boolean | null;
}

export interface Preferences {
  language: "fr" | "en" | null;
  theme: "light" | "dark" | null;
  assistantActions: boolean;
  warned: boolean;
}

export interface OpenFile {
  name: string;
  plates: number;
  plate: number;
  material: string | null;
  ignoredCode: [string, string][];
  ignoredParts: number;
}

export interface View {
  preferences: Preferences;
  printer: Printer | null;
  search: {
    running: boolean;
    found: { serial: string; host: string; name: string | null; a1Mini: boolean | null }[] | null;
  };
  engine: {
    ready: boolean;
    ours: boolean;
    path: string | null;
    received: number | null;
    error: InstallError | null;
  };
  spools: Spool[];
  mounted: { id: number; right: boolean; flowing: boolean } | null;
  plate: {
    items: Item[];
    quality: Quality;
    hold: Hold;
    changes: Change[];
    source: { site: string | null; url: string | null } | null;
    canRestore: boolean;
    file: OpenFile | null;
  };
  slicing: {
    since: number | null;
    error: SliceError | null;
    others: Partial<Record<Quality, { seconds: number; grams: number }>>;
    result: SliceResult | null;
  };
  checks: Check[] | null;
  checking: boolean;
  launch: Launch | null;
  printing: boolean;
  job: Job | null;
  asked: "prepare" | "print" | "stop" | null;
  history: Print[];
  calls: { at: number; source: string; tool: string; result: string }[];
}

export type Request =
  | { do: "connect"; host: string; serial: string; code: string }
  | { do: "watch" | "light"; on: boolean }
  | { do: "chooseEngine"; path: string | null }
  | { do: "saveSpool"; spool: Spool }
  | { do: "removeSpool" | "duplicate" | "remove" | "again" | "forget"; id: number }
  | { do: "mount"; id: number | null }
  | { do: "flowing"; yes: boolean }
  | { do: "import"; path: string; replace: boolean }
  | { do: "choosePlate"; index: number }
  | { do: "move"; id: number; transform: Transform }
  | { do: "setQuality"; quality: Quality }
  | { do: "setHold"; hold: Hold }
  | { do: "setSetting"; key: string; value: string | null }
  | {
      do: "print";
      ticket: string;
      answers: { emptyPlate: boolean; rightSpool: boolean; flowing: boolean };
    }
  | { do: "judge"; id: number; verdict: "good" | "bad" | null; reason: string }
  | { do: "setPreferences"; preferences: Preferences }
  | {
      do:
        | "search"
        | "demo"
        | "reconnect"
        | "disconnect"
        | "installEngine"
        | "cancelInstall"
        | "declare"
        | "clear"
        | "restore"
        | "slice"
        | "cancelSlice"
        | "check"
        | "leaveCheck"
        | "cancelLaunch"
        | "dismissLaunch"
        | "pause"
        | "resume"
        | "stop"
        | "dismissAsked"
        | "sticks"
        | "dismissJob"
        | "checkUpdate";
    };

export type Failure =
  | {
      kind: "import";
      reason:
        | { kind: "notFound" | "alreadySliced" | "tooBig" | "unreadable" | "empty" }
        | { kind: "format"; extension: string };
    }
  | { kind: "refused"; code: string | null }
  | { kind: "link"; address: string }
  | { kind: "vault" | "camera" | "network" | "storage"; detail: string }
  | {
      kind:
        | "invalid"
        | "notConnected"
        | "unconfirmed"
        | "blocked"
        | "notAnswered"
        | "expired"
        | "disabled";
    };

export const ask = (request: Request) => invoke<string | null>("request", { request });
export const getView = () => invoke<View>("view");
export const getCatalogue = () => invoke<Catalogue>("catalogue");
export const getModel = (hash: string) => invoke<ArrayBuffer>("model", { hash });
export const getPicture = () => invoke<ArrayBuffer>("picture");
export const getPhoto = (id: number) => invoke<ArrayBuffer>("photo", { id });
export const getLinks = () => 
  invoke<{ browser: boolean; extension: string | null; assistant: string | null }>("links");
export const linkBrowser = (on: boolean) => invoke<void>("link_browser", { on });

export const onView = (use: (view: View) => void) =>
  listen<View>("view", (event) => use(event.payload));
export const onPicture = (use: () => void) => listen("picture", use);
export const onMinimized = (use: (minimized: boolean) => void) =>
  listen<boolean>("minimized", (event) => use(event.payload));

/** Files dropped on the window. `over` says whether something is held above it. */
export async function onDrop(over: (over: boolean) => void, drop: (paths: string[]) => void) {
  const stops = await Promise.all([
    listen("tauri://drag-enter", () => over(true)),
    listen("tauri://drag-leave", () => over(false)),
    listen<{ paths: string[] }>("tauri://drag-drop", (event) => {
      over(false);
      drop(event.payload.paths);
    }),
  ]);
  return () => stops.forEach((stop) => stop());
}

export const chooseModel = () =>
  open({ filters: [{ name: "STL, 3MF, OBJ", extensions: ["stl", "3mf", "obj"] }] });
export const chooseProgram = () => open({});
export const openLink = (address: string) =>
  openUrl(address).catch(() => {
    throw { kind: "link", address } satisfies Failure;
  });
