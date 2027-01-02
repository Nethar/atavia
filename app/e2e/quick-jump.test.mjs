// Rychlý skok (Ctrl+K): najde osobu i funkci, Enter otevře, naposledy otevřené bez psaní.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, Key, modal, newTreeWithPerson, useApp } from "./helpers.mjs";
import { closeModal, familyTree } from "./search-data.mjs";

useApp();

async function openJump() {
  await driver.actions().keyDown(Key.CONTROL).sendKeys("k").keyUp(Key.CONTROL).perform();
  return el(By.css('[role="dialog"] input[placeholder="Najít osobu nebo funkci…"]'));
}
const rows = () => driver.executeScript("return [...document.querySelectorAll('[role=option] .label')].map((r) => r.textContent.trim())");

test("rychlý skok najde osobu i funkci", async () => {
  await newTreeWithPerson();
  await click(By.css("[data-view=tree]"));

  let box = await openJump();
  await box.sendKeys("testovací j");
  await driver.wait(async () => (await rows()).includes("Jan Testovací"), 5000);
  await box.sendKeys(Key.ENTER);
  await gone(By.css('[role="option"]'));
  // karta osoby
  await el(By.xpath("//h1[contains(., 'Jan Testovací')]"));

  box = await openJump();
  // bez psaní ukáže naposledy otevřené
  await driver.wait(async () => (await rows()).includes("Jan Testovací"), 5000);
  await box.sendKeys("statist");
  await driver.wait(async () => (await rows()).some((r) => r.startsWith("Statistika")), 5000);
  await box.sendKeys(Key.ENTER);
  await modal();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
});

test("rychlý skok najde osobu podle údaje a otevře všechny nálezy", async () => {
  await familyTree();
  let box = await openJump();
  await box.sendKeys("treb");
  // Jan má Třebíč jako místo narození
  await driver.wait(async () => (await rows()).length === 2, 5000);
  assert.deepEqual(await rows(), ["Jan Testovací", "Všechny nálezy…"]);
  await el(By.xpath("//button[@role='option']//span[contains(@class,'found')][contains(normalize-space(.), 'Místo narození: Třebíč')]"));
  await box.sendKeys(Key.ENTER);
  await gone(By.css('[role="option"]'));
  await el(By.xpath("//h1[contains(., 'Jan Testovací')]"));

  box = await openJump();
  await box.sendKeys("brno");
  await driver.wait(async () => (await rows()).includes("Všechny nálezy…"), 5000);
  await box.sendKeys(Key.ARROW_DOWN, Key.ENTER);
  // okno Hledat hledá rovnou, i podruhé, když už je otevřené
  await el(byText("1 osoba", "strong"));
  await el(containing("Místo narození: Brno"));
  box = await openJump();
  await box.sendKeys("trebic");
  await driver.wait(async () => (await rows()).includes("Všechny nálezy…"), 5000);
  await box.sendKeys(Key.ARROW_DOWN, Key.ENTER);
  await el(containing("Místo narození: Třebíč"));
  await closeModal();
});

test("rychlý skok spojí rok narození s jiným údajem", async () => {
  const box = await openJump();
  // Josef: * 1950, Brno
  await box.sendKeys("brno 1950");
  await driver.wait(async () => (await rows()).includes("Všechny nálezy…"), 5000);
  assert.deepEqual(await rows(), ["Josef Testovací", "Všechny nálezy…"]);
  await box.sendKeys(Key.ARROW_DOWN, Key.ENTER);
  await el(byText("1 osoba", "strong"));
  await el(containing("Narození: 1950"));
  await closeModal();
});

test("rychlý skok najde funkci podle běžného slova", async () => {
  const find = async (text, want) => {
    const box = await openJump();
    await box.sendKeys(text);
    await driver.wait(async () => (await rows()).some((r) => r === want), 5000, `„${text}“ nenašlo „${want}“`);
    await box.sendKeys(Key.ESCAPE);
    await gone(By.css('[role="option"]'));
  };
  await find("vytisknout", "Tisk stromu…");
  await find("exportovat", "GEDCOM…");
  await find("spojování rodokmenů", "Přidat z GEDCOM nebo jiného rodokmenu…");
  await find("historie", "Historie a zálohy…");
});
