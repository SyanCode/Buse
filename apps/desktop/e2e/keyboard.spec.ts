import type { Page } from "@playwright/test";
import { expect, needsOrca, test, type Buse } from "./window";

/** Presses Tab until the control whose name matches has the focus, and checks that it shows. */
async function reach(page: Page, name: string) {
  for (let presses = 0; presses < 60; presses++) {
    await page.keyboard.press("Tab");
    const focused = page.locator(":focus");
    if ((await focused.count()) === 0) continue;
    const matches = await focused.evaluate((node, name) => {
      const labels = (node as HTMLInputElement).labels;
      const text = [node.getAttribute("aria-label"), node.textContent, labels?.[0]?.textContent];
      return text.some((text) => text && new RegExp(name).test(text));
    }, name);
    if (!matches) continue;
    const outline = await focused.evaluate((node) => {
      const shown = node.matches("input") ? (node.closest("label") ?? node) : node;
      return [node, shown].some((node) => getComputedStyle(node).outlineStyle !== "none");
    });
    expect(outline, `no visible focus on ${name}`).toBe(true);
    return;
  }
  throw new Error(`${name} cannot be reached with Tab`);
}

async function checkEverything(page: Page, buse: Buse) {
  await reach(page, "Corriger sur l’imprimante");
  await page.keyboard.press("Enter");
  await expect(page.getByText("L’imprimante connaît cette bobine.")).toBeVisible();
  for (const question of ["cette bobine", "sorti de la buse", "plateau est vide"]) {
    await reach(page, question);
    await page.keyboard.press("Space");
  }
  expect((await buse.view()).checking).toBe(true);
}

test("everything up to the print works with the keyboard alone", async ({ buse, page }) => {
  needsOrca();
  await buse.ready({}, 400);
  await buse.open("cale.stl");
  await buse.start();
  await reach(page, "^Normal$");
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("radio", { name: "Solide" })).toBeChecked();
  await reach(page, "^Découper");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Vérifier avant d’imprimer" })).toBeVisible({
    timeout: 40_000,
  });
  await reach(page, "Vérifier avant d’imprimer");
  await page.keyboard.press("Enter");
  await checkEverything(page, buse);
  await reach(page, "^Simuler l’impression");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("progressbar", { name: "Hauteur imprimée" })).toBeVisible({
    timeout: 20_000,
  });
});
