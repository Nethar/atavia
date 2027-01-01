// Výročí, statistika, seznam osob po generacích a kalkulačka dat (nabídka Přehledy).
import { test } from "node:test";
import os from "node:os";
import path from "node:path";
import { rmSync, writeFileSync } from "node:fs";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, type, useApp, menu, newTree } from "./helpers.mjs";

useApp();

const now = new Date();
const birth = `${now.getDate()}.${now.getMonth() + 1}.${now.getFullYear() - 40}`;

async function tool(label) {
  await menu("Přehledy", label);
  await modal();
}

async function close() {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

test("kalkulačka dat bez rodokmenu", async () => {
  await tool("Kalkulačka dat");
  await type(By.css("#dc-from"), "1.1.2000");
  await type(By.css("#dc-to"), "31.12.2000");
  await el(containing("sobota, 1. den roku, přestupný rok, znamení Kozoroh"));
  const diff = await el(By.css('[data-testid="difference"]'));
  await driver.wait(async () => (await diff.getText()).includes("11 měsíců a 30 dní"), 5000);
  assert.match(await diff.getText(), /celkem 365 dní/);
  await (await inModal(By.css('input[aria-label="Dny"]'))).sendKeys("60");
  const added = await el(By.css('[data-testid="added"]'));
  await driver.wait(async () => (await added.getText()).includes("1. 3. 2000"), 5000);
  await close();
});

test("rodokmen s osobou, která má dnes narozeniny", async () => {
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Alois");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Kalendářní");
  await (await inModal(By.xpath(".//label[contains(., 'muž')]/input"))).click();
  await (await inModal(By.css("input.date"))).sendKeys(birth);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Alois Kalendářní", "h1"));
});

test("výročí dnes a kalendář", async () => {
  await tool("Výročí a kalendář");
  await el(containing("40. narozeniny"));
  await el(containing("kulaté"));
  await (await inModal(byText("Kalendář na rok", "button"))).click();
  await el(byText("Uložit .ics…", "button"));
  await (await inModal(byText("Názvy svateb", "button"))).click();
  await el(containing("zlatá svatba"));
  await close();
});

test("statistika a četnosti jmen", async () => {
  await tool("Statistika");
  // okno si pamatuje poslední záložku
  await (await inModal(byText("Přehled", "button"))).click();
  await el(containing("osob (1 žijících)"));
  // graf narození: po desetiletích, po přepnutí po stoletích
  const year = now.getFullYear() - 40;
  const decade = Math.floor(year / 10) * 10;
  await el(By.css(`.column[title="${decade}–${decade + 9}: 1"]`));
  await (await inModal(byText("Po stoletích", "button"))).click();
  await el(By.css(`.column[title="${Math.floor((year - 1) / 100) + 1}. století: 1"]`));
  // osoba bez rodičů: vývod je prázdný
  await (await inModal(byText("Zaplněnost vývodu", "button"))).click();
  await el(containing("Tato osoba zatím nemá v rodokmenu žádné rodiče."));
  await (await inModal(byText("Jména a příjmení", "button"))).click();
  await el(byText("Alois", "td"));
  // kalendář roku: po klepnutí na den se pod mřížkou ukážou jména
  await (await inModal(byText("Kalendář roku", "button"))).click();
  await (await inModal(By.css("button.day"))).click();
  await el(By.xpath("//section[contains(@class,'names')]//button[normalize-space()='Alois Kalendářní']"));
  await (await inModal(byText("Žebříčky a místa", "button"))).click();
  await el(byText("Krajní místa", "h3"));
  await close();
});

test("kalendář roku má měsíce i v jiném jazyce", async () => {
  // názvy měsíců jsou v překladu pole, musí jím zůstat i po složení s češtinou
  const language = async (settings, code) => {
    await click(By.css(`button[title='${settings}']`));
    await click(By.css(`#settings-language option[value='${code}']`));
    await (await inModal(byText(code === "cs" ? "Zavřít" : "Close", "button"))).click();
    await gone(By.css("[aria-modal]"));
  };
  await language("Nastavení", "en");
  await menu("Reports", "Statistics");
  await (await inModal(byText("Calendar of the year", "button"))).click();
  await el(byText("December", "th"));
  assert.equal((await driver.findElements(By.css("[aria-modal] tbody tr"))).length, 12);
  await (await inModal(byText("Close", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await language("Settings", "cs");
});

test("seznam osob po generacích", async () => {
  await tool("Seznam osob po generacích");
  await el(containing("Generace hlavní osoby"));
  await el(byText(birth, "td"));
  // klik na jméno přejde na kartu osoby a zavře okno
  await (await inModal(byText("Alois Kalendářní", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("připomenutí výročí po otevření rodokmenu", async () => {
  // rodokmen uložený do souboru se po obnovení okna otevře jako poslední otevřený
  const file = path.join(os.tmpdir(), `vyroci-${Date.now()}.atavia`);
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke('save_tree_as', { path: arguments[0] }).then(() => {" +
      "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Výročí' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');" +
      "localStorage.removeItem('calendarSettings'); done(); }, (e) => done(String(e)));",
    file,
  );
  await driver.navigate().refresh();
  await el(By.css('[aria-modal][aria-label="Výročí"]'));
  await el(byText("Dnes", "h3"));
  await el(containing("40. narozeniny"));
  // vypnutí připomínání se pamatuje
  await (await inModal(By.css(".remind input[type=checkbox]"))).click();
  await close();
  await driver.navigate().refresh();
  await el(containing("Alois Kalendářní", "h1"));
  await new Promise((r) => setTimeout(r, 1500));
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0, "připomenutí je vypnuté");
  // na Windows nejde smazat soubor, který má program otevřený; otevře si ho i záloha na pozadí,
  // proto se mazání opakuje (jen s recursive)
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke('close_tree').then(() => done(), (e) => done(String(e)));",
  );
  rmSync(file, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});

test("dlouhé jméno ve výročích zůstane ve svém řádku", async () => {
  await driver.executeScript("localStorage.removeItem('recentFiles'); localStorage.removeItem('openLastOnStart')");
  await driver.navigate().refresh();
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Maxmiliána Bartolomějka Klementýna Apolonie");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Kalendářní Předlouhá");
  await (await inModal(By.css("input.date"))).sendKeys(birth);
  const living = await inModal(By.xpath(".//label[normalize-space(.)='žijící']/input"));
  if (await living.isSelected()) await living.click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await tool("Výročí a kalendář");
  await el(By.css(".list button.person"));
  const box = await driver.executeScript(`
    const name = document.querySelector(".list button.person");
    const cross = name.querySelector("span");
    const words = document.createRange();
    words.selectNodeContents(name.firstChild);
    const lines = [...words.getClientRects()];
    const row = name.closest("li").getBoundingClientRect(), rect = name.getBoundingClientRect();
    return {
      lines: lines.length, top: rect.top - row.top, bottom: row.bottom - rect.bottom,
      cross: cross?.textContent.trim(), crossOff: cross && Math.abs(cross.getBoundingClientRect().bottom - lines.at(-1).bottom),
    };`);
  assert.ok(box.lines >= 2, `jméno se má zalomit, řádků ${box.lines}`);
  assert.ok(box.top >= 0 && box.bottom >= 0, `jméno přetéká z řádku: ${JSON.stringify(box)}`);
  assert.equal(box.cross, "†");
  assert.ok(box.crossOff < 3, "křížek je na posledním řádku jména");
  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
  await close();
});
