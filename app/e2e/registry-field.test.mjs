// Pole Matriky (volný text) na kartě: ukáže se u všech osob, jakmile ho má v rodokmenu
// vyplněné aspoň jedna, a při psaní ani mazání textu nezmizí. Syntetická data.
import { test } from "node:test";
import { addWoman, assert, By, click, containing, driver, el, gone, Key, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const notes = "//section[@data-pane='notes']";
const field = By.xpath(`${notes}//textarea[starts-with(@placeholder,'Odkud údaje pocházejí')]`);
const link = By.xpath(`${notes}//button[normalize-space(.)='+ Matriky (volný text)']`);
const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[@data-id][contains(normalize-space(.), ${JSON.stringify(name)})]`);
const count = async (locator) => (await driver.findElements(locator)).length;
const saved = () => el(containing("✓ Uloženo"));

test("bez Matrik v rodokmenu je jen odkaz", async () => {
  await newTreeWithPerson();
  await el(link);
  assert.equal(await count(field), 0);
});

test("po vyplnění u jedné osoby je pole i u nové osoby", async () => {
  await click(link);
  await (await el(field)).sendKeys("N Zhoř, fol. 12", Key.TAB);
  await saved();
  await addWoman();
  await gone(containing("Jan Testovací", "h1"));
  assert.equal(await (await el(field)).getAttribute("value"), "");
  assert.equal(await count(link), 0);
});

test("smazání textu pole neschová pod rukama, u ostatních osob pak zmizí", async () => {
  await click(listItem("Testovací Jan"));
  await el(containing("Jan Testovací", "h1"));
  const text = await el(field);
  await text.click();
  await text.sendKeys(Key.END, ...Array(20).fill(Key.BACK_SPACE));
  assert.equal(await text.getAttribute("value"), "");
  await text.sendKeys(Key.TAB);
  await saved();
  assert.equal(await count(field), 1, "u upravované osoby pole zůstane");
  await click(By.xpath("//ul[contains(@class,'people')]//button[@data-id][not(contains(normalize-space(.), 'Testovací'))]"));
  await gone(containing("Jan Testovací", "h1"));
  await el(link);
  assert.equal(await count(field), 0);
});

test("Zpět vrátí text i pole u všech osob", async () => {
  await menu("Úpravy", "Zpět");
  await el(field);
  await gone(link);
});
