import fs from "node:fs/promises";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";
import { chromium } from "@playwright/test";
import { expect, installed, model, program, ROOT, startCore, test as base } from "./window";

const HOST = "io.github.syancode.buse";
const ID = "npbhaohocjpbbamgcbpemiaonhkbpckm";

// Windows finds the helper through the registry, which a test must not change.
base.skip(process.platform !== "linux", "the helper is declared in a folder on Linux only");

/** A browser with the extension, the real helper, and a site that serves the test models. */
const test = base.extend<{ linked: boolean; world: World }>({
  linked: true,
  world: async ({ linked }, use, info) => {
    const home = info.outputPath("home");
    const profile = info.outputPath("profile");
    const relay = path.join(home, "Buse");
    await fs.mkdir(relay, { recursive: true });
    const core = await startCore(info, relay);
    if (linked) {
      await fs.mkdir(path.join(profile, "NativeMessagingHosts"), { recursive: true });
      // Says where this test keeps its data, whatever the browser does with its environment.
      const helper = path.join(home, "helper.sh");
      const lines = ["#!/bin/sh", `export XDG_DATA_HOME='${home}'`, `exec '${program("buse-browser")}'`];
      await fs.writeFile(helper, lines.join("\n"), { mode: 0o755 });
      const manifest = {
        name: HOST,
        description: "Buse",
        type: "stdio",
        path: helper,
        allowed_origins: [`chrome-extension://${ID}/`],
      };
      const file = path.join(profile, "NativeMessagingHosts", `${HOST}.json`);
      await fs.writeFile(file, JSON.stringify(manifest));
    }
    const site = createServer(async (request, answer) => {
      const file = await fs.readFile(model(path.basename(request.url!))).catch(() => null);
      answer.writeHead(file ? 200 : 403, { "content-type": "application/octet-stream" });
      answer.end(file);
    });
    await new Promise<void>((ready) => site.listen(0, "127.0.0.1", ready));
    const extension = path.join(ROOT, "apps/extension");
    const browser = await chromium.launchPersistentContext(profile, {
      ...installed,
      ...("executablePath" in installed ? {} : { channel: "chromium" }),
      args: [
        `--disable-extensions-except=${extension}`,
        `--load-extension=${extension}`,
        "--lang=fr",
      ],
      env: { ...process.env, LANGUAGE: "fr" } as Record<string, string>,
    });
    // Playwright gives downloads random names. The extension needs what a person would get.
    const control = await browser.newCDPSession(browser.pages()[0]!);
    await control.send("Browser.setDownloadBehavior", {
      behavior: "allow",
      downloadPath: path.join(home, "Downloads"),
    });
    const worker = browser.serviceWorkers()[0] ?? (await browser.waitForEvent("serviceworker"));
    expect(new URL(worker.url()).host).toBe(ID);
    const address = `http://127.0.0.1:${(site.address() as AddressInfo).port}`;
    await use({
      address,
      /** What the browser does when the menu is clicked. Playwright cannot open that menu. */
      click: (name) =>
        worker.evaluate(
          ([linkUrl, pageUrl]) => {
            const { onClicked } = (globalThis as any).chrome.contextMenus;
            onClicked.dispatch({ menuItemId: "open", linkUrl, pageUrl }, {});
          },
          [`${address}/${name}`, `${address}/modele`],
        ),
      popup: async () => {
        const page = await browser.newPage();
        await page.goto(`chrome-extension://${ID}/popup.html`);
        return page;
      },
      badge: () => worker.evaluate(() => (globalThis as any).chrome.action.getBadgeText({})),
      view: async () => (await fetch(`${core.address}/invoke/view`, { method: "POST", body: "{}" })).json(),
    });
    await browser.close();
    site.close();
    core.stop();
  },
});

interface World {
  address: string;
  click: (name: string) => Promise<void>;
  popup: () => Promise<import("@playwright/test").Page>;
  badge: () => Promise<string>;
  view: () => Promise<any>;
}

test("a right click brings the model to Prepare, and goes no further", async ({ world }) => {
  await world.click("cale.stl");
  await expect.poll(async () => (await world.view()).plate.items.length).toBe(1);
  const view = await world.view();
  expect(view.asked).toBe("prepare");
  expect(view.plate.source).toEqual({ site: "127.0.0.1", url: `${world.address}/modele` });
  expect(view.slicing.since).toBeNull();
  expect(view.slicing.result).toBeNull();
  expect(view.calls[0]).toMatchObject({ source: "browser" });
  expect(await world.badge()).toBe("");
  // The popup finds the same file again.
  const popup = await world.popup();
  await expect(popup.getByText("cale.stl")).toBeVisible();
  await popup.getByRole("button", { name: /cale\.stl/ }).click();
  await expect.poll(async () => (await world.view()).calls.length).toBe(2);
});

test("a refused download and a damaged file are explained in the popup", async ({ world }) => {
  await world.click("absent.stl");
  await expect.poll(world.badge).toBe("!");
  const page = await world.popup();
  await expect(page.getByRole("alert")).toContainText(/téléchargement a échoué|download failed/);
  await expect.poll(world.badge).toBe("");
  await page.close();
  await world.click("vide.stl");
  await expect.poll(world.badge).toBe("!");
  await expect((await world.popup()).getByRole("alert")).toContainText(/aucune pièce|no part/);
});

test.describe("without Buse", () => {
  test.use({ linked: false });
  test("the extension says what to do", async ({ world }) => {
    await world.click("cale.stl");
    await expect.poll(world.badge).toBe("!");
    await expect((await world.popup()).getByRole("alert")).toContainText(/Réglages|Settings/);
  });
});
