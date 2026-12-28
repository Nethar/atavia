// Lišta v okně (Windows, Linux) a systémová lišta na Macu se staví ze stejných dat.
// Test projde všechny nabídky lišty v okně a porovná je s tím, co by ukázala systémová
// lišta: stejné položky, stejné texty (i doplněk jako složka u naposledy otevřených)
// a stejně povolené. Syntetická data.
import { test } from "node:test";
import { assert, driver, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

/** Položky lišty v okně: cesta podnabídek pod horní nabídkou a text jako plainText(). */
const READ_WINDOW_MENUS = `
  const text = (b) => {
    const lbl = b.querySelector('.label');
    const main = [...lbl.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent).join('').trim();
    const detail = lbl.querySelector('.detail')?.textContent.trim();
    const badge = b.querySelector('.count-badge')?.textContent.trim();
    let t = detail ? main + ' — ' + detail : main;
    return badge ? t + ' (' + badge + ')' : t;
  };
  const out = [];
  const tops = [...document.querySelectorAll("[role='menubar'] button.top")];
  for (const top of tops) {
    top.click();
    await new Promise((r) => setTimeout(r, 50));
    const items = [...document.querySelectorAll('.drop > button[role=menuitem], .drop > .heading')];
    for (const b of items) {
      // nadpis skupiny je v systémové liště zašedlá položka
      if (b.classList.contains('heading')) {
        out.push({ path: b.textContent.trim(), enabled: false });
        continue;
      }
      if (!b.classList.contains('has-sub')) {
        out.push({ path: text(b), enabled: !b.disabled });
        continue;
      }
      // podnabídka se otevře i u zašedlé položky jen kvůli čtení
      const was = b.disabled;
      b.disabled = false;
      b.click();
      await new Promise((r) => setTimeout(r, 50));
      b.disabled = was;
      for (const s of document.querySelectorAll('.sub > button[role=menuitem]'))
        out.push({ path: text(b) + ' › ' + text(s), enabled: !s.disabled });
    }
    top.click();
    await new Promise((r) => setTimeout(r, 50));
  }
  return out;
`;

async function compare(when) {
  const windowMenus = await driver.executeAsyncScript(
    `const done = arguments[arguments.length - 1]; (async () => { ${READ_WINDOW_MENUS} })().then(done, (e) => done(String(e)));`,
  );
  const nativeMenus = await driver.executeScript("return window.__ataviaNativeMenu()");
  assert.ok(Array.isArray(windowMenus) && windowMenus.length > 10, `${when}: lišta v okně ${JSON.stringify(windowMenus)}`);
  const key = (i) => i.path;
  // Zpět a Znovu jsou na Macu vždy povolené (⌘Z v textovém poli vrací psaní);
  // Soubor › Ukončit je na Macu v nabídce programu jako „Ukončit Atavia 2“
  const alwaysOn = new Set(["Zpět", "Znovu"]);
  const renamed = { "Ukončit Atavia 2": "Ukončit" };
  const nativeOnly = new Set();
  const win = windowMenus.map((i) => `${key(i)}${alwaysOn.has(i.path) ? "" : i.enabled ? "" : " [zašedlé]"}`).sort();
  const nat = nativeMenus
    .filter((i) => !nativeOnly.has(i.path))
    .map((i) => ({ ...i, path: renamed[i.path] ?? i.path }))
    .map((i) => `${key(i)}${alwaysOn.has(i.path) ? "" : i.enabled ? "" : " [zašedlé]"}`)
    .sort();
  assert.deepEqual(nat, win, `${when}: systémová lišta na Macu se liší od lišty v okně`);
}

test("lišta v okně a systémová lišta na Macu mají stejné položky", async () => {
  // dva naposledy otevřené soubory stejného jména: u názvu se ukáže složka
  await driver.executeScript(
    `localStorage.setItem("recentFiles", JSON.stringify([
      { path: "/tmp/prvni/Rod.atavia", name: "Rod" },
      { path: "/tmp/druhy/Rod.atavia", name: "Rod" },
    ]));
     localStorage.setItem("openLastOnStart", "false");`,
  );
  await driver.navigate().refresh();
  await driver.wait(() => driver.executeScript("return !!window.__ataviaNativeMenu && !!document.querySelector('[role=menubar]')"), 20000);
  await compare("bez rodokmenu");
  const recent = (await driver.executeScript("return window.__ataviaNativeMenu()")).filter((i) => i.path.includes("Rod"));
  assert.ok(recent.some((i) => i.path.includes(" — ")), `u naposledy otevřených chybí složka: ${JSON.stringify(recent)}`);
  await newTreeWithPerson();
  await compare("s rodokmenem");
  const paths = (await driver.executeScript("return window.__ataviaNativeMenu()")).map((i) => i.path);
  const order = ["Uložení a záloha", "Záloha do složky…", "Co doplnit", "Co je doložené", "Co opravit", "Možné duplicity…", "Na papír a do PDF", "Životopis osoby…", "Pro příbuzné a na web", "Video a obrázky…", "Pro jiné programy", "GEDCOM…"];
  const at = order.map((o) => paths.indexOf(o));
  assert.ok(at.every((n, i) => n >= 0 && (!i || n > at[i - 1])), paths.join(", "));
});

test("Ukončit (⌘Q na Macu) smí zavřít okno", async () => {
  // Položka Ukončit v systémové liště zavírá okno přes getCurrentWindow().close(); bez
  // oprávnění core:window:allow-close to tiše selhalo a ⌘Q nic neudělalo.
  // Okno se zavře hned, takže odpověď skriptu musí odejít dřív; zavření se pak pozná
  // podle toho, že okno přestane odpovídat (bez oprávnění by zůstalo otevřené).
  const result = await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "const inv = window.__TAURI_INTERNALS__.invoke;" +
      "inv('close_tree').then(() => { done('ok'); setTimeout(() => inv('plugin:window|close', { label: 'main' }).catch((e) => document.title = 'chyba: ' + e), 200); }, (e) => done(String(e)));",
  );
  assert.equal(result, "ok");
  const closed = await driver
    .wait(() => driver.getTitle().then((t) => (t.startsWith("chyba") ? t : false), () => true), 10000)
    // po zavření okna skončí i relace WebDriveru (na Windows chybou čekání samotného)
    .catch((e) => (e.name === "TimeoutError" ? "okno zůstalo otevřené" : true));
  assert.equal(closed, true);
});
