// Sestavení nápovědy na webu ze zdrojů ve složce napoveda/:
//   obsah.json          skupiny, pořadí a názvy stránek, časté úkoly na úvodní stránce;
//                       „slova“ = běžné výrazy, které na stránce nejsou, ale lidé je hledají
//   <stránka>.html      jen text stránky; odkaz na jinou kapitolu je prosté #kotva,
//                       obrázky img/napoveda/…, podstránky webu stazeni.html …
//   stare-odkazy.json   kotvy, které musejí fungovat napořád (starší verze programu, e-maily)
//
// Vznikne site/napoveda.html (úvodní stránka s hledáním), site/napoveda/<stránka>.html,
// site/napoveda/vse.html (vše na jedné stránce pro tisk) a site/napoveda/hledani.js.
// Tyto soubory se necommitují, sestavuje je workflow Web před nasazením.
//
// Adresa napoveda.html#kotva je stálá: podle kotvy hned otevře správnou stránku. Používá ji program
// (F1), web i odkazy v e-mailech, takže stránky jde kdykoli přeskupit a odkazy platí dál.
//
// Použití: node .github/scripts/help-build.mjs [cílová složka webu]      (výchozí site)
//          node .github/scripts/help-build.mjs ids                       vypíše kotvy, po řádcích
//          node .github/scripts/help-build.mjs keeps <soubor s kotvami>  selže, když některá zmizela
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const IDS = /\sid="([^"]+)"/g;
const ENTITIES = { nbsp: " ", amp: "&", lt: "<", gt: ">", quot: '"', shy: "" };

const escape = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
/** Prostý text z HTML. */
export const plain = (html) =>
  html.replace(/<[^>]+>/g, " ").replace(/&(\w+);/g, (m, e) => ENTITIES[e] ?? m).replace(/\s+/g, " ").replace(/ ([.,;:)])/g, "$1").trim();

/** Načte zdroje. */
export function load(dir = join(ROOT, "napoveda")) {
  const toc = JSON.parse(readFileSync(join(dir, "obsah.json"), "utf8"));
  const old = JSON.parse(readFileSync(join(dir, "stare-odkazy.json"), "utf8"));
  const pages = toc.skupiny.flatMap((g) =>
    g.stranky.map((p) => ({ slug: p.soubor, title: p.nazev, words: p.slova ?? "", group: g.nazev, body: readFileSync(join(dir, `${p.soubor}.html`), "utf8") })),
  );
  const files = readdirSync(dir).filter((f) => f.endsWith(".html")).map((f) => f.slice(0, -5));
  return { toc, old, pages, files };
}

/** Kotva → stránka, na které je. Název souboru stránky je sám také kotva. */
export function anchors(pages) {
  const map = new Map();
  for (const p of pages) {
    for (const id of [p.slug, ...[...p.body.matchAll(IDS)].map((m) => m[1])]) {
      if (map.has(id)) throw new Error(`Kotva „${id}“ je v nápovědě dvakrát (${map.get(id)}, ${p.slug}).`);
      map.set(id, p.slug);
    }
  }
  return map;
}

/** Chyby ve zdrojích (prázdné pole = v pořádku). */
export function problems({ toc, old, pages, files }, images) {
  const out = [];
  const map = anchors(pages);
  const listed = new Set(pages.map((p) => p.slug));
  for (const f of files) if (!listed.has(f)) out.push(`Stránka ${f}.html není v obsah.json.`);
  for (const id of old.platne) if (!map.has(id)) out.push(`Zmizela kotva „${id}“, na kterou vedou starší odkazy.`);
  for (const [id, to] of Object.entries(old.zrusene)) {
    if (map.has(id)) out.push(`Kotva „${id}“ je zrušená, ale v nápovědě je.`);
    if (to && !map.has(to)) out.push(`Náhrada „${to}“ za zrušenou kotvu „${id}“ neexistuje.`);
  }
  for (const t of toc.ukoly) if (!map.has(t.odkaz)) out.push(`Úkol „${t.text}“ vede na neznámou kotvu „${t.odkaz}“.`);
  for (const p of pages) {
    for (const [, id] of p.body.matchAll(/href="#([^"]+)"/g)) if (!map.has(id)) out.push(`${p.slug}.html: odkaz na neznámou kotvu „${id}“.`);
    if (/href="napoveda/.test(p.body)) out.push(`${p.slug}.html: na jinou kapitolu odkazujte jen kotvou (#kotva).`);
    if (/<h1|<h3 id/.test(p.body)) out.push(`${p.slug}.html: nadpisy na stránce jsou h2 (název stránky doplní obsah.json).`);
    for (const [, img] of p.body.matchAll(/(?:src|href|poster)="img\/napoveda\/([^"]+)"/g)) if (images && !images.has(img)) out.push(`${p.slug}.html: chybí obrázek ${img}.`);
  }
  return out;
}

/** Kam vede napoveda.html#kotva: adresa vůči napoveda.html, nebo "" (úvodní stránka). */
export function targets({ pages, old }) {
  const map = anchors(pages);
  const url = (id) => (map.get(id) === id ? `napoveda/${id}.html` : `napoveda/${map.get(id)}.html#${id}`);
  const out = Object.fromEntries([...map.keys()].map((id) => [id, url(id)]));
  for (const [id, to] of Object.entries(old.zrusene)) out[id] = to ? url(to) : "";
  return out;
}

/** Skript v hlavičce napoveda.html. Je přímo ve stránce, aby odkazy fungovaly hned a bez dalšího souboru.
 *  Snese i tečku nebo závorku, kterou k odkazu omylem přibral e-mailový program. */
export const redirectScript = (map) => `(function () {
      var pages = ${JSON.stringify(map).replace(/</g, "\\u003c")};
      function go() {
        var id = location.hash.slice(1);
        try { id = decodeURIComponent(id); } catch (e) { /* neplatný zápis se nechá, jak je */ }
        id = id.toLowerCase().replace(/[^a-z0-9-].*$/, "");
        if (Object.prototype.hasOwnProperty.call(pages, id) && pages[id]) location.replace(pages[id]);
      }
      go();
      window.addEventListener("hashchange", go);
    })();`;

/** Upraví odkazy z textu stránky pro umístění ve složce napoveda/. */
function relink(html, map, slug) {
  return html
    .replace(/href="#([^"]+)"/g, (m, id) => (map.get(id) === slug ? (id === slug ? `href="${slug}.html"` : m) : `href="${map.get(id)}.html${map.get(id) === id ? "" : `#${id}`}"`))
    .replace(/(src|href|poster)="(img\/|[a-z0-9]+\.html)/g, (m, a, u) => (u.endsWith(".html") && map.has(u.slice(0, -5)) ? m : `${a}="../${u}`));
}

const description = (p) => {
  const text = plain(/<p[^>]*>([\s\S]*?)<\/p>/.exec(p.body)?.[1] ?? p.title);
  return text.length > 155 ? `${text.slice(0, text.lastIndexOf(" ", 155))}…` : text;
};

function layout({ up, title, desc, head = "", main, robots = "" }) {
  return `<!doctype html>
<html lang="cs">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>${escape(title)} – Atavia 2 (dříve Ancestry)</title>
  <meta name="description" content="${escape(desc)}" />${robots}${head}
  <meta property="og:type" content="website" />
  <meta property="og:site_name" content="Atavia 2" />
  <meta property="og:title" content="${escape(title)} – Atavia 2" />
  <meta property="og:description" content="${escape(desc)}" />
  <meta property="og:image" content="https://atavia.nethar.cz/img/sdileni.jpg" />
  <meta name="twitter:card" content="summary_large_image" />
  <link rel="stylesheet" href="${up}style.css?v=16" />
  <link rel="icon" href="${up}favicon.ico?v=2" sizes="32x32" />
  <link rel="icon" href="${up}favicon.svg?v=2" type="image/svg+xml" />
  <link rel="apple-touch-icon" href="${up}apple-touch-icon.png?v=2" />
</head>
<body>
  <header class="top">
    <div class="wrap">
      <a class="brand" href="${up || "./"}"><img src="${up}logo.svg" alt="" width="30" height="30" /> Atavia 2 <small class="formerly">(dříve Ancestry)</small></a>
      <nav>
        <a href="${up}funkce.html">Funkce</a>
        <a href="${up}ukazky.html">Ukázky</a>
        <a href="${up}ancestry1.html">Pro uživatele Ancestry 1</a>
        <a class="on" href="${up}napoveda.html">Nápověda</a>
        <a class="button" href="${up}stazeni.html"><svg class="icon" aria-hidden="true"><use href="${up}icons.svg#download"/></svg> Stáhnout</a>
      </nav>
    </div>
  </header>

${main}

  <footer>
    <div class="wrap">
      <div>© Martin „Nethar“ Doležal · program je šířen pod licencí GPL-3.0 · <a href="${up}zmeny.html">Seznam změn</a></div>
      <div class="contact"><svg class="icon" aria-hidden="true"><use href="${up}icons.svg#mail"/></svg> <span class="mail" data-u="aivata" data-d="zc.rahten">atavia [zavináč] nethar [tečka] cz</span></div>
    </div>
  </footer>

  <script src="${up}downloads.js?v=4"></script>
  <script src="${up}napoveda.js?v=5"></script>
</body>
</html>
`;
}

const finder = (up, placeholder) =>
  `<div class="find" data-pages="${up ? "" : "napoveda/"}"><input type="search" placeholder="${placeholder}" aria-label="Hledat v nápovědě" autocomplete="off" /><div class="hits" hidden></div></div>`;

function page(src, map, index) {
  const { toc, pages } = src;
  const p = pages[index];
  const side = toc.skupiny
    .map((g) => {
      const open = g.nazev === p.group ? " open" : "";
      const links = g.stranky.map((s) => `<a${s.soubor === p.slug ? ' class="on" aria-current="page"' : ""} href="${s.soubor}.html">${escape(s.nazev)}</a>`);
      return `        <details${open}><summary>${escape(g.nazev)}</summary>\n          ${links.join("\n          ")}\n        </details>`;
    })
    .join("\n");
  const heads = [...p.body.matchAll(/<h2 id="([^"]+)">([\s\S]*?)<\/h2>/g)];
  const here = heads.length > 1 ? `\n      <nav class="here" aria-label="Na této stránce"><strong>Na této stránce</strong>\n        ${heads.map((h) => `<a href="#${h[1]}">${h[2].trim()}</a>`).join("\n        ")}\n      </nav>` : "";
  const step = (q, cls, label) => (q ? `<a class="${cls}" href="${q.slug}.html"><small>${label}</small>${escape(q.title)}</a>` : "");
  const main = `  <main class="wrap help">
    <aside aria-label="Obsah nápovědy">
      ${finder("../", "Hledat v nápovědě")}
      <button class="toc-button" type="button" aria-expanded="false">Obsah nápovědy ▾</button>
      <div class="toc">
${side}
      </div>
    </aside>
    <article>
      <p class="crumb"><a href="../napoveda.html">Nápověda</a> › ${escape(p.group)}</p>
      <h1>${escape(p.title)}</h1>${here}
${relink(p.body, map, p.slug)}
      <nav class="steps-nav" aria-label="Další stránky">${step(pages[index - 1], "prev", "Předchozí")}${step(pages[index + 1], "next", "Další")}</nav>
    </article>
  </main>`;
  return layout({ up: "../", title: `${p.title} – Nápověda`, desc: description(p), main });
}

function home(src, map) {
  const { toc, pages } = src;
  const body = new Map(pages.map((p) => [p.slug, p.body]));
  const link = (id) => (map.get(id) === id ? `napoveda/${id}.html` : `napoveda/${map.get(id)}.html#${id}`);
  // Kotvy jsou i tady u odkazu na svou stránku: i bez JavaScriptu starý odkaz ukáže správné místo.
  const row = (s) =>
    `<a id="${s.soubor}" href="napoveda/${s.soubor}.html">${[...body.get(s.soubor).matchAll(IDS)].map((m) => `<span id="${m[1]}"></span>`).join("")}${escape(s.nazev)}</a>`;
  const main = `  <main class="wrap help-home">
    <h1>S čím potřebujete pomoct?</h1>
    ${finder("", "Hledat, třeba „výřez z matriky“")}
    <p class="lead">V programu otevře nápovědu ke zrovna otevřenému oknu klávesa <kbd>F1</kbd>.</p>
    <h2>Časté úkoly</h2>
    <div class="tasks">
      ${toc.ukoly.map((t) => `<a href="${link(t.odkaz)}">${escape(t.text)}</a>`).join("\n      ")}
    </div>
    <h2>Všechny kapitoly</h2>
    <div class="chapters">
${toc.skupiny.map((g) => `      <section><h3>${escape(g.nazev)}</h3>\n        ${g.stranky.map(row).join("\n        ")}\n      </section>`).join("\n")}
    </div>
    <p class="muted">Chcete si nápovědu vytisknout? <a href="napoveda/vse.html">Celá nápověda na jedné stránce</a></p>
  </main>`;
  return layout({
    up: "",
    title: "Nápověda",
    desc: "Nápověda k programu Atavia 2 s obrázky: karta osoby, příbuzní, prameny a matriky, stromy, tisk, hledání, export, zálohy a nastavení.",
    head: `\n  <script>\n    ${redirectScript(targets(src))}\n  </script>`,
    main,
  });
}

/** Celá nápověda na jedné stránce: nadpisy o úroveň níž, odkazy zůstávají v rámci stránky. */
function whole({ toc, pages }) {
  const down = (p) =>
    p.body
      .replace(/<(\/?)h2/g, "<$1h4")
      .replace(/<details>/g, "<details open>")
      .replace(/(src|href|poster)="(img\/|[a-z0-9]+\.html)/g, '$1="../$2')
      .replace(/ loading="lazy"/g, "");
  const main = `  <main class="wrap narrow help-all">
    <p class="crumb"><a href="../napoveda.html">Nápověda</a> › Vše na jedné stránce</p>
    <h1>Celá nápověda</h1>
${toc.skupiny.map((g) => `    <h2>${escape(g.nazev)}</h2>\n${pages.filter((p) => p.group === g.nazev).map((p) => `    <h3 id="${p.slug}">${escape(p.title)}</h3>\n${down(p)}`).join("\n")}`).join("\n")}
  </main>`;
  return layout({ up: "../", title: "Celá nápověda", desc: "Celá nápověda k programu Atavia 2 na jedné stránce, vhodná k tisku.", robots: '\n  <meta name="robots" content="noindex" />', main });
}

/** Podklad pro hledání: každý oddíl každé stránky jako [adresa, stránka, oddíl, text, běžná slova stránky]. */
export function searchIndex({ pages }) {
  return pages.flatMap((p) =>
    p.body.split(/(?=<h2 id=)/).filter((s) => plain(s)).map((s, i) => {
      const h = /^<h2 id="([^"]+)">([\s\S]*?)<\/h2>/.exec(s);
      return [h ? `${p.slug}.html#${h[1]}` : `${p.slug}.html`, p.title, h ? plain(h[2]) : "", plain(h ? s.slice(h[0].length) : s), i ? "" : p.words];
    }),
  );
}

/** Všechny výsledné soubory: cesta vůči site/ → obsah. */
export function build(src) {
  const map = anchors(src.pages);
  const out = new Map([["napoveda.html", home(src, map)]]);
  src.pages.forEach((p, i) => out.set(`napoveda/${p.slug}.html`, page(src, map, i)));
  out.set("napoveda/vse.html", whole(src));
  out.set("napoveda/hledani.js", `window.HELP_INDEX = ${JSON.stringify(searchIndex(src))};\n`);
  // adresa složky (napoveda/ bez souboru) vede na úvodní stránku i s kotvou
  out.set("napoveda/index.html", `<!doctype html>\n<html lang="cs"><head><meta charset="utf-8" /><title>Nápověda</title><meta name="robots" content="noindex" />\n<script>location.replace("../napoveda.html" + location.hash);</script>\n<noscript><meta http-equiv="refresh" content="0; url=../napoveda.html" /></noscript></head>\n<body><a href="../napoveda.html">Nápověda</a></body></html>\n`);
  return out;
}

export const imageSet = () => new Set(readdirSync(join(ROOT, "site/img/napoveda")));

if (import.meta.url === `file://${process.argv[1]}`) {
  const src = load();
  const [cmd, file] = process.argv.slice(2);
  if (cmd === "ids") {
    console.log([...anchors(src.pages).keys()].join("\n"));
  } else if (cmd === "keeps") {
    const now = targets(src);
    const lost = readFileSync(file, "utf8").split("\n").filter((id) => id && !(id in now));
    if (lost.length) {
      console.error(`Zmizely kotvy nápovědy, na které mohou vést odkazy: ${lost.join(", ")}\nVraťte je, nebo je v napoveda/stare-odkazy.json zapište do „zrusene“ i s náhradou.`);
      process.exit(1);
    }
    console.log("Všechny dosavadní odkazy na nápovědu platí dál.");
  } else {
    const errors = problems(src, imageSet());
    if (errors.length) {
      console.error(errors.join("\n"));
      process.exit(1);
    }
    const site = cmd ?? join(ROOT, "site");
    rmSync(join(site, "napoveda"), { recursive: true, force: true });
    mkdirSync(join(site, "napoveda"), { recursive: true });
    for (const [path, text] of build(src)) writeFileSync(join(site, path), text);
    console.log(`Nápověda sestavena: ${src.pages.length} stránek.`);
  }
}
