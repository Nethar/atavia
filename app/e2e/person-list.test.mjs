// Seznam osob vlevo: hledání po slovech v libovolném pořadí (i podle místa narození),
// zvýraznění nalezeného a skupiny podle příjmení. Syntetická data.
import { test } from "node:test";
import { assert, By, byText, containing, driver, el, gone, inModal, modal, newTree, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const names = () =>
  driver.executeScript("return [...document.querySelectorAll('ul.people button .name')].map((n) => n.textContent.replace(/\\s+/g, ' ').trim())");
const search = async (text) => {
  const box = await el(By.css('input[placeholder="Hledat osobu…"]'));
  await driver.executeScript("arguments[0].value = ''; arguments[0].dispatchEvent(new Event('input', { bubbles: true }))", box);
  await box.sendKeys(text);
};

test("hledání po slovech a skupiny podle příjmení", async () => {
  await familyTree();
  // skupina podle příjmení s počtem, pod ní jen křestní jména
  const group = await driver.executeScript("return [...document.querySelectorAll('ul.people li.group span')].map((s) => s.textContent).join(' ')");
  assert.equal(group, "Testovací 2");

  await search("1900 jan");
  await driver.wait(async () => (await names()).length === 1, 5000);
  assert.deepEqual(await names(), ["Testovací Jan"]);
  const marks = await driver.executeScript("return [...document.querySelectorAll('ul.people mark')].map((m) => m.textContent)");
  assert.deepEqual(marks.sort(), ["1900", "Jan"]);

  // místo narození se hledá také a ukáže se u osoby
  await search("testovací brno");
  await driver.wait(async () => (await names()).length === 1, 5000);
  assert.deepEqual(await names(), ["Testovací Josef"]);
  await el(By.xpath("//ul[contains(@class,'people')]//mark[.='Brno']"));

  await search("josef 1900");
  await driver.wait(async () => (await names()).length === 0, 5000);
});

test("osoba jen s křestním jménem je ve skupině bez příjmení", async () => {
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Zeus");
  await (await inModal(By.xpath(".//label[contains(., 'muž')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Zeus", "h1"));
  const group = await driver.executeScript("return [...document.querySelectorAll('ul.people li.group span')].map((s) => s.textContent).join(' ')");
  assert.equal(group, "(bez příjmení) 1");
  assert.deepEqual(await names(), ["Zeus"]);
});
