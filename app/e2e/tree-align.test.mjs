// Zarovnání předků: dítě je přesně pod středem spojnice rodičů (nebo pod jediným rodičem),
// boxy se nepřekrývají a každá větev má svůj pruh, pokud uživatel nezvolí co nejužší větve.
// Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, containing, driver, el, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-zarovnani-"));
const ged = path.join(dir, "zarovnani.ged");
const saved = path.join(dir, "Zarovnani.atavia");

// dítě: [otec, matka]; větev otce je hlubší a širší než větev matky
const PARENTS = {
  Petr: ["Pavel", "Hana"],
  Pavel: ["Jan", "Marie"],
  Hana: ["Karel", "Eva"],
  Jan: ["Josef", "Anna"],
  Marie: [null, "Olga"],
  Anna: ["Emil", null],
  Olga: ["Alois", "Klára"],
};
const MEN = ["Petr", "Pavel", "Jan", "Karel", "Josef", "Emil", "Alois"];
const NAMES = [...MEN, "Hana", "Marie", "Eva", "Anna", "Olga", "Klára"];
const id = (n) => `@I${NAMES.indexOf(n) + 1}@`;
const children = Object.keys(PARENTS);
const fam = (n) => `@F${children.indexOf(n) + 1}@`;

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    ...NAMES.flatMap((n) => [
      `0 ${id(n)} INDI`,
      `1 NAME ${n} /${MEN.includes(n) ? "Rodový" : "Rodová"}/`,
      `1 SEX ${MEN.includes(n) ? "M" : "F"}`,
      ...(PARENTS[n] ? [`1 FAMC ${fam(n)}`] : []),
      ...children.filter((c) => PARENTS[c].includes(n)).map((c) => `1 FAMS ${fam(c)}`),
    ]),
    ...children.flatMap((c) => {
      const [f, m] = PARENTS[c];
      return [`0 ${fam(c)} FAM`, ...(f ? [`1 HUSB ${id(f)}`] : []), ...(m ? [`1 WIFE ${id(m)}`] : []), `1 CHIL ${id(c)}`];
    }),
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('treeLook');";
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

/** Boxy na ploše podle křestního jména: poloha a rozměry. */
const boxes = () =>
  driver.executeScript(
    `
    const out = {};
    for (const g of document.querySelectorAll(".tree svg g.node")) {
      const words = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ").split(/\\s+/);
      const name = arguments[0].find((n) => words.includes(n));
      const m = g.transform.baseVal.consolidate().matrix;
      const r = g.querySelector("rect.box");
      if (name) out[name] = { x: m.e, y: m.f, w: r.width.baseVal.value, h: r.height.baseVal.value };
    }
    return out;
  `,
    NAMES,
  );

/** `axis` je osa, ve které stojí osoby jedné generace vedle sebe. */
function check(b, axis) {
  const size = axis === "x" ? "w" : "h";
  const center = (n) => b[n][axis] + b[n][size] / 2;
  for (const [child, [f, m]] of Object.entries(PARENTS)) {
    const want = f && m ? (b[f][axis] + b[f][size] + b[m][axis]) / 2 : center(f ?? m);
    assert.ok(Math.abs(center(child) - want) < 1, `${child} není pod rodiči: ${center(child)} místo ${want}`);
  }
  const all = Object.entries(b);
  for (const [i, [n, p]] of all.entries()) {
    for (const [o, q] of all.slice(0, i)) {
      const apart = p.x >= q.x + q.w || q.x >= p.x + p.w || p.y >= q.y + q.h || q.y >= p.y + p.h;
      assert.ok(apart, `boxy ${n} a ${o} se překrývají`);
    }
  }
}

/** Rozsah osoby a všech jejích předků. */
function lane(b, name, axis) {
  const size = axis === "x" ? "w" : "h";
  const own = [b[name][axis], b[name][axis] + b[name][size]];
  const up = (PARENTS[name] ?? []).filter(Boolean).map((p) => lane(b, p, axis));
  return [Math.min(own[0], ...up.map((s) => s[0])), Math.max(own[1], ...up.map((s) => s[1]))];
}

/** Větve otce a matky se nikde nepřekrývají, ani v různých generacích. */
const apart = (b, axis) =>
  Object.values(PARENTS).every(([f, m]) => !f || !m || lane(b, f, axis)[1] <= lane(b, m, axis)[0]);

const branches = async (value) => {
  const select = await el(By.css("select[data-option='branches']"));
  await driver.executeScript("arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }))", select, value);
};

test("předci: dítě přesně pod rodiči na výšku i na šířku", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Zarovnani' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(containing("Rodový Petr", "button"));
  await el(containing("Petr Rodový", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await ancestorsTree();
  await driver.executeScript(
    "const i = document.querySelector('.toolbar .gens input'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, '5'); i.dispatchEvent(new Event('input', { bubbles: true }));",
  );
  await driver.wait(async () => Object.keys(await boxes()).length === NAMES.length, 10000);
  await treeLook();
  await click(By.xpath("//button[normalize-space(.)='Na výšku']"));
  await driver.wait(async () => { const x = await boxes(); return x.Pavel.y === x.Hana.y; }, 5000, "na výšku");
  let b = await boxes();
  check(b, "x");
  assert.ok(apart(b, "x"), "každá větev má svůj pruh");

  // co nejužší větve: strom je užší, dítě dál přesně pod rodiči, volba se pamatuje
  const wide = lane(b, "Petr", "x");
  await branches("compact");
  await driver.wait(async () => !apart(await boxes(), "x"), 5000, "co nejužší");
  b = await boxes();
  check(b, "x");
  const narrow = lane(b, "Petr", "x");
  assert.ok(narrow[1] - narrow[0] < wide[1] - wide[0]);
  assert.equal(await driver.executeScript("return JSON.parse(localStorage.getItem('treeLook')).compact"), true);
  await branches("apart");
  await driver.wait(async () => apart(await boxes(), "x"), 5000, "zpět vedle sebe");
  await click(By.xpath("//button[normalize-space(.)='Na šířku']"));
  await driver.wait(async () => { const x = await boxes(); return x.Pavel.x === x.Hana.x; }, 5000, "na šířku");
  b = await boxes();
  check(b, "y");
  assert.ok(apart(b, "y"), "každá větev má svůj pruh i na šířku");
  await click(By.xpath("//button[normalize-space(.)='Na výšku']"));
});
