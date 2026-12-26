import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { anchors, build, imageSet, load, plain, problems, redirectScript, targets } from "./help-build.mjs";

const src = load();
const out = build(src);

/** Kam prohlížeč dojde z napoveda.html#hash (null = zůstane na úvodní stránce). */
function open(hash, map = targets(src)) {
  let to = null;
  const location = { hash, replace: (u) => (to = u) };
  runInNewContext(redirectScript(map), { location, window: { addEventListener() {} } });
  return to;
}
const has = (html, id) => html.includes(` id="${id}"`);

test("zdroje nápovědy jsou v pořádku", () => {
  assert.deepEqual(problems(src, imageSet()), []);
});

test("každá stará kotva otevře stránku, na které je", () => {
  assert.ok(src.old.platne.length + Object.keys(src.old.zrusene).length >= 65);
  for (const [id, to] of Object.entries(src.old.zrusene)) if (to) assert.equal(open(`#${id}`), open(`#${to}`), id);
  for (const id of src.old.platne) {
    const to = open(`#${id}`);
    assert.ok(to, id);
    const [path, hash] = to.split("#");
    assert.ok(out.has(path), `${id} → ${to}`);
    if (hash) assert.ok(has(out.get(path), hash), `${id} → ${to}`);
    assert.ok(has(out.get("napoveda.html"), id), `${id} chybí na úvodní stránce (bez JavaScriptu)`);
  }
});

test("program otevírá jen existující kapitoly", () => {
  const dir = new URL("../../app/src/lib/features/help/", import.meta.url);
  const texts = readFileSync(new URL("texts.ts", dir), "utf8");
  const list = texts.slice(texts.indexOf("helpAnchors"));
  const ids = [...list.matchAll(/\["[^"]+",\s*"([a-z0-9-]+)"\]/g)].map((m) => m[1]);
  ids.push(...[...readFileSync(new URL("help.ts", dir), "utf8").matchAll(/return "([a-z0-9-]+)"/g)].map((m) => m[1]));
  assert.ok(ids.length > 40);
  for (const id of ids) assert.ok(open(`#${id}`), id);
});

test("odkazy z ostatních stránek webu vedou na existující kapitoly", () => {
  for (const f of ["index", "funkce", "ukazky", "ancestry1", "stazeni", "zmeny"]) {
    const html = readFileSync(new URL(`../../site/${f}.html`, import.meta.url), "utf8");
    for (const [, id] of html.matchAll(/napoveda\.html#([^"]+)"/g)) assert.ok(open(`#${id}`), `${f}.html → ${id}`);
  }
});

test("překlepy z e-mailů, zrušené a neznámé kotvy", () => {
  assert.equal(open("#podpis."), "napoveda/podpis.html");
  assert.equal(open("#podpis)."), "napoveda/podpis.html");
  assert.equal(open("#Podpis%20"), "napoveda/podpis.html");
  assert.equal(open(""), null);
  assert.equal(open("#vyvoj"), null);
  assert.equal(open("#neznama"), null);
  assert.equal(open("#constructor"), null);
  assert.equal(open("#%E0"), null);
});

test("odkazy uvnitř sestavených stránek mají cíl", () => {
  for (const [path, html] of out) {
    if (!path.endsWith(".html") || path === "napoveda/index.html") continue;
    const ids = [...html.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]);
    assert.equal(ids.length, new Set(ids).size, `${path}: dvojí id`);
    for (const [, href] of html.matchAll(/\shref="([^"]+)"/g)) {
      if (/^(https?:|mailto:|(\.\.\/)?(img|style|favicon|icons|apple)|\.\/|\.\.\/$)/.test(href)) continue;
      const [file, hash] = href.split("#");
      const target = file === "" ? path : new URL(file, `http://x/${path}`).pathname.slice(1);
      if (/^(funkce|ukazky|ancestry1|stazeni|zmeny)\.html$/.test(target)) continue;
      assert.ok(out.has(target), `${path} → ${href}`);
      if (hash) assert.ok(has(out.get(target), hash), `${path} → ${href}`);
    }
  }
});

test("dvojí kotva a prostý text", () => {
  assert.throws(() => anchors([{ slug: "a", body: '<p id="b">' }, { slug: "b", body: "" }]));
  assert.equal(plain('<p>Klikněte na <strong>Zpět</strong>.&nbsp;Hotovo</p>'), "Klikněte na Zpět. Hotovo");
});

test("ukázky v návodech mají video i úvodní obrázek", () => {
  const html = out.get("napoveda/navod-matriky.html");
  assert.match(html, /<video[^>]* poster="\.\.\/img\/napoveda\/navod-prehled\.webp" src="\.\.\/img\/napoveda\/navod-prehled\.mp4"/);
  assert.match(out.get("napoveda/vse.html"), /poster="\.\.\/img\/napoveda\/navod-prehled\.webp"/);
  const images = imageSet();
  images.delete("navod-prehled.webp");
  assert.deepEqual(problems(src, images), ["navod-matriky.html: chybí obrázek navod-prehled.webp."]);
});
