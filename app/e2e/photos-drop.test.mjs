// Fotky přetažené z aplikace Fotky na Macu: rodinná fotka se uloží zmenšená, dokument celý
// a na dočasný soubor nejde vložit jen odkaz. Samotné převzetí originálu jde zkusit jen na Macu,
// tady se výsledek podstrčí.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, containing, driver, el, gone, inModal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-photos-"));

/** Velká vymyšlená fotka 4000 × 3000 uložená na disk. */
async function photo(name, hue) {
  const data = await driver.executeAsyncScript(
    `const done = arguments[arguments.length - 1];
     const c = Object.assign(document.createElement("canvas"), { width: 4000, height: 3000 });
     const g = c.getContext("2d");
     for (let i = 0; i < 6000; i++) { g.fillStyle = "hsl(" + (arguments[0] + (i * 7) % 50) + " 60% " + (30 + (i * 13) % 50) + "%)"; g.fillRect((i * 997) % 4000, (i * 613) % 3000, 160, 120); }
     done(c.toDataURL("image/jpeg", 0.95).split(",")[1]);`,
    hue,
  );
  const file = path.join(dir, name);
  writeFileSync(file, Buffer.from(data, "base64"));
  return file;
}

/** Pustí soubory do okna, jako by přišly z aplikace Fotky. */
const drop = (paths) =>
  driver.executeAsyncScript(
    `const done = arguments[arguments.length - 1];
     window.__photosDrop = { paths: arguments[0], photos: true };
     window.__TAURI_INTERNALS__.invoke("plugin:event|emit_to", {
       target: { kind: "Webview", label: "main" }, event: "tauri://drag-drop",
       payload: { paths: ["/Knihovna.photoslibrary/nahled.jpeg"], position: { x: 1, y: 1 } },
     }).then(() => done(null), (e) => done(String(e)));`,
    paths,
  );

const insert = async () => {
  await (await inModal(By.css("footer .primary, .primary"))).click();
  await gone(By.css("[aria-modal=true]"));
};
const widths = () => driver.executeScript("return [...document.querySelectorAll('.media .gallery img')].map((i) => i.naturalWidth)");
/** Skutečné šířky uložených obrázků (náhledy na kartě mohou být menší). */
const stored = () =>
  driver.executeAsyncScript(
    `const done = arguments[arguments.length - 1];
     const { invoke } = window.__TAURI_INTERNALS__;
     (async () => {
       const out = {};
       for (const m of await invoke("media_all")) out[m.title] = [m.kind, m.size, m.embedded];
       done(out);
     })();`,
  );

test("fotka z Fotek se zmenší, dokument zůstane celý", async () => {
  await newTreeWithPerson();
  const family = await photo("IMG_0001.jpeg", 20);
  assert.equal(await drop([family]), null);
  await inModal(containing("2560", "label"));
  assert.equal((await driver.findElements(By.css("[aria-modal=true] input[type=radio]"))).length, 0, "odkaz na dočasný soubor nejde zvolit");
  await insert();
  await el(By.css(".media .gallery img"));

  const page = await photo("IMG_0002.jpeg", 200);
  assert.equal(await drop([page]), null);
  await (await inModal(By.css("select option[value=document]"))).click();
  await insert();
  await driver.wait(async () => (await widths()).length === 2, 10000);

  const files = await stored();
  const { statSync } = await import("node:fs");
  assert.ok(files.IMG_0001[1] < statSync(family).size / 2, `fotka: ${files.IMG_0001}`);
  assert.equal(files.IMG_0002[1], statSync(page).size, "dokument se nezměnil");
  assert.ok(files.IMG_0001[2] && files.IMG_0002[2]);
});

test("místo originálu jen náhled: okno to řekne", async () => {
  const preview = path.join(dir, "Knihovna.photoslibrary");
  const { mkdirSync } = await import("node:fs");
  mkdirSync(preview, { recursive: true });
  const small = await photo(path.join("Knihovna.photoslibrary", "nahled.jpeg"), 100);
  assert.equal(await drop([small]), null);
  await inModal(containing("jen malý náhled"));
});
