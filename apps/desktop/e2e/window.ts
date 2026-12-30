import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import { test as base, expect, type Page, type TestInfo } from "@playwright/test";

export const ROOT = path.resolve(import.meta.dirname, "../../..");
const EXE = process.platform === "win32" ? ".exe" : "";
export const program = (name: string) => path.join(ROOT, "target/debug", name + EXE);
const HARNESS = program("buse-harness");
const FIRST_PORT = 47300;
/** Slicing for real needs OrcaSlicer: `BUSE_ORCA` says where it is. */
export const ORCA = process.env.BUSE_ORCA;

export const model = (name: string) => path.join(import.meta.dirname, "models", name);

/** Replaces what Tauri puts in the page. Everything behind it is the real core. */
function bridge() {
  let next = 1;
  const callbacks = new Map<number, (data: unknown) => void>();
  const listeners = new Map<number, { event: string; handler: number }>();
  const tell = (event: string, payload: unknown) => {
    for (const [id, listener] of listeners) {
      if (listener.event === event) callbacks.get(listener.handler)?.({ event, id, payload });
    }
  };
  const chosen: string[] = [];
  const calls: string[] = [];
  const invoke = async (command: string, input: Record<string, unknown> = {}) => {
    if (command === "plugin:event|listen") {
      const id = next++;
      listeners.set(id, { event: input["event"] as string, handler: input["handler"] as number });
      return id;
    }
    if (command === "plugin:event|unlisten") {
      listeners.delete(input["eventId"] as number);
      return null;
    }
    if (command === "plugin:dialog|open") return chosen.shift() ?? null;
    if (command.startsWith("plugin:opener|")) {
      calls.push(String(input["url"]));
      return null;
    }
    const answer = await fetch(`/invoke/${command}`, {
      method: "POST",
      body: JSON.stringify(input),
    });
    if (answer.status === 409) throw await answer.json();
    if (!answer.ok) throw new Error(`${command}: ${await answer.text()}`);
    const json = answer.headers.get("content-type")?.includes("json");
    return json ? answer.json() : answer.arrayBuffer();
  };
  Object.assign(window, {
    __TAURI_INTERNALS__: {
      invoke,
      transformCallback(callback: (data: unknown) => void) {
        callbacks.set(next, callback);
        return next++;
      },
      unregisterCallback: (id: number) => callbacks.delete(id),
    },
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => undefined },
    test: { tell, chosen, calls },
  });
  const follow = async () => {
    let revision = 0;
    let picture: number | null = null;
    for (;;) {
      const news = await fetch(`/changes/${revision}`).then((answer) => answer.json());
      if (news.revision !== revision) tell("view", news.view);
      if (news.picture !== null && news.picture !== picture) tell("picture", null);
      ({ revision, picture } = news);
      // The same rhythm as the application.
      await new Promise((resume) => setTimeout(resume, 100));
    }
  };
  addEventListener("load", () => void follow().catch(() => undefined));
}

export class Buse {
  constructor(
    readonly page: Page,
    private readonly address: string,
  ) {}

  private async post(where: string, data: unknown) {
    const answer = await this.page.request.post(`${this.address}${where}`, { data });
    expect(answer.ok(), `${where} ${JSON.stringify(data)}: ${await answer.text()}`).toBe(true);
    return answer;
  }

  /** Asks the core directly, to reach a situation without going through every screen. */
  request = (request: object) => this.post("/invoke/request", { request });
  trick = (trick: object) => this.post("/trick", trick);
  view = async () => (await this.post("/invoke/view", {})).json();

  async start() {
    await this.page.goto(this.address);
    await expect(this.page.locator("#root > *").first()).toBeVisible();
  }

  /** What a returning person finds: a connected simulator and a mounted spool. */
  async ready(spool: object = {}, layer = 60) {
    await this.request({
      do: "setPreferences",
      preferences: { language: "fr", theme: null, assistantActions: false, warned: true },
    });
    await this.trick({ do: "connect", layer });
    await this.request({
      do: "saveSpool",
      spool: {
        id: 0,
        material: "petg",
        brand: "Atelier",
        colorName: "Orange",
        color: "F07522",
        transparent: false,
        remaining: 640,
        nozzle: null,
        ...spool,
      },
    });
  }

  open = (name: string) => this.request({ do: "import", path: model(name), replace: false });

  /** Drops files on the window, as the system does. */
  async drop(...paths: string[]) {
    await this.page.evaluate((paths) => {
      const { tell } = (window as unknown as { test: { tell: Function } }).test;
      tell("tauri://drag-enter", { paths });
      tell("tauri://drag-drop", { paths });
    }, paths);
  }

  /** From an open model to the list of checks. */
  async slice() {
    await this.page.getByRole("button", { name: "Découper" }).click();
    await this.page.getByRole("button", { name: "Vérifier avant d’imprimer" }).click({
      timeout: 60_000,
    });
  }

  /** Tells the printer about the spool, then answers every question. */
  async answer() {
    const known = this.page.getByText("L’imprimante connaît cette bobine.");
    if (!(await known.isVisible())) {
      await this.page.getByRole("button", { name: "Corriger sur l’imprimante" }).click();
      await expect(known).toBeVisible();
    }
    for (const question of await this.page.getByRole("checkbox").all()) await question.check();
  }

  async print() {
    await this.slice();
    await this.answer();
    await this.page.getByRole("button", { name: /^Simuler l’impression/ }).click();
    await expect(this.page.getByRole("progressbar", { name: "Hauteur imprimée" })).toBeVisible({
      timeout: 20_000,
    });
  }
}

/** Starts the core. `relay` is the folder where the browser helper finds it. */
export async function startCore(info: TestInfo, relay?: string) {
  const port = FIRST_PORT + info.parallelIndex * 100 + (info.workerIndex % 100);
  const window = path.join(import.meta.dirname, "../dist");
  const program = spawn(HARNESS, [String(port), window, ...(ORCA ? [ORCA] : [])], {
    stdio: ["ignore", "pipe", "inherit"],
    env: relay ? { ...process.env, BUSE_RELAY: relay } : process.env,
  });
  await new Promise<void>((resolve, reject) => {
    program.stdout.once("data", () => resolve());
    program.once("exit", (code) => reject(new Error(`the harness stopped: ${code}`)));
    program.once("error", reject);
  });
  program.removeAllListeners("exit");
  return { address: `http://127.0.0.1:${port}`, stop: () => program.kill() };
}

export const test = base.extend<{ buse: Buse }>({
  buse: async ({ page }, use, info) => {
    const core = await startCore(info);
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(String(error)));
    await page.addInitScript(bridge);
    await use(new Buse(page, core.address));
    core.stop();
    expect(errors).toEqual([]);
  },
});

export { expect };
export const needsOrca = () => test.skip(!ORCA, "BUSE_ORCA is not set");
export const installed = existsSync("/opt/pw-browsers/chromium")
  ? { executablePath: "/opt/pw-browsers/chromium" }
  : {};
