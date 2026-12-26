// Kontrola souboru: údaje, které na sebe po zásahu jiného programu nenavazují, se po otevření
// jednou klidně oznámí, zůstanou v Kontrole rodokmenu a jde se vrátit k záloze.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, exe, gone, inModal, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-soubor-"));
const file = path.join(dir, "Rodina.atavia");

const call = (cmd, args = {}) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ value: v }), (e) => done({ error: String(e?.message ?? e) }));",
    cmd,
    args,
  );
const person = {
  sex: "Male",
  living: true,
  locked: false,
  names: [{ given: "Jan", surname: "Souborový", kind: "Primary", prefix_title: "", suffix_title: "" }],
  events: [],
  attributes: [],
  notes: [],
};
const opened = async () => {
  spawn(exe, [file], { stdio: "ignore" });
  await el(containing("Jan Souborový", "h1"), 20000);
};
const close = async () => {
  await menu("Soubor", "Zavřít");
  await el(byText("Nový rodokmen", "button"));
};
/** Počká, až vznikne `n` záloh, a nechá uběhnout vteřinu: zálohy se jmenují podle vteřiny
 *  a další ve stejné vteřině by poslední přepsala. */
const backups = async (n) => {
  await driver.wait(async () => (await call("list_backups", { path: file })).value.length === n, 10000, `záloh má být ${n}`);
  await new Promise((r) => setTimeout(r, 1100));
};
const noWindow = () => gone(By.css("[aria-modal]"));

after(async () => {
  await driver
    ?.executeScript("for (const k of ['recentFiles', 'openLastOnStart', 'atavia.fileCheckSeen']) localStorage.removeItem(k);")
    .catch(() => {});
  if (driver) await call("close_tree").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
});

useApp();

test("zásah jiného programu se oznámí jednou a zmizí po obnovení zálohy", async () => {
  assert.equal((await call("new_tree", { path: file })).error, undefined);
  // první záloha vzniká už při založení a je v ní prázdný rodokmen
  await backups(1);
  assert.equal((await call("create_person", { data: person })).error, undefined);
  await call("close_tree");
  await opened();
  // v pořádku: žádné okno
  const clean = (await call("check_file")).value;
  assert.deepEqual([clean.broken, clean.outside], [[], []]);
  await noWindow();
  await close();
  // druhá je z otevření rodokmenu s osobou, před zásahem
  await backups(2);

  const db = new DatabaseSync(file, { enableForeignKeyConstraints: false });
  db.exec("INSERT INTO event (id, kind, person_id) VALUES (71, 'birth', 999)");
  db.close();

  await opened();
  await el(containing("Do souboru zapisoval jiný program"));
  await el(containing("event → person: 1× (71)", "pre"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await noWindow();
  await close();

  // podruhé se samo neukáže, je ale v Kontrole rodokmenu
  await opened();
  await menu("Rodokmen", "Kontrola rodokmenu…");
  await el(containing("Některé údaje v souboru na sebe správně nenavazují."));
  assert.equal((await driver.findElements(containing("Do souboru zapisoval jiný program"))).length, 0);
  await (await el(byText("Podrobnosti…", "button"))).click();
  await (await inModal(byText("Obnovit ze zálohy…", "button"))).click();
  // druhá nejstarší záloha je z otevření před zásahem
  await (await el(By.xpath("(//*[@aria-modal]//ul[contains(@class,'list')]/li)[last()-1]//button"))).click();
  await (await el(By.xpath("//*[@aria-modal]//div[contains(@class,'confirm')]//button[contains(@class,'primary')]"))).click();
  await noWindow();
  await el(containing("Jan Souborový", "h1"), 20000);
  assert.deepEqual((await call("check_file")).value.broken, []);
});
