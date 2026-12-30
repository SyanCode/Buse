import { defineConfig } from "@playwright/test";
import { installed } from "./e2e/window";

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  // Without a graphics card, two windows drawing in 3D leave nothing for each other.
  workers: process.env.CI ? 1 : undefined,
  timeout: process.env.CI ? 120_000 : 60_000,
  expect: { timeout: 10_000 },
  use: {
    actionTimeout: process.env.CI ? 30_000 : 15_000,
    viewport: { width: 1240, height: 800 },
    locale: "fr-FR",
    launchOptions: { ...installed, args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] },
  },
  projects: [
    { name: "screens", testIgnore: "performance.spec.ts" },
    // Alone: next to other tests, it would time a busy machine.
    {
      name: "performance",
      testMatch: "performance.spec.ts",
      dependencies: ["screens"],
      workers: 1,
    },
  ],
});
