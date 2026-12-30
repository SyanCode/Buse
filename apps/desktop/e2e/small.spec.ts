import { expect, needsOrca, test } from "./window";

// A 1366 × 768 laptop at 125 %, without the task bar and the title.
test.use({ viewport: { width: 1000, height: 540 } });

test("the main action stays on screen in a small window", async ({ buse, page }) => {
  needsOrca();
  const seen = async (name: string | RegExp) => {
    await expect(page.locator("footer").getByRole("button", { name })).toBeInViewport({ ratio: 1 });
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    expect(wide).toBeLessThanOrEqual(0);
  };
  await buse.ready();
  await buse.open("cale.stl");
  await buse.start();
  await seen("Découper");
  await buse.slice();
  await buse.answer();
  await seen(/^Simuler l’impression/);
  await page.getByRole("button", { name: /^Simuler l’impression/ }).click();
  await seen("Arrêter");
});
