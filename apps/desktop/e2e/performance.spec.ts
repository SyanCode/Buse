import fs from "node:fs/promises";
import { expect, needsOrca, test } from "./window";

/** A sphere with waves, about 100 mm wide, as a binary STL. */
function heavyModel(rings: number, sectors: number) {
  const point = (ring: number, sector: number) => {
    const up = (Math.PI * ring) / rings;
    const turn = (2 * Math.PI * (sector % sectors)) / sectors;
    const radius = 48 + 2 * Math.sin(12 * up) * Math.sin(12 * turn);
    return [
      radius * Math.sin(up) * Math.cos(turn),
      radius * Math.sin(up) * Math.sin(turn),
      radius * Math.cos(up),
    ];
  };
  const count = 2 * sectors * (rings - 1);
  const file = Buffer.alloc(84 + 50 * count);
  file.writeUInt32LE(count, 80);
  let at = 84;
  const triangle = (...corners: number[][]) => {
    corners.flat().forEach((value, index) => file.writeFloatLE(value, at + 12 + 4 * index));
    at += 50;
  };
  for (let ring = 0; ring < rings; ring++) {
    for (let sector = 0; sector < sectors; sector++) {
      const [a, b] = [point(ring, sector), point(ring, sector + 1)];
      const [c, d] = [point(ring + 1, sector), point(ring + 1, sector + 1)];
      if (ring > 0) triangle(a, c, b);
      if (ring < rings - 1) triangle(b, c, d);
    }
  }
  return { file, count };
}

test("what the printer says is on screen in less than 300 ms", async ({ buse, page }, info) => {
  needsOrca();
  await buse.ready({}, 2000);
  await buse.open("cale.stl");
  await buse.start();
  await buse.print();
  const waits: number[] = [];
  for (let code = 0x03008010; code < 0x03008017; code++) {
    const text = `0300-${(code & 0xffff).toString(16).toUpperCase()}`;
    const shown = page.evaluate(
      (text) =>
        new Promise<number>((resolve) => {
          new MutationObserver((_, observer) => {
            if (!document.body.textContent!.includes(text)) return;
            observer.disconnect();
            requestAnimationFrame(() => resolve(Date.now()));
          }).observe(document.body, { childList: true, characterData: true, subtree: true });
        }),
      text,
    );
    // Not always at the same moment of the refresh.
    await page.waitForTimeout(150 + 30 * waits.length);
    const start = Date.now();
    await buse.trick({ do: "fail", code });
    waits.push((await shown) - start);
  }
  const measure = `shown after ${waits.join(", ")} ms`;
  info.annotations.push({ type: "measure", description: measure });
  console.log(measure);
  // The first one also draws the failure screen, the others change one line. On a machine without
  // a graphics card the first one is too irregular to judge: docs/performance.md follows it.
  expect(waits.toSorted((a, b) => a - b)[3]).toBeLessThan(300);
});

test("a model of a million triangles opens and turns", async ({ buse }, info) => {
  const { file, count } = heavyModel(708, 708);
  expect(count).toBeGreaterThan(1_000_000);
  const path = info.outputPath("million.stl");
  await fs.writeFile(path, file);
  await buse.ready();
  await buse.start();
  const start = Date.now();
  await buse.drop(path);
  await expect(buse.page.getByText("million", { exact: true })).toBeVisible({ timeout: 30_000 });
  const opened = Date.now() - start;
  const box = (await buse.page.locator("canvas").boundingBox())!;
  await buse.page.mouse.move(box.x + 60, box.y + 60);
  await buse.page.mouse.down();
  const frames = buse.page.evaluate(
    () =>
      new Promise<number>((resolve) => {
        let count = 0;
        const start = performance.now();
        const next = () => {
          count += 1;
          const passed = performance.now() - start;
          if (passed < 3000) requestAnimationFrame(next);
          else resolve((count * 1000) / passed);
        };
        requestAnimationFrame(next);
      }),
  );
  // Without a graphics card one move can take a second: turn for as long as frames are counted.
  let counting = true;
  void frames.finally(() => (counting = false)).catch(() => undefined);
  for (let step = 0; counting; step = (step + 1) % 60) {
    await buse.page.mouse.move(box.x + 60 + 4 * step, box.y + 60 + step);
  }
  const measure = `opened in ${opened} ms, ${(await frames).toFixed(1)} frames per second`;
  info.annotations.push({ type: "measure", description: measure });
  console.log(measure);
  await buse.page.mouse.up();
  await fs.rm(path);
  expect(opened).toBeLessThan(10_000);
});
