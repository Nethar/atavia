// Přidávání příbuzných přímo ve stromu: místo pro rodiče, „+“ u partnera a dítěte, krok Zpět.
import { test } from "node:test";
import { By, byText, click, clickSvg, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const nodes = async () => (await driver.findElements(By.css("svg g.node"))).length;

/** Klikne na „+“ ve stromu a vyplní jméno nové osoby. */
async function add(kind, given) {
  await clickSvg(await el(By.css(`svg g[data-add="${kind}"] rect, svg g[data-add="${kind}"] circle`)));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

test("rodič, partner a dítě se přidají přímo ve stromu", async () => {
  await newTreeWithPerson();
  await click(By.css("[data-view=tree]"));
  await click(byText("Příbuzenstvo", "button"));
  await driver.wait(async () => (await nodes()) === 1, 10000);

  await add("parent", "Josef");
  await driver.wait(async () => (await nodes()) === 2, 10000);
  // otec má příjmení po synovi
  await el(By.xpath("//*[name()='g'][contains(@class,'node')][contains(., 'Josef')][contains(., 'Testovací')]"));
  // osoba už rodiče má: místo pro rodiče zmizí
  await gone(By.css('svg g[data-add="parent"]'));
  // ani ve stromu Rodina, kde jsou rodiče nad osobou
  await click(byText("Rodina", "button"));
  await driver.wait(async () => (await nodes()) === 2, 10000);
  await gone(By.css('svg g[data-add="parent"]'));
  await click(byText("Příbuzenstvo", "button"));
  await driver.wait(async () => (await nodes()) === 2, 10000);

  await add("partner", "Eva");
  await driver.wait(async () => (await nodes()) === 3, 10000);
  await add("child", "Petr");
  await driver.wait(async () => (await nodes()) === 4, 10000);

  // každé přidání je jeden krok Zpět
  await click(By.css('button[title^="Zpět:"]'));
  await driver.wait(async () => (await nodes()) === 3, 10000);
});

test("po najetí myší jde přidávat i k jiné osobě než hlavní", async () => {
  // strom z předchozího testu: Jan, otec Josef, partnerka Eva
  const josef = await el(By.xpath("//*[name()='g'][contains(@class,'node')][contains(., 'Josef')]//*[name()='rect']"));
  await driver.actions().move({ origin: josef }).perform();
  // Josef rodiče nemá: nabídne i rodiče
  await el(By.css('svg g[data-hover-add="parent"]'));
  await clickSvg(await el(By.css('svg g[data-hover-add="partner"] circle')));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Marie");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(By.xpath("//ul[contains(@class,'people')]//button[contains(., 'Marie')]"));
  // hlavní osoba stromu zůstala stejná
  await el(By.xpath("//*[name()='g'][contains(@class,'node')][contains(@class,'root')][contains(., 'Jan')]"));
});
