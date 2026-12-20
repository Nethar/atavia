// Otevření rodokmenu předaného programu: druhé spuštění programu se souborem
// (jako dvojklik v průzkumníku, když už program běží) ho předá otevřenému oknu.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { byText, containing, driver, el, exe, useApp } from "./helpers.mjs";

// malý vymyšlený rodokmen ve formátu Ancestry 1 (.rodx = XML)
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-"));
const file = path.join(dir, "Předaný rodokmen.rodx");
writeFileSync(
  file,
  `<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>Předaný rodokmen</Name><ActivePerson>1</ActivePerson></General><Photos/><Documents/><Files/><Groups/>
<People><Person><Number>1</Number><ID>1</ID><FirstName>Bohumil</FirstName><LastName>Předaný</LastName><Gender>M</Gender>
<Locked>false</Locked><IsLiving>false</IsLiving><Head>false</Head><InsertDate/><LastChange/></Person></People>
<Partnerships/><Trees/></Ancestry>`,
);

// Otevřený soubor se zapíše do naposledy otevřených; další soubor testů by ho po spuštění
// otevřel znovu místo úvodní obrazovky. Proto se seznam smaže a rodokmen zavře.
after(async () => {
  await driver?.executeScript("localStorage.removeItem('recentFiles'); localStorage.removeItem('openLastOnStart');").catch(() => {});
  await driver
    ?.executeAsyncScript(
      "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(() => done(), () => done());",
    )
    .catch(() => {});
  // zápis localStorage se do souboru dostane se zpožděním
  await new Promise((r) => setTimeout(r, 2500));
});

useApp();

test("Druhé spuštění se souborem ho otevře v běžícím okně", async () => {
  // okno je připravené (může v něm být naposledy otevřený rodokmen z jiného testu)
  await el(byText("Nový rodokmen", "button"));
  const second = spawn(exe, [file], { stdio: "ignore" });
  const exited = new Promise((r) => second.on("exit", r));
  await el(containing("Bohumil Předaný", "h1"), 20000);
  // druhá instance se sama ukončí, okno zůstane jen jedno
  await Promise.race([exited, new Promise((_, no) => setTimeout(() => no(new Error("druhá instance neskončila")), 10000))]);
});
