// Výměna rodokmenu při rozepsaném políčku na kartě: rozepsané se uloží ještě do původního
// rodokmenu a do nově otevřeného se nedostane (nesmí přepsat osobu se stejným číslem).
// Karta nově otevřeného rodokmenu pak ukládá dál.
// Syntetická data.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, containing, driver, el, exe, Key, newTreeWithPerson, useApp } from "./helpers.mjs";

// druhý rodokmen ve formátu Ancestry 1 (.rodx = XML), osoba má stejné číslo jako ta v prvním
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-"));
const file = path.join(dir, "Druhý rodokmen.rodx");
writeFileSync(
  file,
  `<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>Druhý rodokmen</Name><ActivePerson>1</ActivePerson></General><Photos/><Documents/><Files/><Groups/>
<People><Person><Number>1</Number><ID>1</ID><FirstName>Bohumil</FirstName><LastName>Druhý</LastName><Gender>M</Gender>
<Locked>false</Locked><IsLiving>false</IsLiving><Head>false</Head><InsertDate/><LastChange/></Person></People>
<Partnerships/><Trees/></Ancestry>`,
);

after(async () => {
  await driver?.executeScript("localStorage.removeItem('recentFiles'); localStorage.removeItem('openLastOnStart');").catch(() => {});
  await driver
    ?.executeAsyncScript(
      "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(() => done(), () => done());",
    )
    .catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
});

useApp({ inlineCard: true });

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done(v), (e) => done({ error: e }));",
    cmd,
    args,
  );

test("rozepsané políčko se při otevření jiného rodokmenu uloží do původního", async () => {
  await newTreeWithPerson();
  const first = await driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles') || '[]')[0]?.path");
  assert.ok(first, "nový rodokmen je mezi naposledy otevřenými");

  // jméno se přepíše, ale kurzor zůstane v políčku (uložilo by se až po jeho opuštění)
  const given = await el(By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']"));
  await given.clear();
  await given.sendKeys("Rozepsaný");

  // jiný rodokmen předaný programu (jako dvojklik ve Finderu nebo Průzkumníku)
  spawn(exe, [file], { stdio: "ignore" });
  await el(containing("Bohumil Druhý", "h1"), 20000);
  // čas na případné opožděné uložení
  await new Promise((r) => setTimeout(r, 1500));

  const second = await invoke("tree_info", {});
  assert.ok(!second?.error, `údaje o druhém rodokmenu: ${JSON.stringify(second)}`);
  const names = await driver.executeScript(
    "return [...document.querySelectorAll('h1')].map((h) => h.textContent).join(' | ')",
  );
  assert.ok(names.includes("Bohumil Druhý") && !names.includes("Rozepsaný"), `karta druhého rodokmenu: ${names}`);

  // druhý rodokmen osobu z prvního nepřevzal …
  const card = await invoke("person_card", { id: 1 });
  assert.equal(card?.person?.name, "Bohumil Druhý", "osoba v druhém rodokmenu zůstala beze změny");

  // … a karta nově otevřeného rodokmenu dál ukládá, i když má osoba stejné číslo jako ta předtím
  const other = await el(By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']"));
  await other.clear();
  await other.sendKeys("Upravený", Key.TAB);
  await driver.wait(async () => (await invoke("person_card", { id: 1 }))?.person?.name === "Upravený Druhý", 5000, "úprava v nově otevřeném rodokmenu se uložila");

  // … a v prvním rodokmenu je rozepsané jméno uložené
  const reopened = await invoke("open_tree", { path: first, password: null, saveTo: null });
  assert.ok(!reopened?.error, `první rodokmen se otevřel: ${JSON.stringify(reopened)}`);
  const people = reopened.people.map((p) => `${p.given} ${p.surname}`);
  assert.ok(people.includes("Rozepsaný Testovací"), `osoby v prvním rodokmenu: ${people.join(", ")}`);
});
