// Rodokmen jen k prohlížení: uživatel nemá právo zapisovat do složky (sdílený rodokmen,
// který upravuje někdo jiný), nebo je jen pro čtení sám soubor. Prohlížet jde všechno, nic se
// vedle souboru nezapisuje, úprava skončí srozumitelnou hláškou a rodokmen jde uložit jinam.
// Syntetická data.
import { after, test } from "node:test";
import { spawn, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, exe, gone, inModal, menu, modal, useApp } from "./helpers.mjs";

const windows = process.platform === "win32";
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-cteni-"));
const EVERYONE = "*S-1-1-0";

/** Zakáže zakládat soubory ve složce; samotné soubory v ní zapisovat jdou. */
function lockFolder(folder) {
  if (windows) {
    const r = spawnSync("icacls", [folder, "/deny", `${EVERYONE}:(WD,AD)`], { encoding: "utf8" });
    assert.equal(r.status, 0, r.stdout + r.stderr);
  } else chmodSync(folder, 0o555);
}
function unlockFolder(folder) {
  if (windows) spawnSync("icacls", [folder, "/remove:d", EVERYONE]);
  else chmodSync(folder, 0o755);
}
/** Platí pro tento účet práva? (Správce systému na Linuxu zapisuje všude.) */
function rightsApply() {
  const probe = path.join(dir, "prava");
  mkdirSync(probe);
  lockFolder(probe);
  try {
    writeFileSync(path.join(probe, "x"), "");
    return false;
  } catch {
    return true;
  } finally {
    unlockFolder(probe);
    rmSync(probe, { recursive: true, force: true });
  }
}
const skip = rightsApply() ? false : "práva pro tento účet neplatí";
const folders = [];

/** Příkaz jádra; vrací výsledek, nebo `{ error }` s hláškou. */
const call = (cmd, args = {}) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ value: v }), (e) => done({ error: String(e?.message ?? e) }));",
    cmd,
    args,
  );
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const openFromExplorer = (file) => spawn(exe, [file], { stdio: "ignore" });
/** Názvy a obsah souborů ve složce. */
const contents = (folder) => readdirSync(folder).sort().map((f) => [f, readFileSync(path.join(folder, f)).toString("base64")]);
/** Hlášky v chybovém pruhu kromě trvalého upozornění na soubor jen pro čtení. */
const errors = async () => {
  const bars = await driver.findElements(By.css(".app > .error:not(.read-only)"));
  return Promise.all(bars.map((b) => b.getText()));
};
const noErrors = async (where) => assert.deepEqual(await errors(), [], where);
const closeWindow = async () => {
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));
};

const person = (given, sex) => ({
  sex,
  living: true,
  locked: false,
  names: [{ given, surname: "Sdílený", kind: "Primary", prefix_title: "", suffix_title: "" }],
  events: [],
  attributes: [],
  notes: [],
});

/** Složka s rodokmenem (Jan a jeho otec Josef); rodokmen je zavřený. */
async function sharedTree(name) {
  const folder = path.join(dir, name);
  mkdirSync(folder);
  const file = path.join(folder, "Rodina.atavia");
  assert.equal((await call("new_tree", { path: file })).error, undefined);
  const jan = await call("create_person", { data: person("Jan", "Male") });
  assert.equal(jan.error, undefined);
  const father = await call("add_relative", { anchor: jan.value.value, relative: "parent", source: { new: person("Josef", "Male") } });
  assert.equal(father.error, undefined);
  await call("person_card", { id: jan.value.value });
  await call("close_tree");
  // vlastní značka „otevřeno“ zmizí do pár sekund
  await driver.wait(() => !existsSync(`${file}.otevreno`), 10000, "značka po zavření zůstala");
  return { folder, file };
}

/** Otevře rodokmen, projde ho a ověří, že se ve složce nic nezměnilo ani po zavření. */
async function browse({ folder, file }) {
  const before = contents(folder);
  openFromExplorer(file);
  await el(containing("Do tohoto souboru nejde zapisovat"), 20000);
  await el(byText("Uložit jinam…", "button"));
  await el(containing("Jan Sdílený", "h1"));
  await noErrors("karta osoby");
  // karta příbuzného a zpět
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(., 'Josef')]"));
  await el(containing("Josef Sdílený", "h1"));
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(., 'Jan')]"));
  await el(containing("Jan Sdílený", "h1"));
  await noErrors("přechod mezi osobami");

  // strom a jeho uložení do PDF (totéž, co jde do tisku)
  await click(byText("Strom", "button"));
  await el(By.css(".tree-slot svg"));
  await noErrors("strom");
  const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="#eee"/></svg>';
  const pdf = path.join(dir, `${path.basename(folder)}.pdf`);
  const options = { paper: "A4", orientation: "auto", layout: "fit", margin_mm: 10, title: "Strom" };
  const printed = await call("export_svg", { svg, format: "pdf", options, pngScale: 1, pngDpi: null, path: pdf });
  assert.equal(printed.error, undefined);
  assert.ok(existsSync(pdf));

  // statistika
  await menu("Přehledy", "Statistika");
  await modal();
  await (await inModal(byText("Přehled", "button"))).click();
  await noErrors("statistika");
  await closeWindow();

  // web do jednoho souboru mimo složku s rodokmenem
  const web = path.join(dir, `${path.basename(folder)}.html`);
  await menu("Tisk a export", "Webové stránky…");
  await el(containing("Web bude mít 2 osoby"));
  await driver.executeScript(`window.__webSave = ${JSON.stringify(web)}`);
  await (await inModal(By.xpath(".//button[normalize-space(.)='Uložit…']"))).click();
  await click(By.xpath('//button[@role="menuitem"][normalize-space(.)="Jeden soubor k poslání…"]'));
  await el(containing("uložit do mobilu"));
  assert.match(readFileSync(web, "utf8"), /Josef/);
  await closeWindow();
  await noErrors("export webu");

  // značka „otevřeno“ se obnovuje po dvou sekundách; tady žádná vzniknout nesmí
  await pause(2500);
  assert.deepEqual(readdirSync(folder), ["Rodina.atavia"]);
  return before;
}

async function closeAndCompare({ folder }, before) {
  await click(byText("Karta osoby", "button"));
  await menu("Soubor", "Zavřít");
  await el(byText("Nový rodokmen", "button"));
  await pause(2500);
  assert.ok(JSON.stringify(contents(folder)) === JSON.stringify(before), "složka s rodokmenem se změnila");
}

after(async () => {
  await driver?.executeScript("localStorage.removeItem('recentFiles'); localStorage.removeItem('openLastOnStart');").catch(() => {});
  if (driver) await call("close_tree").catch(() => {});
  for (const f of folders) unlockFolder(f);
  await pause(2500);
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
});

useApp({ inlineCard: true });

test("složka bez práva zápisu: prohlížet jde všechno a nic se nezapíše", { skip }, async () => {
  const tree = await sharedTree("Složka");
  folders.push(tree.folder);
  lockFolder(tree.folder);
  const before = await browse(tree);
  await closeAndCompare(tree, before);
});

test("rodokmen, který právě upravuje někdo jiný, se k prohlížení otevře bez otázky", { skip }, async () => {
  const tree = await sharedTree("Cizí");
  writeFileSync(`${tree.file}.otevreno`, `computer=JINY-POCITAC\ntime=${Math.floor(Date.now() / 1000) - 60}\n`);
  folders.push(tree.folder);
  lockFolder(tree.folder);
  const before = contents(tree.folder);
  openFromExplorer(tree.file);
  await el(containing("Jan Sdílený", "h1"), 20000);
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0);
  await closeAndCompare(tree, before);
});

test("soubor jen pro čtení: úprava skončí hláškou a po uložení jinam funguje", { skip }, async () => {
  const tree = await sharedTree("Soubor");
  // na Windows zaškrtnuté „Jen pro čtení“ ve vlastnostech souboru
  chmodSync(tree.file, 0o444);
  const before = await browse(tree);

  // políčka na kartě jsou zašedlá, takže se nedá napsat nic, co by se ztratilo
  await click(byText("Karta osoby", "button"));
  const given = By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']");
  assert.equal(await (await el(given)).isEnabled(), false);
  assert.equal(await (await el(containing("Přidat matku", "button"))).isEnabled(), false);

  // nová osoba a akce z nabídky pravého tlačítka řeknou proč
  const message = containing("Rodokmen je otevřený jen pro čtení, měnit ho nejde.", "div");
  const dismiss = async () => {
    await click(byText("zavřít", "button"));
    await gone(message);
  };
  await click(By.css(".split button:first-child"));
  await el(message);
  await dismiss();
  await click(containing("Přidat partnera", "button"));
  await el(message);
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0);
  await dismiss();
  await click(byText("+ Vložit…", "button"));
  await el(message);
  await dismiss();
  const row = await el(By.xpath("//ul[contains(@class,'people')]//button[contains(., 'Josef')]"));
  await driver.actions().contextClick(row).perform();
  await click(By.xpath('//button[@role="menuitem"][contains(., "Smazat")]'));
  await el(message);
  await dismiss();
  assert.equal((await driver.findElements(By.css("ul.people button[data-id]"))).length, 2);

  // i úprava, kterou by okno pustilo dál, skončí v jádru radou
  const refused = await call("create_person", { data: person("Petr", "Male") });
  assert.match(refused.error, /jen pro čtení/);
  assert.match(refused.error, /Uložit jako/);
  assert.ok(JSON.stringify(contents(tree.folder)) === JSON.stringify(before), "soubor se změnil");

  // Uložit jinam: upozornění zmizí a na kartě jde psát
  const copy = path.join(dir, "Kopie.atavia");
  await driver.executeScript(`window.__treeSave = ${JSON.stringify(copy)}`);
  await click(byText("Uložit jinam…", "button"));
  await gone(containing("Do tohoto souboru nejde zapisovat"));
  await driver.wait(async () => (await el(given)).isEnabled(), 10000, "karta zůstala zašedlá");
  assert.equal((await call("create_person", { data: person("Petr", "Male") })).error, undefined);
  assert.ok(JSON.stringify(contents(tree.folder)) === JSON.stringify(before), "původní soubor se změnil");
  await driver.executeScript("delete window.__treeSave");
  await call("close_tree");
  chmodSync(tree.file, 0o644);
});
