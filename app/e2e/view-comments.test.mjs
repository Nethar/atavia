// Moje stromy: Znovu rozmístit postaví „otec neznámý“ vedle matky (nebo nad dítě bez matky)
// a ostatní komentáře posune s osobou, ke které patří. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-view-comments-"));
const ged = path.join(dir, "komentare.ged");
const saved = path.join(dir, "Komentare.atavia");

// Jana (3) je dcera Karla (1) a Evy (2), její syn Tomáš (4) má neznámého otce; Olga (5) nemá zapsané rodiče
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Karel Maxmilián Bartoloměj /Smyšlený/", "1 SEX M", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Eva /Vymyšlená/", "1 SEX F", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Jana /Smyšlená/", "1 SEX F", "1 FAMC @F1@", "1 FAMS @F2@",
    "0 @I4@ INDI", "1 NAME Tomáš /Smyšlený/", "1 SEX M", "1 FAMC @F2@",
    "0 @I5@ INDI", "1 NAME Olga /Jiná/", "1 SEX F",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@",
    "0 @F2@ FAM", "1 WIFE @I3@", "1 CHIL @I4@",
    "0 TRLR",
  ].join("\n") + "\n",
);

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const call = async (cmd, args = {}) => {
  const r = await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ v }), (e) => done({ e: String(e?.message ?? e) }));",
    cmd,
    args,
  );
  assert.equal(r.e, undefined, `${cmd}: ${r.e}`);
  return r.v;
};
const stored = async () => (await call("get_view", { id: (await call("list_views"))[0].id })).data;

/** Boxy (podle křestního jména) a komentáře (podle textu) tak, jak jsou na ploše, v jejích souřadnicích. */
const drawn = () =>
  driver.executeScript(`
    const rect = (g, r) => { const m = g.transform.baseVal.consolidate()?.matrix; return { x: m?.e ?? 0, y: m?.f ?? 0, w: +r.getAttribute("width"), h: +r.getAttribute("height") }; };
    const out = {};
    for (const g of document.querySelectorAll(".views g.node")) {
      const name = g.textContent;
      const first = ["Karel", "Eva", "Jana", "Tomáš", "Olga"].find((n) => name.includes(n));
      if (first) out[first] = rect(g, g.querySelector("rect.box"));
    }
    return out;
  `);

test("Znovu rozmístit: neznámý otec stojí vedle matky a komentáře jdou s osobami", async () => {
  await call("gedcom_import", { path: ged, options: {}, saveTo: saved });
  // osoby v rozházeném stromu, komentáře daleko od nich
  const people = (await call("view_graph", { ids: [1, 2, 3, 4, 5] })).people;
  const found = Object.fromEntries(people.map((p) => [p.name.match(/Karel|Eva|Jana|Tomáš|Olga/)[0], p.id]));
  const box = (name, x, y) => ({ key: `b-${name}`, person: found[name], x, y });
  const comment = (key, text, x, y) => ({ key, text, x, y });
  const line = (from, to) => ({ key: `l-${from}`, from, to, shape: "straight" });
  await call("set_father_unknown", { person: found.Tomáš, unknown: true });
  await call("set_father_unknown", { person: found.Olga, unknown: true });
  await call("save_view", {
    id: null,
    name: "Rozházený",
    data: {
      version: 1,
      boxes: [box("Karel", 900, 40), box("Eva", 300, 500), box("Jana", 1400, 700), box("Tomáš", 100, 100), box("Olga", 1900, 300)],
      comments: [
        comment("otec1", "otec neznámý", -600, 1500),
        comment("otec2", "otec neznámý", 2600, 1500),
        comment("spojeny", "křtěna doma", 1400, 800),
        comment("volny", "bez čáry", 310, 580),
      ],
      lines: [line("otec1", "b-Jana"), line("otec2", "b-Olga"), line("spojeny", "b-Jana")],
      options: { lines: "square", box: { auto: true } },
    },
  });
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Komentare' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(containing("Smyšlený Tomáš", "button"), 20000);
  await click(By.css("[data-view=tree]"));
  await settled();
  await click(By.css("button.my-trees"));
  await click(By.xpath('//button[@role="menuitem"][contains(., "Rozházený")]'));
  await el(byText("+ Komentář…", "button"));
  await driver.wait(async () => (await driver.findElements(By.css(".views g.node"))).length === 5, 10000);
  await settled();

  const from = await drawn();
  await click(byText("Znovu rozmístit", "button"));
  await driver.wait(async () => (await stored()).comments.find((c) => c.key === "otec1").y !== 1500, 5000);
  await settled();
  const to = await drawn();
  const notes = Object.fromEntries((await stored()).comments.map((c) => [c.key, c]));
  const info = JSON.stringify({ from, to, notes });
  const middle = (r) => r.x + r.w / 2;

  // otec Tomáše: ve výšce Jany, hned vlevo od ní; Jana zůstala pod svými rodiči a Tomáš pod ní
  assert.ok(notes.otec1.y > to.Jana.y && notes.otec1.y < to.Jana.y + to.Jana.h, info);
  assert.ok(notes.otec1.x < to.Jana.x && to.Jana.x - notes.otec1.x < 400, info);
  assert.ok(Math.abs(middle(to.Tomáš) - middle(to.Jana)) < 0.1, info);
  // rodiče mají různě široké boxy, a přece Jana stojí přesně pod středem mezery mezi nimi
  assert.ok(Math.abs(to.Karel.w - to.Eva.w) > 20, info);
  const [l, p] = [to.Karel, to.Eva].sort((a, b) => a.x - b.x);
  assert.ok(Math.abs((l.x + l.w + p.x) / 2 - middle(to.Jana)) < 0.1, info);
  // otec Olgy: nad ní
  assert.ok(notes.otec2.y < to.Olga.y && to.Olga.y - notes.otec2.y < 200, info);
  assert.ok(Math.abs(notes.otec2.x - to.Olga.x) < 200, info);
  // komentář s čárou i bez ní se posunul s osobou (nejvýš o kousek vedle, aby nic nezakryl)
  const kept = (n, x, y, name) =>
    Math.hypot(n.x - to[name].x - (x - from[name].x), n.y - to[name].y - (y - from[name].y)) < 120;
  assert.ok(kept(notes.spojeny, 1400, 800, "Jana"), info);
  assert.ok(kept(notes.volny, 310, 580, "Eva"), info);

  // znovu totéž: nic se neposouvá
  await click(byText("Znovu rozmístit", "button"));
  await settled();
  const again = await stored();
  assert.deepEqual(await drawn(), to);
  assert.deepEqual(Object.fromEntries(again.comments.map((c) => [c.key, c])), notes);

  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
  assert.equal(await call("close_tree"), null);
});
