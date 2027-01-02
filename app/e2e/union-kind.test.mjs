// Druh svazku se řídí zapsanou svatbou: partneři se vyplněním data stanou manželi, vymazáním
// zase partnery; druh vybraný ručně zůstane. Oddávající je vždy před svědky. Syntetická data.
import { test } from "node:test";
import { assert, By, Key, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const kindIs = (value) =>
  driver.wait(async () => (await (await inModal(By.css("label.kind select"))).getAttribute("value")) === value, 5000, `druh svazku je ${value}`);
const pick = async (value) => (await inModal(By.css(`label.kind option[value="${value}"]`))).click();
const label = (text) => el(By.xpath(`//div[contains(@class,'union')]/div[contains(@class,'label')][contains(., '${text}')]`));
const openUnion = async () => {
  await click(byText("upravit", "button"));
  await modal();
};
const close = async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
};
const clear = (input) => input.sendKeys(Key.END, ...Array(12).fill(Key.BACK_SPACE));

test("vyplněná svatba změní partnery na manželství a vymazaná zpět", async () => {
  await newTreeWithPerson();
  for (const [button, name] of [["+ Přidat otce", "Karel"], ["+ Přidat matku", "Eva"]]) {
    await click(byText(button, "button"));
    await modal();
    await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(name);
    await (await inModal(byText("Přidat", "button"))).click();
    await gone(By.css("[aria-modal]"));
  }
  // noví rodiče jsou manželé; svazek se upravuje na kartě jednoho z nich
  await click(By.xpath("//button[contains(concat(' ',@class,' '),' chip ')][contains(., 'Karel')]"));
  await el(containing("Karel", "h1"));
  await label("Manželství");
  await openUnion();
  await kindIs("married");
  await pick("partners");
  await close();
  await label("Partneři");

  // samotné otevření okna nikoho nesezdá
  await openUnion();
  await kindIs("partners");
  await close();
  await label("Partneři");

  await openUnion();
  const date = await inModal(By.css("input.date"));
  await date.sendKeys("12.5.1921");
  await kindIs("married");
  await clear(date);
  await kindIs("partners");
  await date.sendKeys("12.5.1921");
  await kindIs("married");
  await close();
  await label("Manželství");
  await el(containing("12.5.1921"));
});

test("druh vybraný ručně se podle svatby nemění", async () => {
  await openUnion();
  await pick("partners");
  await kindIs("partners");
  await close();
  await label("Partneři");

  // svazek se svatbou uložený jako partneři zůstane partnery i po opravě data
  await openUnion();
  const date = await inModal(By.css("input.date"));
  await clear(date);
  await date.sendKeys("13.6.1922");
  await kindIs("partners");
  await close();
  await el(containing("13.6.1922"));
  await label("Partneři");
});

test("ruční volba před vyplněním svatby platí a svatba je po ruce i u rozvodu", async () => {
  await openUnion();
  await clear(await inModal(By.css("input.date")));
  await close();
  await gone(containing("13.6.1922"));

  await openUnion();
  await pick("divorced");
  await pick("partners");
  await (await inModal(By.css("input.date"))).sendKeys("1923");
  await kindIs("partners");
  await clear(await inModal(By.css("input.date")));
  await (await inModal(By.css('.events option[value="divorce"]'))).click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal] input.date"))).length === 2, 5000);
  await (await driver.findElements(By.css("[aria-modal] input.date")))[1].sendKeys("1930");
  await close();

  // svazek má jen rozvod, pole pro svatbu jsou přesto první
  await openUnion();
  await kindIs("partners");
  assert.equal((await driver.findElements(By.css("[aria-modal] input.date"))).length, 2);
  await (await inModal(By.css("input.date"))).sendKeys("1923");
  await kindIs("divorced");
  await close();
  await label("Rozvedené manželství");
});

test("oddávající a svědci mají pevné pořadí a nové políčko je hned u tlačítek", async () => {
  await openUnion();
  const rows = () =>
    driver.executeScript(`return [...document.querySelectorAll("[aria-modal] [data-detail]")].map((r) => [r.querySelector(".detail-label").textContent, r.querySelector("input").value].join(" "))`);
  const add = async (kind, name) => {
    await (await inModal(byText(`+ ${kind}`, "button"))).click();
    // kurzor je rovnou v novém políčku
    await driver.wait(() => driver.executeScript("return !!document.activeElement.closest('[data-detail]') && !document.activeElement.value"), 5000, "kurzor není v novém políčku");
    await driver.actions().sendKeys(name).perform();
  };
  // dvě políčka pro svědky jsou připravená, tabulátor jde z jednoho do druhého
  assert.deepEqual(await rows(), ["svědek ", "svědek "]);
  await (await inModal(By.css("[data-detail] input"))).sendKeys("Adam", Key.TAB);
  await driver.actions().sendKeys("Bohumil").perform();
  await add("oddávající", "Cyril");
  const order = ["oddávající Cyril", "svědek Adam", "svědek Bohumil"];
  assert.deepEqual(await rows(), order);
  // tlačítka jsou pod údaji a nad prameny
  const tops = await driver.executeScript(`return [...document.querySelectorAll("[aria-modal] [data-detail], [aria-modal] .add-detail, [aria-modal] .records")].map((e) => e.className.split(" ").find((c) => c === "add-detail" || c === "records") ?? "údaj")`);
  assert.deepEqual(tops.slice(0, 5), ["údaj", "údaj", "údaj", "add-detail", "records"]);
  await close();
  await openUnion();
  assert.deepEqual(await rows(), order);
  await close();
});
