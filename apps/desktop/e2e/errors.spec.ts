import { expect, model, needsOrca, test } from "./window";

test("a damaged, unknown or oversized file is explained", async ({ buse, page }) => {
  await buse.ready();
  await buse.start();
  await buse.drop(model("vide.stl"));
  await expect(page.getByRole("alert")).toContainText("aucune pièce");
  await buse.drop(model("abime.3mf"));
  await expect(page.getByRole("alert")).toContainText("abîmé");
  await buse.drop("/nowhere/piece.step");
  await expect(page.getByRole("alert")).toContainText("STEP");
  await buse.drop(model("grand.stl"));
  await expect(page.getByRole("alert")).toContainText("grand dépasse du plateau");
  await expect(page.getByRole("button", { name: "Découper" })).toBeDisabled();
});

test("a lost connection never passes old values for current ones", async ({ buse, page }) => {
  needsOrca();
  await buse.ready({}, 400);
  await buse.open("cale.stl");
  await buse.start();
  await buse.print();
  await expect(page.getByText("Temps restant")).toBeVisible();
  await buse.trick({ do: "faults", offline: true, refused: false, lost: false });
  await expect(page.getByText(/Dernières valeurs reçues il y a/)).toBeVisible({ timeout: 40_000 });
  await expect(page.getByText("Temps restant")).toBeHidden();
  await expect(page.getByText("Buse", { exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Pause" })).toBeDisabled();
  await buse.trick({ do: "faults", offline: false, refused: false, lost: false });
  await expect(page.getByText("Temps restant")).toBeVisible({ timeout: 40_000 });
});

test("a printer that refuses commands says where to look", async ({ buse, page }) => {
  needsOrca();
  await buse.ready();
  await buse.open("cale.stl");
  await buse.start();
  await buse.slice();
  await buse.answer();
  await buse.trick({ do: "faults", offline: false, refused: true, lost: false });
  await page.getByRole("button", { name: /^Simuler l’impression/ }).click();
  await expect(page.getByRole("alert")).toContainText("mode développeur est inactif", {
    timeout: 20_000,
  });
  await page.getByRole("button", { name: "Compris" }).click();
  // Nothing is kept from the failed try.
  await expect(page.getByRole("checkbox", { name: /plateau est vide/ })).not.toBeChecked();
});

test("a failed print shows the code and the guide", async ({ buse, page }) => {
  needsOrca();
  await buse.ready({}, 400);
  await buse.open("cale.stl");
  await buse.start();
  await buse.print();
  await buse.trick({ do: "fail", code: 0x03008003 });
  await expect(page.getByRole("heading", { name: "L’impression a échoué" })).toBeVisible();
  await expect(page.getByRole("alert")).toContainText("0300-8003");
  await page.getByRole("button", { name: "Rien ne sort" }).click();
  await expect(page.getByText("1 sur 5")).toBeVisible();
});

test("parts in mid-air offer supports", async ({ buse, page }) => {
  needsOrca();
  await buse.ready();
  await buse.open("te.stl");
  await buse.start();
  await page.getByRole("button", { name: "Découper" }).click();
  await page.getByRole("button", { name: "Ajouter des supports" }).click({ timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Vérifier avant d’imprimer" })).toBeVisible({
    timeout: 60_000,
  });
  await expect(page.getByText("s’imprimerait dans le vide")).toBeHidden();
});

test("a refused code asks for it again", async ({ buse, page }) => {
  await buse.ready();
  await buse.request({ do: "disconnect" });
  await buse.start();
  await page.getByRole("button", { name: "Aucune imprimante" }).click();
  await expect(page.getByText("Aucune imprimante trouvée")).toBeVisible({ timeout: 40_000 });
  await page.getByLabel("Adresse IP").fill("pas une adresse");
  await page.getByLabel("Numéro de série").fill("X");
  await page.getByLabel("Code d’accès").fill("1");
  await page.getByRole("button", { name: "Se connecter" }).click();
  await expect(page.getByRole("alert")).toBeVisible();
});

test("an empty history and an empty check say what comes next", async ({ buse, page }) => {
  await buse.ready();
  await buse.start();
  await page.getByRole("button", { name: "Imprimer", exact: true }).click();
  await page.getByRole("button", { name: "Aller à Préparer" }).click();
  await page.getByRole("button", { name: "Suivre", exact: true }).click();
  await expect(page.getByText("Rien ne s’imprime.")).toBeVisible();
  await page.getByRole("button", { name: "Historique" }).click();
  await expect(page.getByText("La première apparaîtra ici")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
});
