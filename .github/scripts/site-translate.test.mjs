import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { runInNewContext } from "node:vm";
import { LANGS, czech, dictionary, ownImages, translate, translatePage, withSwitch } from "./site-translate.mjs";

const TAG = /<\/?([a-z]+)[^>]*>/g;
const tags = (s) => [...s.matchAll(TAG)].map((m) => m[0].replace(/\s(alt|title|aria-label)="[^"]*"/g, "")).sort().join("");

test("překládá se po odstavcích, značky a kód zůstanou", () => {
  const say = (s) => ({ "Ahoj <b>světe</b>": "Hello <b>world</b>", Popis: "Caption", Menu: "Menu!" })[s] ?? s;
  assert.equal(translatePage('<p class="x">Ahoj\n  <b>světe</b></p><img alt="Popis" src="a.png" />', say), '<p class="x">Hello <b>world</b></p><img alt="Caption" src="a.png" />');
  assert.equal(translatePage('<a href="a.html">Menu</a>', say), '<a href="a.html">Menu!</a>');
  assert.equal(translatePage("<script>var Menu = 1;</script>", say), "<script>var Menu = 1;</script>");
});

for (const lang of Object.keys(LANGS)) {
  test(`${lang}: překlad má stejné značky a odkazy jako čeština`, () => {
    for (const [cs, own] of dictionary(lang)) if (!cs.startsWith("js: ")) assert.equal(tags(own), tags(cs), cs);
  });

  test(`${lang}: stejné stránky a kotvy jako česky, odkaz na druhý jazyk tam i zpět`, () => {
    const out = translate(lang);
    for (const [path, html] of czech()) {
      const own = out.get(path);
      assert.ok(own, path);
      const ids = (s) => [...s.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]).sort();
      if (path !== "ukazky.html") assert.deepEqual(ids(own), ids(html), path);
      if (!own.includes("</nav>")) continue;
      assert.match(own, new RegExp(`<html lang="${lang}">`), path);
      assert.match(own, /<a class="lang" data-lang="cs"/, path);
      assert.match(withSwitch(html, path, "cs"), new RegExp(`<a class="lang" data-lang="${lang}"`), path);
    }
  });
}

/** Hlavička WebP daných rozměrů. */
function webp(w, h) {
  const b = Buffer.alloc(30);
  b.write("RIFF", 0);
  b.write("WEBPVP8 ", 8);
  b.writeUInt16LE(w, 26);
  b.writeUInt16LE(h, 28);
  return b;
}

test("obrázek z programu je v jazyce stránky, jinak s poznámkou, že je z české verze", () => {
  const root = mkdtempSync(join(tmpdir(), "obrazky-"));
  for (const [file, data] of [["napoveda/a.webp", webp(800, 400)], ["napoveda/b.webp", webp(800, 400)], ["en/napoveda/a.webp", webp(900, 500)], ["en/sdileni.jpg", ""]]) {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), data);
  }
  const fig = (n) => `<figure class="fig"><a href="../img/napoveda/${n}.webp"><img src="../img/napoveda/${n}.webp" width="400" height="200" /></a></figure>`;
  const own = (html) => ownImages(html, "en", root);
  assert.equal(own(fig("a")), '<figure class="fig"><a href="../img/en/napoveda/a.webp"><img src="../img/en/napoveda/a.webp" width="450" height="250" /></a></figure>');
  assert.equal(own(fig("b")), fig("b").replace("</figure>", `<p class="cite">${LANGS.en.czech}</p></figure>`));
  assert.equal(own(fig("cteni-b")), fig("cteni-b"));
  assert.equal(own('<meta property="og:image" content="https://atavia.nethar.cz/img/sdileni.jpg" />'), '<meta property="og:image" content="https://atavia.nethar.cz/img/en/sdileni.jpg" />');
});

test("videa na úvodní stránce jsou v jazyce stránky", () => {
  for (const lang of Object.keys(LANGS)) {
    const found = [...translate(lang).get("index.html").matchAll(/\s(?:src|poster)="([^"]*\bvideo\/[^"]+)"/g)].map((m) => m[1]);
    assert.equal(found.length, 8);
    for (const url of found) assert.match(url, new RegExp(`^\\.\\./video/${lang}/video-[a-z]+\\.(mp4|webp)$`));
  }
});

test("odkazy na obrázky v přeložených stránkách vedou na existující soubory", () => {
  const site = new URL("../../site/", import.meta.url).pathname;
  for (const lang of Object.keys(LANGS)) {
    for (const [path, html] of translate(lang)) {
      if (!path.endsWith(".html")) continue;
      for (const [, url] of html.matchAll(/\s(?:src|href|poster)="([^"#:]*\b(?:img|video)\/[^"#]+)"/g)) assert.ok(existsSync(join(site, lang, dirname(path), url)), `${lang}/${path}: ${url}`);
    }
  }
});

/** Spustí lang.js na úvodní stránce: kam přesměruje (null = nikam). */
function visit({ here, languages, stored = null, home = true, userAgent = "" }) {
  let to = null;
  const location = { search: "", hash: "#x", replace: (u) => (to = u) };
  const links = { cs: "/", sk: "/sk/", pl: "/pl/", de: "/de/", en: "/en/" };
  const document = {
    documentElement: { lang: here },
    currentScript: { hasAttribute: () => home },
    querySelectorAll: () => Object.entries(links).map(([hreflang, p]) => ({ hreflang, href: `https://atavia.nethar.cz${p}` })),
    addEventListener() {},
  };
  runInNewContext(readFileSync(new URL("../../site/lang.js", import.meta.url), "utf8"), { document, location, URL, navigator: { languages, userAgent }, localStorage: { getItem: () => stored, setItem() {} } });
  return to;
}

test("úvodní stránka se otevře v jazyce prohlížeče, zapamatovaná volba má přednost", () => {
  assert.equal(visit({ here: "cs", languages: ["sk-SK", "cs"] }), "/sk/#x");
  assert.equal(visit({ here: "cs", languages: ["pl-PL", "en"] }), "/pl/#x");
  assert.equal(visit({ here: "cs", languages: ["de-AT", "en"] }), "/de/#x");
  assert.equal(visit({ here: "cs", languages: ["cs-CZ", "sk"] }), null);
  assert.equal(visit({ here: "cs", languages: ["en-US"] }), "/en/#x");
  assert.equal(visit({ here: "cs", languages: ["fr-FR"] }), "/en/#x");
  assert.equal(visit({ here: "cs", languages: ["fr-FR", "cs"] }), null);
  assert.equal(visit({ here: "cs", languages: [""] }), null);
  assert.equal(visit({ here: "cs", languages: ["en-US"], userAgent: "Mozilla/5.0 (compatible; Googlebot/2.1)" }), null);
  assert.equal(visit({ here: "cs", languages: ["sk"], stored: "cs" }), null);
  assert.equal(visit({ here: "cs", languages: ["cs"], stored: "sk" }), "/sk/#x");
});

test("ostatní stránky a odkaz přímo na slovenštinu nikam nepřesměrují", () => {
  assert.equal(visit({ here: "cs", languages: ["sk"], home: false }), null);
  assert.equal(visit({ here: "sk", languages: ["cs"] }), null);
});
