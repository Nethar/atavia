// Životopis osoby (tlačítko na kartě) a kniha rodu (nabídka Export).
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, settled, useApp, menu } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

test("životopis z karty osoby a kniha rodu", async () => {
  await newTreeWithPerson();
  await click(byText("Životopis", "button"));
  await modal();
  await el(containing("Datum ani místo narození osoby Jan Testovací nejsou známé."));
  await el(byText("Kopírovat text", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  await el(containing("Výchozí osoba: Jan Testovací"));
  await el(containing("V knize bude 1 osoba."));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("kniha předků s čísly podle Kekuleho", async () => {
  await familyTree();
  await click(containing("Testovací Jan", "button"));
  await el(containing("Jan Testovací", "h1"));
  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  // výchozí je kniha potomků
  await el(containing("V knize bude 1 osoba."));
  await (await inModal(By.xpath(".//label[normalize-space(.)='Předci']/input"))).click();
  await el(containing("Čísla jsou podle Kekuleho"));
  await el(containing("V knize budou 2 osoby."));
  // abecední kniha: všichni z rodokmenu, bez výchozí osoby, generací a stránkování po generacích
  await (await inModal(By.xpath(".//label[normalize-space(.)='Všichni abecedně']/input"))).click();
  await el(containing("pod písmeny abecedy"));
  await el(containing("Asi "));
  assert.equal((await driver.findElements(containing("Výchozí osoba:"))).length, 0);
  assert.equal((await driver.findElements(containing("Počet generací"))).length, 0);
  assert.equal((await driver.findElements(containing("Každá generace na novou stránku"))).length, 0);
  // zrušené vytváření nic neuloží a okno se vrátí; na malém rodokmenu je tlačítko vidět jen chvíli,
  // stiskne ho proto pozorovatel stránky. Kniha dvou osob by mohla být hotová dřív, než zrušení
  // do programu dorazí, proto první vytváření počká, až tam zrušení bude (příkazy chodí přes fetch).
  const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "atavia-kniha-")), "kniha.pdf");
  await driver.executeScript(`
    window.__bookSave = arguments[0];
    window.__cancelBook = true;
    window.__steps = 0;
    const send = window.fetch;
    const cancelled = new Promise((done) => {
      window.fetch = (url, ...rest) => {
        if (String(url).endsWith("/family_book_pdf")) return cancelled.then(() => send(url, ...rest));
        const answer = send(url, ...rest);
        if (String(url).endsWith("/cancel_work")) answer.finally(() => { window.fetch = send; done(); });
        return answer;
      };
    });
    new MutationObserver(() => {
      if (!document.querySelector(".saving [role=status]")) return;
      window.__steps++;
      if (!window.__cancelBook) return;
      window.__cancelBook = false;
      [...document.querySelectorAll(".saving button")].find((b) => b.textContent.trim() === "Zrušit").click();
    }).observe(document.body, { subtree: true, childList: true, characterData: true });
  `, file);
  await (await inModal(byText("Uložit PDF…", "button"))).click();
  await driver.wait(async () => (await driver.executeScript("return window.__steps")) > 0, 5000);
  await gone(By.css(".saving"));
  assert.equal(fs.existsSync(file), false);
  await (await inModal(byText("Uložit PDF…", "button"))).click();
  await gone(By.css("[aria-modal]"));
  assert.equal(fs.readFileSync(file).subarray(0, 4).toString(), "%PDF");
  await driver.executeScript("delete window.__bookSave");
  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  // odhad velikosti knihy se doplní až po otevření a posune okno, klik by mohl minout
  await settled();
  await (await inModal(By.xpath(".//label[contains(., 'Předci i potomci')]/input"))).click();
  await el(containing("počet generací platí na každou stranu"));
  await el(containing("V knize budou 2 osoby."));
  // snímky pramenů jsou jen na přání a volba se pamatuje
  const scans = () => inModal(By.xpath(".//label[normalize-space(.)='Snímky pramenů s přepisem']/input"));
  assert.equal(await (await scans()).isSelected(), false);
  await (await scans()).click();
  // z víc fotek zápisu se tiskne jedna, všechny jen na přání
  const all = () => inModal(By.xpath(".//label[normalize-space(.)='všechny fotky zápisu']/input"));
  assert.equal(await (await all()).isSelected(), false);
  await (await all()).click();
  // portréty a další fotografie se volí zvlášť
  const portraits = () => inModal(By.xpath(".//label[normalize-space(.)='Portréty']/input"));
  const photos = () => inModal(By.xpath(".//label[normalize-space(.)='Další fotografie']/input"));
  assert.equal(await (await portraits()).isSelected(), true);
  await (await photos()).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  assert.equal(await (await scans()).isSelected(), true);
  assert.equal(await (await all()).isSelected(), true);
  assert.equal(await (await portraits()).isSelected(), true);
  assert.equal(await (await photos()).isSelected(), false);
  await (await photos()).click();
  await (await all()).click();
  await (await scans()).click();
  // volba se pamatuje; vrátit potomky, aby další okna začínala výchozím stavem
  await (await inModal(By.xpath(".//label[normalize-space(.)='Potomci']/input"))).click();
  await el(containing("V knize bude 1 osoba."));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // volba z verzí, kde byla pro portréty i fotografie společná, platí pro obojí
  await driver.executeScript(`const o = JSON.parse(localStorage.getItem("biography"));
    delete o.portraits; o.photos = false; localStorage.setItem("biography", JSON.stringify(o));`);
  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  assert.equal(await (await portraits()).isSelected(), false);
  assert.equal(await (await photos()).isSelected(), false);
  await (await portraits()).click();
  await (await photos()).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
