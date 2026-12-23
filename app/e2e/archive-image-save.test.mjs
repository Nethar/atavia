// Snímek z archivu v okně zápisu až do uložení: obrázek se opravdu zobrazí a u zápisu zůstane,
// u události osoby i u svazku. Soubor, který už v rodokmenu je, se použije a okno to napíše.
// Syntetické soubory a jména.
import { test } from "node:test";
import { assert, By, Key, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";
import { imageFolder, inTop, openEvent, pickPhotos, saveRecord, waitPhotos } from "./records.mjs";

useApp({ inlineCard: true });

const file = imageFolder("snimek");
const scan = (n) => file(`zao165_inv_c_9942_sign_pr_viii_18_1860_1904_n_rokytnice_0${n}.png`);
const [first, second] = [scan(141), scan(142)];

/** Počet náhledů u zápisů v `root`, které se opravdu načetly (rozbitý náhled má šířku 0). */
const loaded = (root) =>
  driver.executeScript(
    "return [...document.querySelectorAll(arguments[0] + ' .record .thumb img')].filter((i) => i.complete && i.naturalWidth > 0).length",
    root,
  );
const waitLoaded = (root, n) => driver.wait(async () => (await loaded(root)) === n, 10000, `v ${root} se má zobrazit obrázků: ${n}`);
const noError = async () => assert.equal((await driver.findElements(containing("invalid args"))).length, 0, "uložení skončilo chybou");
const chip = (name) => click(By.xpath(`//button[contains(concat(' ',@class,' '),' chip ')][contains(., '${name}')]`));
const openBirth = () => openEvent("Narození");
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
  await click(byText("+ Pramen", "button"));
  await pickPhotos(first);
  await waitPhotos(1);
  await saveRecord();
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
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='+ Pramen']"));
  // první soubor už je u narození, třetí je tentýž jako druhý
  await pickPhotos(first, second, second);
  await waitPhotos(2);
  const notes = await driver.wait(async () => {
    const texts = await driver.executeScript("return [...document.querySelectorAll('[aria-modal] p.same')].map((p) => p.textContent.trim())");
    return texts.length === 2 && texts;
  }, 5000, "chybí hlášky o známých snímcích");
  assert.match(notes[0], /už v rodokmenu je \(.*Rokytnice/);
  assert.match(notes[1], /už tu je/);
  const broken = await driver.executeScript("return [...document.querySelectorAll('[data-drop-target=record] img')].filter((i) => i.complete && !i.naturalWidth).length");
  assert.equal(broken, 0, "fotka v okně zápisu se nenačetla");
  await saveRecord();
  await waitLoaded("[aria-modal]", 1);
  await closeWindow();
  await noError();

  await openUnion();
  await waitLoaded("[aria-modal]", 1);
  await click(By.css("[aria-modal] .record .open"));
  await waitPhotos(2);
  await (await inTop(byText("Zrušit", "button"))).click();
  await gone(By.css("[data-drop-target=record]"));
  await closeWindow();
});
