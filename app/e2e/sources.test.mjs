// Prameny a citace: správa pramenů, pramen u události ve formuláři a na kartě,
// kmotr propojený s osobou rodokmenu a jeho role na kartě.
import { test } from "node:test";
import { assert, By, Key, click, containing, driver, el, gone, inModal, modal, settled, useApp } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";
import { field, inTop, pickSource, saveRecord } from "./records.mjs";

useApp();

const button = (text) => By.xpath(`.//button[normalize-space(.)=${JSON.stringify(text)}]`);

test("nový pramen ve správě pramenů", async () => {
  await familyTree();
  await openTool("Prameny…");
  await el(containing("Zatím žádné prameny"));
  await (await inModal(button("+ Nový pramen"))).click();
  await (await inModal(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Matrika N 1900 Třebíč");
  await (await inModal(By.css('input[placeholder^="vyberte nebo"]'))).sendKeys("MZA Brno");
  // čtvrt vteřiny po napsání názvu se doplní rozsah a formulář se posune; klik by minul
  await inTop(containing("✨ Atavia doplnila políčka", "p"));
  // odkaz je pod sbalenými Dalšími údaji
  await (await inModal(By.css("button.more[aria-expanded='false']"))).click();
  // ↗ u odkazu je aktivní jen u platné adresy; údaje se ukážou až po překreslení okna
  const open = await inTop(By.css("button.open-link"));
  assert.equal(await open.isEnabled(), false);
  const url = await inModal(By.css('input[placeholder="https://…"]'));
  await url.sendKeys("fol. 5");
  assert.equal(await open.isEnabled(), false);
  // adresa bez https:// stačí (otevře se s https://)
  await url.clear();
  await url.sendKeys("www.example.org");
  assert.equal(await open.isEnabled(), true);
  await url.clear();
  await url.sendKeys("https://example.org/matrika");
  assert.equal(await open.isEnabled(), true);
  await (await inModal(button("Přidat"))).click();
  await el(containing("Z tohoto pramene zatím není žádný zápis."));
  await closeModal();
});

test("pramen u narození a kmotr propojený s osobou", async () => {
  // karta Jana (otec Josef byl přidán jako poslední, přejdeme zpět na syna)
  await click(containing("Testovací Jan", "button"));
  await el(containing("Jan Testovací", "h1"));
  await click(By.xpath("//button[normalize-space(.)='Upravit']"));
  await modal();
  // upozornění na narození otce po dítěti přibude až chvíli po otevření a formulář posune; klik by minul
  await settled();
  // první „+ Pramen“ patří k narození
  await (await inModal(button("+ Pramen"))).click();
  await pickSource("Matrika N 1900 Třebíč", "Třebíč 1900");
  await (await field("Strana")).sendKeys("fol. 5");
  const scan = await inTop(By.css("button.open-link"));
  assert.equal(await scan.isEnabled(), false);
  await (await field("Odkaz na web")).sendKeys("https://example.org/sken/5");
  assert.equal(await scan.isEnabled(), true);
  await saveRecord();
  // křest s kmotrem
  await (await inModal(By.xpath(".//select[option[normalize-space(.)='+ Přidat událost…']]"))).sendKeys("Křest");
  await (await inModal(button("+ kmotr"))).click();
  // kdo křtil se u křtu jmenuje „křtil“, ne „oddávající“
  await inModal(button("+ křtil"));
  assert.equal((await driver.findElements(By.xpath("//*[@aria-modal]//button[normalize-space(.)='+ oddávající']"))).length, 0);
  await (await inModal(By.css('button[title="Propojit s osobou v rodokmenu"]'))).click();
  await el(containing("Kdo to je v rodokmenu?"));
  await (await inModal(By.xpath(".//li/button[contains(., 'Josef')]"))).click();
  await (await inModal(button("Propojit"))).click();
  await gone(containing("Kdo to je v rodokmenu?"));
  await (await inModal(button("Zavřít"))).click();
  await gone(By.css("[aria-modal]"));

  await el(containing("Matrika N 1900 Třebíč (MZA Brno), fol. 5"));
  await click(By.xpath("//span[contains(@class,'detail')]/button[contains(., 'Josef')]"));
  await el(containing("Josef Testovací", "h1"));
  await el(containing("U událostí jiných osob"));
  await el(containing("kmotr – Křest"));
});

test("správa pramenů ukáže, kde je pramen citovaný", async () => {
  await openTool("Prameny…");
  await (await inModal(By.xpath(".//button[contains(., 'Matrika N 1900 Třebíč')]"))).click();
  await el(By.xpath("//li[contains(@class,'record')]//strong[normalize-space(.)='fol. 5']"));
  await el(By.xpath("//ul[contains(@class,'uses')]//button[contains(., 'Jan')]"));
  await closeModal();
});

test("pramen se smazaným názvem se uloží s názvem složeným z rozsahu", async () => {
  await openTool("Prameny…");
  await (await inModal(By.xpath(".//button[.//span[normalize-space(.)='Matrika N 1900 Třebíč']]"))).click();
  await (await inModal(button("Upravit"))).click();
  const title = await inModal(By.css('input[placeholder^="např. Matrika"]'));
  // jako u člověka: rozsah se s názvem porovná už po otevření úpravy
  await new Promise((r) => setTimeout(r, 700));
  // clear() nevyvolá událost input, název se smaže klávesami
  await title.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  // odhad rozsahu z názvu (0,25 s) nesmí se smazaným názvem smazat i rozsah
  await new Promise((r) => setTimeout(r, 700));
  await (await inModal(button("Zavřít"))).click();
  await gone(By.css("[aria-modal]"));
  // název složila Atavia z druhu, obce a roku
  await openTool("Prameny…");
  // seznam pramenů se načte až po otevření okna (na pomalejším Windows chvíli trvá)
  const renamed = By.xpath(".//span[normalize-space(.)='Matrika N Třebíč 1900']");
  await driver.wait(async () => (await (await modal()).findElements(renamed)).length > 0, 10000, "pramen s novým názvem chybí");
  await closeModal();
});
