// Co přibylo (nabídka Přehledy): porovnání se zálohou starou několik dní.
import { after, test } from "node:test";
import { mkdtempSync, renameSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, el, gone, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-news-"));
const ged = path.join(dir, "novinky.ged");
const saved = path.join(dir, "Novinky.atavia");
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Karel /Novotný/", "1 SEX M", "1 BIRT", "2 DATE 1980", "1 FAMC @F1@",
    "0 @I2@ INDI", "1 NAME Josef /Novotný/", "1 SEX M", "1 BIRT", "2 DATE 1950", "1 FAMS @F1@",
    "0 @F1@ FAM", "1 HUSB @I2@", "1 CHIL @I1@",
    "0 TRLR",
  ].join("\n") + "\n",
);

after(async () => {
  await driver?.executeScript("['openLastOnStart', 'recentFiles', 'newsAge', 'newsLook'].forEach((k) => localStorage.removeItem(k))").catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const invoke = async (cmd, args) => {
  const [ok, error] = await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((r) => done([r ?? null, null]), (e) => done([null, String(e?.message ?? e)]));",
    cmd,
    args,
  );
  assert.equal(error, null, cmd);
  return ok;
};

test("nový předek proti záloze a cesta na jeho kartu", async () => {
  await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved });
  // záloha z otevření zestárne o pět dní
  const backups = await driver.wait(async () => {
    const list = await invoke("list_backups", { path: saved });
    return list.length ? list : null;
  }, 20000);
  const old = new Date(Date.now() - 5 * 86400e3).toISOString();
  renameSync(backups[0].path, path.join(path.dirname(backups[0].path), `Novinky ${old.slice(0, 10)} ${old.slice(11, 19).replaceAll(":", "-")}.atavia`));

  const father = { sex: "Male", living: false, locked: false, events: [], attributes: [], notes: [], names: [{ kind: "Primary", given: "Vincenc", surname: "Novotný", prefix_title: "", suffix_title: "" }] };
  await invoke("add_relative", { anchor: 2, relative: "parent", source: { new: father } });
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Novinky' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(normalize-space(.), 'Novotný Karel')]"));
  await el(containing("Karel Novotný", "h1"));

  await menu("Přehledy", "Co přibylo…");
  await el(containing("1 nový přímý předek, 1 nový člověk celkem"));
  const people = await driver.findElements(By.css("[aria-modal] [data-person]"));
  assert.equal(people.length, 3);
  const box = await driver.findElement(By.xpath("//*[@aria-modal]//*[local-name()='g'][@data-person][contains(., 'Vincenc')]/*[local-name()='rect'][1]"));
  await driver.actions().move({ origin: box }).click().perform();
  await gone(By.css("[aria-modal]"));
  await el(containing("Vincenc Novotný", "h1"));
});
