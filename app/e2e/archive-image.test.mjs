// Snímek stažený z webu archivu: podle názvu souboru se v okně zápisu vyplní pramen a číslo
// snímku, nová kniha se založí při uložení. Z názvu jen se signaturou a z adresy neznámé
// knihy se nabídne založení. Syntetické soubory.
import { test } from "node:test";
import { assert, containing, driver, el, newTreeWithPerson, useApp } from "./helpers.mjs";
import { addRecord, chosenSource, field, imageFolder, inTop, newBook, openEvent, pickPhotos, press, saveRecord, waitPhotos, waitRows, windowsLeft } from "./records.mjs";

useApp({ inlineCard: true });

const file = imageFolder("archiv");
const OPAVA = "zao165_inv_c_9942_sign_pr_viii_18_1860_1904_n_rokytnice_";
const OPAVA_TITLE = "Matrika N Rokytnice 1860–1904";
const page = async () => (await field("Strana")).getAttribute("value");
const waitPage = async (text) => driver.wait(async () => (await page()) === text, 5000).catch(async () => assert.equal(await page(), text));

test("snímek z archivu vyplní pramen podle názvu souboru", async () => {
  await newTreeWithPerson();
  await openEvent("Narození");

  // dva snímky téže knihy: nový pramen a jeden zápis přes dvě stránky
  await addRecord();
  assert.equal(await chosenSource(), "", "pramen nesmí být předvybraný");
  await pickPhotos(file(`${OPAVA}0141.png`), file(`${OPAVA}0142.png`));
  await waitPhotos(2);
  await inTop(containing("založí se při uložení"));
  assert.equal(await chosenSource(), OPAVA_TITLE);
  await waitPage("snímek 141, 142");
  await saveRecord();
  await waitRows((r) => r.length === 1 && r[0][0] === OPAVA_TITLE && r[0][1] === "snímek 141, 142 · 2 fotky" && r[0][2], "první zápis nesedí");

  // další snímek téže knihy: pramen se najde
  await addRecord();
  await pickPhotos(file(`${OPAVA}0150.png`));
  await inTop(containing(`Podle názvu souboru: ${OPAVA_TITLE}.`));
  await waitPage("snímek 150");
  await saveRecord();
  await waitRows((r) => r.length === 2 && r[1][0] === OPAVA_TITLE, "druhý zápis nesedí");
  const books = await driver.executeAsyncScript(
    "const done = arguments[0]; window.__TAURI_INTERNALS__.invoke('sources_list').then((l) => done(l.filter((s) => s.title.includes('Rokytnice')).length), (e) => done(String(e)))",
  );
  assert.equal(books, 1, "kniha se nesmí založit dvakrát");

  // v názvu je jen signatura: okno nového pramene s vyplněným archivem a signaturou
  await addRecord();
  await pickPhotos(file("CZ_215000010_00190_HDLW6HCN_00234_sign-6496.png"));
  await inTop(containing("V názvu souboru je jen signatura 6496"));
  await press("Založit pramen…");
  assert.equal(await (await field("Signatura")).getAttribute("value"), "6496");
  await (await field("Název")).sendKeys("Matrika Z Zhoř 1850–1870");
  await press("Uložit");
  await windowsLeft(1);
  await waitPage("snímek 234");
  await saveRecord();
  await waitRows((r) => r.length === 3 && r[2][0] === "Matrika Z Zhoř 1850–1870" && r[2][1] === "snímek 234", "třetí zápis nesedí");

  // neznámý název (vyfocená obrazovka): pramen zůstane na uživateli, zápis jde uložit i bez něj
  await addRecord();
  await pickPhotos(file("Snímek obrazovky 2026-12-22 v 21.30.00.png"));
  await waitPhotos(1);
  assert.equal(await chosenSource(), "");
  await newBook("Matrika O Brno 1909–1913");
  await saveRecord();
  await waitRows((r) => r.length === 4 && r[3][0] === "Matrika O Brno 1909–1913", "neznámý snímek nesedí");
});

test("adresa snímku z Acta Publica: neznámou knihu nabídne založit, známou najde", async () => {
  const address = (n) => `https://www.mza.cz/actapublica/matrika/detail/8871?image=216000010-000253-003374-000000-007858-000000-VR-B08346-00${n}.jp2`;
  const setUrl = async (value) => {
    const input = await field("Odkaz na web");
    await input.clear();
    await input.sendKeys(value);
  };
  await addRecord();
  await setUrl(address(690));
  await inTop(containing("Adresa je z knihy"));
  await press("Založit pramen…");
  assert.equal(await (await field("Signatura")).getAttribute("value"), "7858");
  await (await field("Název")).sendKeys("Matrika N Kostelec 1837–1881");
  await press("Uložit");
  await windowsLeft(1);
  await waitPage("snímek 69");
  await saveRecord();
  await addRecord();
  await setUrl(address(700));
  await inTop(containing("Podle adresy: Matrika N Kostelec 1837–1881."));
  await waitPage("snímek 70");
  await setUrl(address(710));
  await waitPage("snímek 71");
  await saveRecord();
  await waitRows((r) => r.length === 6 && r[5][0].includes("Kostelec") && r[5][1] === "snímek 71", "zápis podle adresy nesedí");
  await el(containing("snímek 71"));
});
