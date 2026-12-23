// Snímek stažený z webu archivu: podle názvu souboru se pramen založí nebo najde, zápis dostane
// číslo snímku a obrázek. Z názvu jen se signaturou se nabídne založení. Syntetické soubory.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, gone, inModal, newTreeWithPerson, click, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-archiv-"));
const file = (name) => {
  const p = path.join(dir, name);
  // různé snímky mají různý obsah (bajty za koncem PNG), stejný by se vložil jen jednou
  writeFileSync(p, Buffer.concat([PNG, Buffer.from(name)]));
  return p;
};
const OPAVA = "zao165_inv_c_9942_sign_pr_viii_18_1860_1904_n_rokytnice_";
const editor = "//div[contains(@class,'card-editor')]";
const button = (text) => By.xpath(`.//button[contains(normalize-space(.), ${JSON.stringify(text)})]`);
/** Řádky pramenů na kartě: název pramene, strana a počet obrázků, které se opravdu načetly (rozbitý náhled má šířku 0). */
const rows = () =>
  driver.executeScript(`return [...document.querySelectorAll('.citation')].map((c) => [
    c.querySelector('select').selectedOptions[0]?.text ?? '', c.querySelector('input.page').value, [...c.querySelectorAll('button.img img')].filter((i) => i.complete && i.naturalWidth > 0).length])`);
async function waitRows(check, message) {
  try {
    await driver.wait(async () => check(await rows()), 10000);
  } catch {
    assert.fail(`${message}: ${JSON.stringify(await rows())}`);
  }
}
async function pickFiles(...paths) {
  await driver.executeScript("window.__mediaPick = arguments[0]", paths);
  await click(By.xpath(`${editor}//button[contains(normalize-space(.),'Snímek z archivu')]`));
}

test("snímek z archivu založí nebo najde pramen podle názvu souboru", async () => {
  await newTreeWithPerson();
  await click(By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='Narození']]`));

  // dva snímky téže knihy: nový pramen a jeden zápis přes dvě stránky
  await pickFiles(file(`${OPAVA}0141.png`), file(`${OPAVA}0142.png`));
  await waitRows((r) => r.length === 1 && r[0][0].includes("Matrika N Rokytnice 1860–1904") && r[0][1] === "snímek 141, 142" && r[0][2] === 2, "první zápis nesedí");
  await el(containing("Atavia založila pramen"));

  // další snímek téže knihy: pramen se najde, nezaloží se druhý
  await pickFiles(file(`${OPAVA}0150.png`));
  await waitRows((r) => r.length === 2 && r[1][0].includes("Matrika N Rokytnice") && r[1][1] === "snímek 150", "druhý zápis nesedí");
  const sources = await driver.executeScript(
    "return [...document.querySelector('.citation select').options].filter((o) => o.text.includes('Rokytnice')).length",
  );
  assert.equal(sources, 1);

  // v názvu je jen signatura: okno nového pramene s vyplněným archivem a signaturou
  const hradec = file("CZ_215000010_00190_HDLW6HCN_00234_sign-6496.png");
  await pickFiles(hradec);
  const title = await inModal(By.css('input[placeholder^="např. Matrika"]'));
  assert.equal(await (await inModal(By.xpath(".//label[starts-with(normalize-space(.),'Signatura')]/input"))).getAttribute("value"), "6496");
  await title.sendKeys("Matrika Z Zhoř 1850–1870");
  await (await inModal(button("Uložit"))).click();
  await gone(By.css("[aria-modal]"));
  await waitRows((r) => r.length === 3 && r[2][0].includes("Matrika Z Zhoř") && r[2][1] === "snímek 234" && r[2][2] === 1, "třetí zápis nesedí");

  // soubor vložený do nového řádku pramene opraví předvyplněný pramen podle názvu
  await click(By.xpath(`${editor}//button[normalize-space(.)='+ Pramen']`));
  await waitRows((r) => r.length === 4, "nový řádek chybí");
  await driver.executeScript("window.__mediaPick = arguments[0]", [hradec]);
  await click(By.xpath(`(${editor}//div[@data-drop-target='citation'])[4]//button[normalize-space(.)='vybrat soubor…']`));
  await waitRows((r) => r[3][0].includes("Matrika Z Zhoř") && r[3][1] === "snímek 234" && r[3][2] === 1, "řádek podle názvu nesedí");

  // neznámý název (vyfocená obrazovka): pramen vybírá uživatel, nic není předvybrané
  const unknown = [file("MZA_17035_O_1909-1913_snimek-239.png"), file("Snímek obrazovky 2026-12-22 v 21.30.00.png")];
  const attach = () => inModal(byText("Připojit", "button"));
  await pickFiles(...unknown);
  assert.equal(await (await attach()).isEnabled(), false);
  assert.equal(await (await inModal(By.css("select"))).getAttribute("value"), "");
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
  assert.equal((await rows()).length, 4, "zrušený dotaz nic nepřipojí");

  await pickFiles(...unknown);
  await (await inModal(byText("Nový pramen…", "button"))).click();
  await (await inModal(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Matrika O Brno 1909–1913");
  await (await inModal(button("Uložit"))).click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 1, 5000);
  const chosen = await driver.executeScript("return document.querySelector('[aria-modal] select').selectedOptions[0]?.text ?? ''");
  assert.ok(chosen.includes("Matrika O Brno"), `založený pramen má být vybraný: ${chosen}`);
  await (await attach()).click();
  await gone(By.css("[aria-modal]"));
  await waitRows((r) => r.length === 5 && r[4][0].includes("Matrika O Brno") && r[4][1] === "" && r[4][2] === 2, "neznámé snímky nesedí");
  await el(containing("Doplňte stranu nebo číslo snímku"));
  // zbytek testu počítá se čtyřmi řádky
  await click(By.xpath(`(${editor}//div[contains(concat(' ',@class,' '),' citation ')])[5]//button[contains(@class,'remove')]`));
  await waitRows((r) => r.length === 4, "řádek se neodebral");

  // adresa snímku z Acta Publica: neznámou knihu nabídne založit, známou příště najde
  const address = (n) => `https://www.mza.cz/actapublica/matrika/detail/8871?image=216000010-000253-003374-000000-007858-000000-VR-B08346-00${n}.jp2`;
  const row = (n) => `(${editor}//div[@class='citation' or contains(@class,'citation ')])[${n}]`;
  const setUrl = async (n, value) => {
    const input = await el(By.xpath(`${row(n)}//input[contains(@class,'url')]`));
    await input.clear();
    await input.sendKeys(value);
  };
  await click(By.xpath(`${editor}//button[normalize-space(.)='+ Pramen']`));
  await waitRows((r) => r.length === 5, "nový řádek chybí");
  await setUrl(5, address(690));
  await click(By.xpath(`${editor}//button[normalize-space(.)='Založit pramen…']`));
  await (await inModal(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Matrika N Kostelec 1837–1881");
  assert.equal(await (await inModal(By.xpath(".//label[starts-with(normalize-space(.),'Signatura')]/input"))).getAttribute("value"), "7858");
  await (await inModal(button("Uložit"))).click();
  await gone(By.css("[aria-modal]"));
  await waitRows((r) => r[4][0].includes("Matrika N Kostelec") && r[4][1] === "snímek 69", "pramen podle adresy nesedí");
  await click(By.xpath(`${editor}//button[normalize-space(.)='+ Pramen']`));
  await waitRows((r) => r.length === 6, "nový řádek chybí");
  await driver.executeScript(
    "const s = arguments[0]; s.value = [...s.options].find((o) => o.text.includes('Rokytnice')).value; s.dispatchEvent(new Event('change', { bubbles: true }));",
    await el(By.xpath(`${row(6)}//select`)),
  );
  await setUrl(6, address(700));
  await waitRows((r) => r[5][0].includes("Matrika N Kostelec") && r[5][1] === "snímek 70", "známá kniha podle adresy nesedí");
  await setUrl(6, address(710));
  await waitRows((r) => r[5][1] === "snímek 71", "strana se nezměnila s adresou");
});
