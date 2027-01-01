// Přenosná verze: nastavení vedle programu, žádné zálohy. Na Windows se zkouší skutečný ZIP
// ze skriptu .github/scripts/portable.ps1, jinde složka se stejným obsahem.
import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { after, test } from "node:test";
import { assert, By, Key, byText, click, containing, driver, el, exe, gone, inModal, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

const windows = process.platform === "win32";
const repo = path.resolve(import.meta.dirname, "../..");
const work = mkdtempSync(path.join(os.tmpdir(), "atavia-prenosna-"));

/** Rozbalí přenosnou verzi do složky a vrátí cestu k programu. */
function unpack(name) {
  const target = path.join(work, name);
  const dir = path.join(target, "Atavia 2");
  if (windows) {
    const zip = path.join(work, "prenosna.zip");
    const run = (args) => {
      const r = spawnSync("pwsh", ["-NoProfile", ...args], { encoding: "utf8" });
      assert.equal(r.status, 0, r.stderr);
    };
    if (!existsSync(zip)) run(["-File", path.join(repo, ".github/scripts/portable.ps1"), "-Exe", exe, "-Zip", zip]);
    run(["-Command", `Expand-Archive -LiteralPath '${zip}' -DestinationPath '${target}'`]);
  } else {
    mkdirSync(dir, { recursive: true });
    copyFileSync(exe, path.join(dir, "Atavia 2.exe"));
    copyFileSync(path.join(repo, "app/src-tauri/portable/portable.txt"), path.join(dir, "portable.txt"));
  }
  assert.deepEqual(readdirSync(dir).sort(), ["Atavia 2.exe", "portable.txt"]);
  return path.join(dir, "Atavia 2.exe");
}

let program;
useApp({ prepare: () => (program = unpack("okno")) });
after(async () => {
  // Prohlížeč na Windows drží složky ještě chvíli po konci programu a maxRetries u prázdné
  // zamčené složky (EBUSY z rmdir) nečeká, proto se celé mazání zkouší znovu.
  for (let left = 20; ; left--) {
    try {
      return rmSync(work, { recursive: true, force: true });
    } catch (e) {
      if (!left) throw e;
      await new Promise((done) => setTimeout(done, 250));
    }
  }
});

test("O programu říká, že jde o přenosnou verzi", async () => {
  await menu("Nápověda", "O programu");
  await el(containing("přenosná verze", "p"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("místo záloh jen věta a žádné se nevytvoří", async () => {
  await newTreeWithPerson();
  await menu("Rodokmen", "Historie a zálohy…");
  await click(byText("Zálohy", "button"));
  await el(containing("Používáte přenosnou verzi Atavie", "p"));
  assert.equal((await driver.findElements(byText("Otevřít složku záloh", "button"))).length, 0);
  assert.equal(existsSync(path.join(path.dirname(program), "Data", "Zálohy")), false);
});

test("nabídka Soubor obnovu ze zálohy nenabízí", async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await click(byText("Soubor", "button"));
  await el(containing("Uložit kopii…", "button"));
  assert.equal((await driver.findElements(containing("Obnovit ze zálohy…", "button"))).length, 0);
  await driver.actions().sendKeys(Key.ESCAPE).perform();
});

test("data programu jsou vedle něj", async () => {
  const data = path.join(path.dirname(program), "Data");
  assert.ok(existsSync(path.join(data, "Temp")), "chybí Data/Temp");
  assert.equal(await driver.executeScript("return window.__ATAVIA_PORTABLE__"), path.dirname(program));
});

test("rodokmen zapamatovaný z jiného disku se otevře z disku programu", { skip: !windows }, async () => {
  const saved = await driver.executeScript(
    "const list = JSON.parse(localStorage.getItem('recentFiles')); const path = list[0].path;" +
      "list[0].path = 'Q:' + path.slice(2);" +
      "localStorage.setItem('recentFiles', JSON.stringify(list.slice(0, 1))); return path;",
  );
  assert.equal(saved.slice(0, 2).toLowerCase(), program.slice(0, 2).toLowerCase(), "rodokmen a program jsou na různých discích");
  // po spuštění se sám otevře naposledy otevřený; okno záloh z předchozího testu tím zmizí
  await driver.navigate().refresh();
  await el(containing("Jan Testovací", "h1"), 20000);
  const paths = await driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles')).map((f) => f.path)");
  assert.deepEqual(paths, [saved]);
});

// Disk s jiným písmenem dělá subst: Q: je tentýž disk, takže rodokmen je na obou místech.
test("rodokmen na dvou discích: program se zeptá a okno pro soubor začne na jeho disku", { skip: !windows }, async () => {
  const saved = await driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles'))[0].path");
  const other = `Q:${saved.slice(2)}`;
  const recent = () => driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles')).map((f) => f.path)");
  const start = async () => {
    await driver.executeScript("localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Q' }]))", other);
    await driver.navigate().refresh();
  };
  assert.equal(spawnSync("subst", ["Q:", `${saved.slice(0, 2)}\\`]).status, 0, "subst");
  try {
    await start();
    // zpětná lomítka se do XPath nehodí, cesty se porovnají v textu okna
    const question = await (await el(containing("Každý soubor se ukládá zvlášť", "p"))).getText();
    assert.ok(question.includes(other) && question.includes(saved), question);
    const folder = await driver.executeAsyncScript(
      "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('portable_folder', { tree: arguments[0] }).then(done, (e) => done(String(e)));",
      other,
    );
    assert.equal(folder, path.win32.dirname(saved));
    await click(byText(`Otevřít z ${saved.slice(0, 2)}`, "button"));
    await el(containing("Jan Testovací", "h1"), 20000);
    assert.deepEqual(await recent(), [saved]);
    // původní soubor jde nechat, příště se neptá
    await start();
    await click(byText("Otevřít z Q:", "button"));
    await el(containing("Jan Testovací", "h1"), 20000);
    assert.deepEqual(await recent(), [other]);
    await driver.navigate().refresh();
    await el(containing("Jan Testovací", "h1"), 20000);
  } finally {
    // zavřený rodokmen, aby na Q: nic nedrželo otevřený soubor
    await driver.executeScript("localStorage.setItem('recentFiles', '[]')");
    await menu("Soubor", "Zavřít").catch(() => {});
    spawnSync("subst", ["Q:", "/d"]);
  }
});

// WebDriver dává WebView2 vlastní složku dat, proto se umístění ověřuje při obyčejném spuštění.
test("bez WebDriveru jsou i data WebView2 vedle programu, v profilu nic", { skip: !windows }, async () => {
  // okno z předchozích testů by jinak spuštění převzalo
  await driver.quit().catch(() => {});
  await new Promise((r) => setTimeout(r, 2000));
  const plain = unpack("bez-ovladani");
  const app = spawn(plain, [], { stdio: "ignore", env: { ...process.env, ATAVIA_E2E: "1" } });
  try {
    const data = path.join(path.dirname(plain), "Data");
    for (let i = 0; i < 60 && !existsSync(path.join(data, "EBWebView", "Default")); i++) await new Promise((r) => setTimeout(r, 500));
    assert.ok(existsSync(path.join(data, "EBWebView", "Default")), "data WebView2 nejsou vedle programu");
    for (const profile of [process.env.APPDATA, process.env.LOCALAPPDATA]) {
      assert.equal(existsSync(path.join(profile, "cz.nethar.atavia.portable")), false, `složka v ${profile}`);
    }
  } finally {
    spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  }
});
