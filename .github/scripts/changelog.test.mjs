// node --test .github/scripts/changelog.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { mkdirSync, mkdtempSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { changeFiles, czechDate, notes, pendingItems, release, released } from "./changelog.mjs";

const page = (items) => `<main>
    <section class="changes" id="dalsi" hidden>
      <h2>Připravuje se</h2>
      <ul class="tips">
${items.map((i) => `        <li>${i}</li>`).join("\n")}
      </ul>
    </section>

    <section class="changes" id="v2.0.1">
      <h2>2.0.1</h2>
    </section>
  </main>`;

test("datum česky podle Prahy", () => {
  assert.equal(czechDate(new Date("2026-12-18T22:30:00Z")), "18. prosince 2026");
  assert.equal(czechDate(new Date("2026-12-31T23:30:00Z")), "1. ledna 2027");
});

test("vydání přesune jen řádky ze sestaveného stavu", () => {
  const built = page(["A"]);
  const now = page(["A", "B – přidáno po sestavení"]);
  const out = release(now, "2.0.2", pendingItems(built), new Date("2026-12-18T12:00:00Z"));
  assert.deepEqual(pendingItems(out), ["<li>B – přidáno po sestavení</li>"]);
  assert.match(out, /<section class="changes" id="v2\.0\.2">\s*<h2>2\.0\.2 <span class="date">18\. prosince 2026<\/span><\/h2>\s*<ul class="tips">\s*<li>A<\/li>/);
  // nová verze je nad dosavadní nejnovější
  assert.ok(out.indexOf('id="v2.0.2"') < out.indexOf('id="v2.0.1"'));
  // opakovaný běh nic nezmění
  assert.equal(release(out, "2.0.2", ["<li>B – přidáno po sestavení</li>"], new Date()), out);
});

test("bez novinek se nic nemění", () => {
  const html = page([]);
  assert.equal(release(html, "2.0.2", pendingItems(html), new Date()), html);
});

test("site/zmeny.html má oddíl pro další verzi", () => {
  const html = readFileSync(new URL("../../site/zmeny.html", import.meta.url), "utf8");
  assert.ok(Array.isArray(pendingItems(html)));
});

test("poznámky k vydání jen z řádků Připravuje se, bez značek", () => {
  const items = pendingItems(page(["Mapa má <b>posuvník</b> roku.", "Žijící osoba &amp; úmrtí."]));
  assert.deepEqual(notes(items), ["- Mapa má posuvník roku.", "- Žijící osoba & úmrtí."]);
  assert.deepEqual(notes([]), []);
});

const script = fileURLToPath(new URL("./changelog.mjs", import.meta.url));

/** Kořen repozitáře se site/zmeny.html a soubory changes/. */
function repo(items, files) {
  const dir = mkdtempSync(join(tmpdir(), "zmeny-"));
  mkdirSync(join(dir, "site"));
  mkdirSync(join(dir, "changes"));
  writeFileSync(join(dir, "site/zmeny.html"), page(items));
  writeFileSync(join(dir, "changes/README.md"), "návod");
  for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, "changes", name), text);
  return dir;
}

test("soubory changes/ podle čísla PR, prázdné řádky a HTML znaky", () => {
  const dir = repo([], { "150.txt": "Druhá\n\n", "99.txt": "První <b> & spol.\r\nDalší věta\n" });
  assert.deepEqual(changeFiles(join(dir, "changes")), [
    { name: "99.txt", items: ["<li class=\"vylepseni\">První &lt;b&gt; &amp; spol.</li>", "<li class=\"vylepseni\">Další věta</li>"] },
    { name: "150.txt", items: ["<li class=\"vylepseni\">Druhá</li>"] },
  ]);
  assert.deepEqual(changeFiles(join(dir, "neni")), []);
});

test("vydání ze souborů changes/: zmeny.html, poznámky, smazání jen sestavených souborů", () => {
  const built = repo(["Starý způsob"], { "150.txt": "Nová věta" });
  const main = repo(["Starý způsob", "Přidáno po sestavení"], { "150.txt": "Nová věta", "151.txt": "Ještě čeká" });
  const out = execFileSync("node", [script, "notes", built], { encoding: "utf8" });
  assert.equal(out, "- Starý způsob\n- Nová věta\n");
  execFileSync("node", [script, "release", "2.0.2", built, main]);
  const html = readFileSync(join(main, "site/zmeny.html"), "utf8");
  assert.match(html, /id="v2\.0\.2">[\s\S]*<li>Starý způsob<\/li>\s*<li class="vylepseni">Nová věta<\/li>/);
  assert.deepEqual(pendingItems(html), ["<li>Přidáno po sestavení</li>"]);
  assert.ok(!existsSync(join(main, "changes/150.txt")));
  assert.ok(existsSync(join(main, "changes/151.txt")));
  assert.ok(existsSync(join(main, "changes/README.md")));
  // opakovaný běh nic nepřidá
  execFileSync("node", [script, "release", "2.0.2", built, main]);
  assert.equal(readFileSync(join(main, "site/zmeny.html"), "utf8"), html);
});

test("bez novinek poznámky „drobné opravy“", () => {
  const dir = repo([], {});
  assert.equal(execFileSync("node", [script, "notes", dir], { encoding: "utf8" }), "- drobné opravy a vylepšení\n");
});

test("hlídání vydaných verzí: změna v Připravuje se projde, ve vydané verzi ne", () => {
  const base = page(["A"]);
  assert.equal(released(page(["A", "B"])), released(base));
  assert.notEqual(released(base.replace("<h2>2.0.1</h2>", "<h2>2.0.1</h2><li>B</li>")), released(base));
  // jen jiné odsazení nevadí
  assert.equal(released(base.replace("\n    <section", "\n  <section")), released(base));
});

test("druh změny podle předpony řádku", async () => {
  const { kategorie } = await import("./changelog.mjs");
  assert.deepEqual(kategorie("Oprava: Něco"), ["oprava", "Něco"]);
  assert.deepEqual(kategorie("Opraveno: Něco"), ["oprava", "Něco"]);
  assert.deepEqual(kategorie("Nová funkce: Něco"), ["nova", "Něco"]);
  assert.deepEqual(kategorie("Vylepšení: Něco"), ["vylepseni", "Něco"]);
  assert.deepEqual(kategorie("Něco"), ["vylepseni", "Něco"]);
});

test("řádek, který je už ve vydané verzi, se nevydá podruhé", () => {
  const html = page(["Čeká"]).replace("<h2>2.0.1</h2>", '<h2>2.0.1</h2><ul class="tips"><li class="nova">Už vydáno</li></ul>');
  const out = release(html, "2.0.2", [], new Date("2026-12-18T12:00:00Z"), ['<li class="vylepseni">Už vydáno</li>', '<li class="oprava">Nové</li>']);
  assert.equal((out.match(/Už vydáno/g) ?? []).length, 1);
  assert.match(out, /id="v2\.0\.2">[\s\S]*Nové/);
  // jen duplicity: žádná nová verze
  assert.equal(release(html, "2.0.3", [], new Date(), ['<li class="oprava">Už vydáno</li>']), html);
});
