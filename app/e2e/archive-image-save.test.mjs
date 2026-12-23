// „Snímek z archivu…“ až do uložení: obrázek se opravdu zobrazí a po uložení u zápisu zůstane,
// u události osoby i u svazku. Soubor, který už v rodokmenu je, se použije a okno to napíše.
// Syntetické soubory a jména.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, Key, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-snimek-"));
const file = (n) => {
  const p = path.join(dir, `zao165_inv_c_9942_sign_pr_viii_18_1860_1904_n_rokytnice_0${n}.png`);
  writeFileSync(p, Buffer.concat([PNG, Buffer.from(String(n))]));
  return p;
};
const [first, second] = [file(141), file(142)];
const editor = "//div[contains(@class,'card-editor')]";

/** Počet obrázků u pramenů v `root`, které se opravdu načetly (rozbitý náhled má šířku 0). */
const loaded = (root) =>
  driver.executeScript(
    "return [...document.querySelectorAll(arguments[0] + ' .citation button.img img')].filter((i) => i.complete && i.naturalWidth > 0).length",
    root,
  );
const waitLoaded = (root, n) => driver.wait(async () => (await loaded(root)) === n, 10000, `v ${root} se má zobrazit obrázků: ${n}`);
const pick = (...paths) => driver.executeScript("window.__mediaPick = arguments[0]", paths);
const noError = async () => assert.equal((await driver.findElements(containing("invalid args"))).length, 0, "uložení skončilo chybou");
const chip = (name) => click(By.xpath(`//button[contains(concat(' ',@class,' '),' chip ')][contains(., '${name}')]`));
const openBirth = () => click(By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='Narození']]`));
const openUnion = async () => {
  await click(byText("upravit", "button"));
  await modal();
};
const closeWindow = async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
};

test("snímek z archivu u narození zůstane i po uložení", async () => {
  await newTreeWithPerson();
  for (const [button, name] of [["+ Přidat otce", "Karel"], ["+ Přidat matku", "Eva"]]) {
    await click(byText(button, "button"));
    await modal();
    await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(name);
    await (await inModal(byText("Přidat", "button"))).click();
    await gone(By.css("[aria-modal]"));
  }
  await openBirth();
  await pick(first);
  await click(By.xpath(`${editor}//button[contains(normalize-space(.),'Snímek z archivu')]`));
  await waitLoaded(".card-editor", 1);
  // odchod na jinou osobu kartu uloží, návrat ji načte z rodokmenu
  await chip("Karel");
  await el(containing("Karel", "h1"));
  await noError();
  await chip("Jan");
  await el(containing("Jan Testovací", "h1"));
  await openBirth();
  await waitLoaded(".card-editor", 1);
});

test("snímek z archivu u svatby zůstane i po uložení a známý soubor okno ohlásí", async () => {
  await chip("Karel");
  await el(containing("Karel", "h1"));
  await openUnion();
  await (await inModal(By.css("input.date"))).sendKeys("16.8.1898", Key.TAB);
  // první soubor už je u narození, třetí je tentýž jako druhý
  await pick(first, second, second);
  await click(By.xpath("//*[@aria-modal]//button[contains(normalize-space(.),'Snímek z archivu')]"));
  await waitLoaded("[aria-modal]", 2);
  const notes = await driver.wait(async () => {
    const texts = await driver.executeScript("return [...document.querySelectorAll('[aria-modal] p.same')].map((p) => p.textContent.trim())");
    return texts.length === 2 && texts;
  }, 5000, "chybí hlášky o známých snímcích");
  assert.match(notes[0], /už v rodokmenu je \(.*Rokytnice/);
  assert.match(notes[1], /už tu je/);
  await closeWindow();
  await noError();

  await openUnion();
  await waitLoaded("[aria-modal]", 2);
  await closeWindow();
});
