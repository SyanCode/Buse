import { expect, model, needsOrca, test } from "./window";

test("the first launch settles the essentials one at a time", async ({ buse, page }) => {
  await buse.start();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Bienvenue dans Buse");
  await expect(page.getByText("Reste à portée pendant une impression")).toBeVisible();
  await page.getByRole("button", { name: "J’ai compris" }).click();

  await page.getByRole("button", { name: "Essayer avec une imprimante simulée" }).click();
  await expect(page.getByText("Connectée")).toBeVisible();
  await page.getByRole("button", { name: "Suivant" }).click();

  await expect(page.getByRole("heading", { name: "Moteur de découpe" })).toBeVisible();
  await page.getByRole("button", { name: /Plus tard|Suivant/ }).click();

  await page.getByRole("button", { name: "Ajouter une bobine" }).click();
  await page.getByLabel("Matière").selectOption("PETG");
  await page.getByLabel("Orange").check({ force: true });
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByText("PETG orange")).toBeVisible();
  await page.getByRole("button", { name: "Commencer" }).click();
  await expect(page.getByText("Dépose un fichier STL, 3MF ou OBJ")).toBeVisible();
});

test("a print goes through the three moments", async ({ buse, page }) => {
  needsOrca();
  await buse.ready({}, 120);
  await buse.start();
  await buse.drop(model("cale.stl"));
  await buse.slice();

  await expect(page.getByText("Découpé pour du PETG")).toBeVisible();
  const start = page.getByRole("button", { name: /^Simuler l’impression/ });
  await expect(start).toBeDisabled();
  await page.getByRole("checkbox", { name: /plateau est vide/ }).check();
  await expect(start).toBeDisabled();
  await buse.answer();
  await start.click();

  const ruler = page.getByRole("progressbar", { name: "Hauteur imprimée" });
  await expect(ruler).toBeVisible({ timeout: 20_000 });
  await expect(page.getByRole("img", { name: "Image de la caméra de l’imprimante" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Ça colle ?" })).toBeVisible();
  await page.getByRole("button", { name: "Continuer" }).click();
  await expect(page.getByRole("heading", { name: "Ça colle ?" })).toBeHidden();

  await page.getByRole("button", { name: "Pause" }).click();
  await expect(page.getByRole("heading", { name: "En pause" })).toBeVisible();
  await page.getByRole("button", { name: "Reprendre" }).click();
  await expect(page.getByRole("heading", { name: "C’est fini" })).toBeVisible({ timeout: 30_000 });
  await expect(ruler).toHaveAttribute("aria-valuenow", "4");

  const good = page.getByRole("radio", { name: "Réussie" });
  await good.click({ force: true });
  await expect(good).toBeChecked();
  await page.getByRole("button", { name: "Ranger dans l’historique" }).click();
  await page.getByRole("button", { name: "Historique", exact: true }).click();
  await expect(page.getByText("Finie, réussie, imprimante simulée")).toBeVisible();

  // Printing again starts from Prepare, and every question comes back.
  await page.getByRole("button", { name: "Refaire" }).click();
  await page
    .getByRole("button", { name: "Vérifier avant d’imprimer" })
    .click({ timeout: 60_000 });
  await expect(page.getByRole("checkbox", { name: /plateau est vide/ })).not.toBeChecked();
});

test("stopping always asks first", async ({ buse, page }) => {
  needsOrca();
  await buse.ready({}, 400);
  await buse.open("cale.stl");
  await buse.start();
  await buse.print();
  await page.getByRole("button", { name: "Arrêter" }).last().click();
  const sheet = page.getByRole("dialog", { name: "Arrêter l’impression ?" });
  await sheet.getByRole("button", { name: "Continuer à imprimer" }).click();
  await expect(sheet).toBeHidden();
  expect((await buse.view()).job.status).toBe("running");
  await page.getByRole("button", { name: "Arrêter" }).last().click();
  await sheet.getByRole("button", { name: "Arrêter l’impression" }).click();
  await expect(page.getByRole("heading", { name: "Impression arrêtée" })).toBeVisible();
});

test("changing the spool slices again and asks again", async ({ buse, page }) => {
  needsOrca();
  await buse.ready();
  await buse.open("cale.stl");
  await buse.start();
  await buse.slice();
  await buse.answer();
  await page.getByRole("button", { name: "Préparer", exact: true }).click();
  await page.getByRole("button", { name: "Changer" }).click();
  await page.getByRole("button", { name: "Ajouter une bobine" }).click();
  await page.getByLabel("Matière").selectOption("PLA");
  await page.getByLabel("Bleu").check({ force: true });
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await page.getByRole("button", { name: "Monter" }).click();
  await page
    .getByRole("button", { name: "Vérifier avant d’imprimer" })
    .click({ timeout: 60_000 });
  await expect(page.getByText("Découpé pour du PLA")).toBeVisible();
  await expect(page.getByRole("checkbox", { name: /bien cette bobine/ })).not.toBeChecked();
});

test("a part can be moved, turned, copied and laid on a face", async ({ buse, page }) => {
  await buse.ready();
  await buse.open("cale.stl");
  await buse.start();
  const item = async (index = 0) => (await buse.view()).plate.items[index];
  const before = await item();
  const plate = page.getByRole("application");
  await expect(page.getByRole("toolbar", { name: /cale/ })).toBeVisible();
  await plate.focus();
  await page.keyboard.press("Shift+ArrowRight");
  await expect.poll(async () => (await item()).transform.x).toBeCloseTo(before.transform.x + 10);

  await page.getByRole("button", { name: "Tourner de 45° autour de X" }).click();
  await expect.poll(async () => (await item()).size[2]).toBeGreaterThan(10);

  // The middle of the view shows the part: dragging moves it, and laying uses the face there.
  const { x, y, width, height } = (await plate.boundingBox())!;
  const middle = [x + width / 2, y + height / 2] as const;
  const laid = await item();
  await page.getByRole("button", { name: "Poser sur une face" }).click();
  await expect(page.getByText("Clique sur la face")).toBeVisible();
  await expect
    .poll(async () => {
      for (let dx = -60; dx <= 60; dx += 15) {
        for (let dy = -60; dy <= 60; dy += 15) {
          if (await page.getByText("Clique sur la face").isHidden()) return true;
          await page.mouse.click(middle[0] + dx, middle[1] + dy);
        }
      }
      return false;
    })
    .toBe(true);
  await expect.poll(async () => (await item()).transform.rotation).not.toEqual(laid.transform.rotation);

  await page.getByRole("button", { name: "Dupliquer" }).click();
  await expect.poll(async () => (await buse.view()).plate.items.length).toBe(2);
  await page.getByRole("button", { name: "Vider le plateau" }).click();
  await page.getByRole("button", { name: "Remettre les pièces d’avant" }).click();
  await expect.poll(async () => (await buse.view()).plate.items.length).toBe(2);
});

test("every setting can be found, changed and undone", async ({ buse, page }) => {
  await buse.ready();
  await buse.open("cale.stl");
  await buse.start();
  await page.getByRole("button", { name: /^Tous les réglages/ }).click();
  await page.getByRole("searchbox").fill("parois");
  const walls = page.getByLabel("Nombre de parois");
  await walls.fill("5");
  await walls.press("Enter");
  await expect(page.getByText("changé par toi, d’habitude 2")).toBeVisible();
  await page.getByRole("button", { name: "Rétablir, Nombre de parois" }).click();
  await expect(page.getByText("changé par toi")).toBeHidden();
  await walls.fill("900");
  await walls.press("Enter");
  await expect(page.getByRole("alert")).toBeVisible();
  expect((await buse.view()).plate.changes).toEqual([]);
});

test("a guide shows one action at a time and remembers the answer", async ({ buse, page }) => {
  await buse.ready();
  await buse.start();
  await page.getByRole("button", { name: "Guides" }).click();
  await page.getByRole("button", { name: "Charger un fil" }).click();
  for (let step = 1; step < 5; step++) {
    await expect(page.getByText(`${step} sur 5`)).toBeVisible();
    await page.getByRole("button", { name: "Suivant" }).click();
  }
  await expect(page.getByText("Du plastique est-il sorti de la buse ?")).toBeVisible();
  await page.getByRole("button", { name: "Oui" }).click();
  await expect.poll(async () => (await buse.view()).mounted.flowing).toBe(true);
});

test("the language and the theme change at once", async ({ buse, page }) => {
  await buse.ready();
  await buse.start();
  await page.getByRole("button", { name: "Réglages", exact: true }).click();
  await page.getByLabel("Thème").selectOption("dark");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.getByLabel("Langue").selectOption("en");
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});
