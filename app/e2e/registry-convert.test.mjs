// Převod poznámek „Informace o matrikách“ z Ancestry 1 na prameny (okno Prameny).
import { test } from "node:test";
import { assert, By, click, driver, containing, el, gone, inModal, modal, settled, useApp } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";

useApp();

const button = (text) => By.xpath(`.//button[normalize-space(.)=${JSON.stringify(text)}]`);

test("poznámky Matriky se převedou na pramen se zápisem u narození", async () => {
  await familyTree();
  await click(containing("Testovací Jan", "button"));
  await el(containing("Jan Testovací", "h1"));
  await click(By.xpath("//button[normalize-space(.)='Upravit']"));
  await modal();
  // upozornění na narození otce po dítěti přibude až chvíli po otevření a formulář posune; klik by minul
  await settled();
  await (await inModal(button("+ Matriky (volný text)"))).click();
  const note = await inModal(By.css('textarea[placeholder^="Odkud údaje pocházejí"]'));
  await driver.executeScript(
    "const t = arguments[0]; t.value = arguments[1]; t.dispatchEvent(new Event('input', { bubbles: true }));",
    note,
    "Narození: Matrika N Třebíč 1890–1910, fol. 12\n\nstrýc z Brna",
  );
  await (await inModal(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));

  await openTool("Prameny…");
  await (await inModal(button("Převést poznámky Matriky…"))).click();
  await el(containing("Poznáno 1 z 2 zápisů, 1 kniha"));
  const title = await el(By.css('input[placeholder="Název nového pramene"]'));
  assert.equal(await title.getAttribute("value"), "Matrika N Třebíč 1890–1910");
  await el(containing("Tady Atavia knihu nepoznala"));
  await click(button("Převést 2 zápisy"));
  await gone(containing("Převést poznámky Matriky na prameny", "h2"));
  await el(By.xpath("//button[.//span[normalize-space(.)='Matrika N Třebíč 1890–1910']]"));
  await el(By.xpath("//button[.//span[normalize-space(.)='Informace o matrikách (Ancestry 1)']]"));
  // poznámky už nejsou, nabídka převodu zmizí
  await gone(button("Převést poznámky Matriky…"));
  await closeModal();
  await el(containing("📜 Matrika N Třebíč 1890–1910, fol. 12"));
});
