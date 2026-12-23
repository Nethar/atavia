// Výběr fotek do videa Životní příběh: řádek s počtem, mřížka se zaškrtávátky, nejvýš osm.
// Osoba i fotky jsou syntetické.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { drawFaces } from "./drawFaces.mjs";
import { assert, By, byText, cardMore, click, containing, driver, el, gone, inModal, menu, modal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-video-photos-"));
const ged = path.join(dir, "fotky.ged");
const saved = path.join(dir, "Fotky.atavia");
writeFileSync(
  ged,
  `0 HEAD
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @I1@ INDI
1 NAME Adam /Zkušební/
1 SEX M
1 BIRT
2 DATE 1 JAN 1900
1 DEAT
2 DATE 1 JAN 1970
0 TRLR
`,
);

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver
    ?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('atavia.video');")
    .catch(() => {});
  // Windows nedovolí smazat soubor, který má program otevřený
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const chosen = (text) => el(By.xpath(`//*[contains(@class,'photos')][contains(normalize-space(.), '${text}')]`));
const box = (title) => By.xpath(`//div[@aria-label='Fotky do videa']//label[contains(., '${title}')]//input`);

test("výběr fotek: osm předem, víc nejde, volba platí hned i po novém otevření okna", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Fotky' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');" +
      "localStorage.setItem('atavia.video', JSON.stringify({ output: 'video', concept: 'life' }));" +
      "localStorage.removeItem('atavia.media');",
    saved,
  );
  await driver.navigate().refresh();
  await click(containing("Zkušební Adam", "button"));
  await el(containing("Adam Zkušební", "h1"));

  // deset různých fotek, rok se předvyplní z názvu souboru
  const files = [];
  for (let k = 0; k < 10; k++) {
    const file = path.join(dir, `foto ${1910 + k * 5}.png`);
    await drawFaces(file, 240, 180, [{ cx: 120, cy: 100, r: 50 + k, from: 0, width: 240, bg: `hsl(${k * 36} 40% 45%)` }]);
    files.push(file);
  }
  await driver.executeScript("window.__mediaPick = arguments[0]", files);
  await click(byText("+ Vložit…", "button"));
  await modal();
  await click(By.xpath("//div[@aria-modal]//footer//button[starts-with(normalize-space(.), 'Vložit')]"));
  await gone(By.css("[aria-modal]"));
  await el(containing("Fotky a dokumenty (10)", "h2"));

  await cardMore("Video a obrázky…");
  await modal();
  await chosen("8 z 10");
  await click(byText("Vybrat…", "button"));
  assert.ok(await (await el(box("foto 1910"))).isSelected());
  // osm je nejvíc: další jde zaškrtnout, až se některá odškrtne
  assert.ok(!(await (await el(box("foto 1955"))).isEnabled()));
  await click(box("foto 1910"));
  await click(box("foto 1915"));
  await click(box("foto 1955"));
  await chosen("7 z 10");
  await click(byText("Hotovo", "button"));
  await gone(By.css("[aria-label='Fotky do videa']"));
  await driver.wait(async () => (await inModal(byText("Uložit video…", "button"))).isEnabled(), 15000, "video není připravené");

  // v obrázku se fotky nevybírají
  await (await inModal(By.xpath(".//label[contains(@class, 'seg') and contains(., 'Obrázek')]"))).click();
  await gone(byText("Vybrat…", "button"));
  await (await inModal(By.xpath(".//label[contains(@class, 'seg') and contains(., 'Video')]"))).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // výběr se pamatuje, automatický výběr ho zruší
  await cardMore("Video a obrázky…");
  await chosen("7 z 10");
  await click(byText("Vybrat…", "button"));
  assert.ok(await (await el(box("foto 1955"))).isSelected());
  await click(byText("Vybrat automaticky", "button"));
  await chosen("8 z 10");
  assert.ok(!(await (await el(box("foto 1955"))).isSelected()));
  await click(byText("Hotovo", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  assert.equal(await invoke("close_tree", {}), null);
});
