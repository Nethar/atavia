// Web a nápověda v dalších jazycích. Zdrojem je čeština (site/*.html a napoveda/), překlady jsou
// v preklady/<jazyk>/<stránka>.json jako dvojice „český odstavec“: „překlad“. Klíčem je sám český text,
// takže když se odstavec změní, jeho překlad přestane platit a ukáže se česky, dokud se nedoplní.
//
// Obrázek z programu se vezme ze site/img/<jazyk>/…, když tam je (fotí je app/tutorials/), jinak český s poznámkou.
//
// Vznikne site/<jazyk>/ (stejné stránky, ostatní obrázky a styl se berou o složku výš). Nic se necommituje,
// skládá to workflow Web hned po sestavení české nápovědy.
//
// Použití: node .github/scripts/site-translate.mjs [cílová složka webu]   sestaví (výchozí site)
//          node .github/scripts/site-translate.mjs missing [jazyk]        vypíše texty bez překladu
//          node .github/scripts/site-translate.mjs unused [jazyk]         vypíše překlady, jejichž český text už není
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { build, load } from "./help-build.mjs";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
/** Jazyky webu mimo češtinu; název se ukazuje v přepínači, `czech` je poznámka pod obrázkem, který v jazyce ještě není. */
export const LANGS = {
  sk: { name: "Slovensky", locale: "sk", czech: "Obrázok je z českej verzie programu." },
  pl: { name: "Polski", locale: "pl", czech: "Obraz pochodzi z czeskiej wersji programu." },
  de: { name: "Deutsch", locale: "de", czech: "Das Bild stammt aus der tschechischen Programmversion." },
  en: { name: "English", locale: "en", czech: "The picture is from the Czech version of the program." },
};
/** Stránky webu, které se překládají; ostatní (seznam změn, statistiky) zůstávají jen česky. */
export const PAGES = ["index", "funkce", "ukazky", "ancestry1", "stazeni"];
const SCRIPTS = ["downloads.js", "napoveda.js"];

// ── rozdělení stránky na odstavce ──

const TOKEN = /<!--[\s\S]*?-->|<(script|style)\b[\s\S]*?<\/\1>|<svg\b[\s\S]*?<\/svg>|<[^>]+>/g;
const INLINE = /^<\/?(a|b|strong|em|i|kbd|code|span|small|br|wbr|sub|sup|svg|mark|abbr|cite|u|s|img)\b/;
const VOID = /^<(br|wbr|svg|img)\b/;
const LETTER = /\p{L}/u;
const squash = (s) => s.replace(/\s+/g, " ").trim();

/** Kousky stránky: { tag } nebo { text } (značky uvnitř věty patří k textu). */
function pieces(html) {
  const out = [];
  let run = "";
  const flush = () => {
    if (run) out.push(...split(run));
    run = "";
  };
  let at = 0;
  for (const m of html.matchAll(TOKEN)) {
    run += html.slice(at, m.index);
    at = m.index + m[0].length;
    if (INLINE.test(m[0])) run += m[0];
    else {
      flush();
      out.push({ tag: m[0] });
    }
  }
  run += html.slice(at);
  flush();
  return out;
}

/** Prvky na nejvyšší úrovni věty: text, nebo celá značka i s obsahem. */
function nodes(run) {
  const out = [];
  let depth = 0;
  let at = 0;
  let start = 0;
  for (const m of run.matchAll(TOKEN)) {
    if (depth === 0 && m.index > at) out.push({ text: run.slice(at, m.index) });
    if (VOID.test(m[0])) {
      if (depth === 0) out.push({ el: m[0], open: m[0], inner: "", close: "" });
    } else if (m[0].startsWith("</")) {
      depth--;
      if (depth === 0) {
        const el = run.slice(start, m.index + m[0].length);
        const open = /^<[^>]+>/.exec(el)[0];
        out.push({ el, open, inner: el.slice(open.length, -m[0].length), close: m[0] });
      }
      if (depth < 0) throw new Error(`Neuzavřená značka: ${run}`);
    } else {
      if (depth === 0) start = m.index;
      depth++;
    }
    if (depth === 0) at = m.index + m[0].length;
  }
  if (depth) throw new Error(`Neuzavřená značka: ${run}`);
  if (at < run.length) out.push({ text: run.slice(at) });
  return out;
}

/** Věta zůstane vcelku; řada samostatných prvků (odkazy v nabídce) se rozdělí na jednotlivé texty. */
function split(run) {
  const list = nodes(run);
  if (list.some((n) => n.text !== undefined && LETTER.test(n.text))) {
    // ikona na kraji k textu nepatří
    const lead = /^\s*(?:<svg\b[\s\S]*?<\/svg>\s*)?/.exec(run)[0];
    const rest = run.slice(lead.length);
    const tail = /(?:\s*<svg\b(?:(?!<svg)[\s\S])*?<\/svg>)?\s*$/.exec(rest)[0];
    return [{ tag: lead }, { text: rest.slice(0, rest.length - tail.length) }, { tag: tail }];
  }
  return list.flatMap((n) => (n.text !== undefined ? [{ tag: n.text }] : n.inner ? [{ tag: n.open }, ...split(n.inner), { tag: n.close }] : [{ tag: n.el }]));
}

const ATTRIBUTE = /\s(alt|title|aria-label|placeholder)="([^"]*\p{L}[^"]*)"/gu;
const META = /^<meta (?:name="description"|property="og:(?:title|description)") content="([^"]*)"/;

/** Přeloží stránku; `say(text)` dostane český text a vrátí překlad. */
export function translatePage(html, say) {
  const attributes = (tag) => tag.replace(ATTRIBUTE, (m, name, value) => ` ${name}="${say(squash(value))}"`);
  const special = (tag) => {
    const meta = META.exec(tag);
    if (meta) return tag.replace(`content="${meta[1]}"`, `content="${say(squash(meta[1]))}"`);
    if (tag.startsWith("<svg")) return tag.replace(/(<text\b[^>]*>)([^<]+)/g, (m, open, text) => open + say(squash(text)));
    return tag.startsWith("<script") || tag.startsWith("<!--") ? tag : attributes(tag);
  };
  return pieces(html)
    .map((p) => {
      if (p.tag !== undefined) return p.tag.replace(TOKEN, (t) => special(t));
      if (!LETTER.test(p.text.replace(TOKEN, ""))) return p.text;
      return attributes(say(squash(p.text)));
    })
    .join("");
}

// ── překlady ──

export function dictionary(lang) {
  const dir = join(ROOT, "preklady", lang);
  const map = new Map();
  for (const f of existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".json")).sort() : []) {
    for (const [cs, own] of Object.entries(JSON.parse(readFileSync(join(dir, f), "utf8")))) map.set(cs, own);
  }
  return map;
}

/** Texty ve skriptech webu: řetězce, které mají překlad. */
const STRING = /"([^"\\\n]*)"|`([^`\\]*)`/g;
const translateScript = (js, map) => js.replace(STRING, (m, a, b) => (map.has(`js: ${a ?? b}`) ? m[0] + map.get(`js: ${a ?? b}`) + m[0] : m));

/** České stránky webu i nápovědy: cesta vůči site/ → obsah. */
export function czech(src = load()) {
  const out = new Map(PAGES.map((p) => [`${p}.html`, readFileSync(join(ROOT, "site", `${p}.html`), "utf8")]));
  for (const [path, text] of build(src)) if (path.endsWith(".html")) out.set(path, text);
  return out;
}

/** Zdroje nápovědy v jiném jazyce (kotvy a názvy souborů zůstávají). */
function helpSource(src, say) {
  const own = (s) => (s ? say(squash(s)) : s);
  const toc = {
    skupiny: src.toc.skupiny.map((g) => ({ ...g, nazev: own(g.nazev), stranky: g.stranky.map((p) => ({ ...p, nazev: own(p.nazev) })) })),
    ukoly: src.toc.ukoly.map((t) => ({ ...t, text: own(t.text) })),
  };
  const pages = src.pages.map((p) => ({ ...p, title: own(p.title), group: own(p.group), words: own(p.words), body: translatePage(p.body, say) }));
  return { ...src, toc, pages };
}

/** Texty, které kolem stránky nápovědy skládá help-build.mjs: titulek, cesta nad nadpisem, kotvy v obsahu. */
function helpSay(say) {
  const own = (s) => {
    let m;
    if ((m = /^((?:<span id="[^"]*"><\/span>)+)(.+)$/.exec(s))) return m[1] + own(m[2]);
    if ((m = /^(<a href="[^"]*napoveda\.html">)(.+?)<\/a> › (.+)$/.exec(s))) return `${m[1]}${own(m[2])}</a> › ${own(m[3])}`;
    if ((m = /^<small>(.+?)<\/small>(.+)$/.exec(s))) return `<small>${own(m[1])}</small>${own(m[2])}`;
    if ((m = /^(.+)( – Atavia 2)( \(.+\))?$/.exec(s))) return own(m[1]) + m[2] + (m[3] ? ` ${own(m[3].trim())}` : "");
    if ((m = /^(.+) – (Nápověda)$/.exec(s))) return `${own(m[1])} – ${own(m[2])}`;
    // ve složce napoveda/ vedou odkazy o složku výš, text je týž
    if (s.includes('="../')) return own(s.replaceAll('="../', '="')).replace(/(\s(?:src|href)=")(?!https?:|#)/g, "$1../");
    return say(s);
  };
  return own;
}

// ── obrázky z programu ──

/** Rozměry obrázku WebP (všechny tři druhy zápisu). */
export function webpSize(b) {
  const kind = b.toString("latin1", 12, 16);
  if (kind === "VP8X") return [b.readUIntLE(24, 3) + 1, b.readUIntLE(27, 3) + 1];
  if (kind === "VP8L") return [(b.readUInt32LE(21) & 0x3fff) + 1, ((b.readUInt32LE(21) >> 14) & 0x3fff) + 1];
  return [b.readUInt16LE(26) & 0x3fff, b.readUInt16LE(28) & 0x3fff];
}
const IMG = join(ROOT, "site/img");
/** Obrázek z programu: ukázky knih a slov z matrik a kreslené postupy jsou ve všech jazycích stejné. */
const SCREENSHOT = /img\/napoveda\/(?!(?:cteni|kurent|rusky)-)[a-z0-9-]+\.(?:webp|mp4)/;

/** Ukázka videa z programu na úvodní stránce; v jazyce stránky je ve složce video/<jazyk>/. */
const VIDEO = /((?:\s(?:src|poster)="(?:\.\.\/)*)video\/)([^"\/]+)"/g;

/** Vymění obrázky a videa za ty v jazyce stránky a pod zbylé napíše, že jsou z české verze. */
export function ownImages(html, lang, root = IMG) {
  const own = (file) => existsSync(join(root, lang, file));
  return html
    .replace(/<figure\b[\s\S]*?<\/figure>/g, (fig) => {
      const file = SCREENSHOT.exec(fig)?.[0];
      return !file || own(file.slice(4)) ? fig : fig.replace("</figure>", `<p class="cite">${LANGS[lang].czech}</p></figure>`);
    })
    .replace(/<img\b[^>]*>/g, (tag) => {
      const file = /\ssrc="[^"]*?img\/([^"]+\.webp)"/.exec(tag)?.[1];
      const width = /\swidth="(\d+)"/.exec(tag)?.[1];
      if (!file || !width || !own(file)) return tag;
      const [w, h] = webpSize(readFileSync(join(root, lang, file)));
      // stejné zmenšení jako u českého obrázku
      const scale = width / webpSize(readFileSync(join(root, file)))[0];
      return tag.replace(/\swidth="\d+"/, ` width="${Math.round(w * scale)}"`).replace(/\sheight="\d+"/, ` height="${Math.round(h * scale)}"`);
    })
    .replace(/((?:\s(?:src|href|poster)="(?:\.\.\/)*|content="https:\/\/atavia\.nethar\.cz\/)img\/)([^"]+)"/g, (m, start, file) => (own(file) ? `${start}${lang}/${file}"` : m))
    .replace(VIDEO, (m, start, file) => (existsSync(join(root, "../video", lang, file)) ? `${start}${lang}/${file}"` : m));
}

/** Odkazy pro stránku ve složce jazyka: společné soubory jsou o složku výš. */
function relink(html, path, lang, done) {
  const depth = path.split("/").length - 1;
  const up = "../".repeat(depth);
  return html.replace(/(\s(?:src|href|poster)=")([^"#:]+)((?:#[^"]*)?")/g, (m, a, url, z) => {
    if (url.startsWith("/")) return m;
    const target = join(dirname(path), url).replaceAll("\\", "/").replace(/\?.*$/, "");
    // přeložené stránky a skripty zůstávají ve složce jazyka, sdílené soubory se berou z češtiny
    if (done.has(target) || target === "." || target === "./") return m;
    return `${a}${up}../${join(dirname(path), url).replaceAll("\\", "/")}${z}`;
  });
}

const BASE = "https://atavia.nethar.cz/";
const address = (path, lang) => BASE + (lang === "cs" ? "" : `${lang}/`) + path.replace(/(^|\/)index\.html$/, "$1");

/** Malý přepínač jazyka vpravo nahoře (mimo nabídku) a odkazy pro vyhledávače; stejné na české i přeložené stránce. */
export function withSwitch(html, path, lang) {
  if (!html.includes("</nav>")) return html;
  const up = "../".repeat(path.split("/").length - 1);
  const file = path.replace(/(^|\/)index\.html$/, "$1");
  const all = ["cs", ...Object.keys(LANGS)];
  const name = (l) => (l === "cs" ? "Česky" : LANGS[l].name);
  const short = (l) => (l === "cs" ? "CZ" : l.toUpperCase());
  const to = (l) => up + (lang === "cs" ? (l === "cs" ? "" : `${l}/`) : l === "cs" ? "../" : `../${l}/`) + file || "./";
  const heads = [...all.map((l) => `<link rel="alternate" hreflang="${l}" href="${address(path, l)}" />`), `<link rel="alternate" hreflang="x-default" href="${address(path, "en")}" />`];
  const root = up + (lang === "cs" ? "" : "../");
  const links = all.filter((l) => l !== lang).map((l) => `<a class="lang" data-lang="${l}" lang="${l}" hreflang="${l}" href="${to(l)}">${name(l)}</a>`);
  return html
    .replace("</head>", `  ${heads.join("\n  ")}\n  <script src="${root}lang.js?v=5"${path === "index.html" ? " data-home" : ""}></script>\n</head>`)
    .replace(/([ \t]*)<\/nav>/, (m, space) => `${m}\n${space}<details class="langs"><summary title="${name(lang)}" aria-label="${name(lang)}">${short(lang)}</summary><div>${links.join("")}</div></details>`);
}

/** Všechny stránky jazyka: cesta vůči site/<jazyk>/ → obsah. */
export function translate(lang, map = dictionary(lang)) {
  const say = (s) => map.get(s) ?? s;
  const src = load();
  const own = build(helpSource(src, say));
  const cs = czech(src);
  const done = new Set([...cs.keys(), ...own.keys(), ...SCRIPTS, "napoveda", "napoveda/"]);
  const out = new Map();
  for (const path of cs.keys()) {
    const page = own.get(path) ?? cs.get(path);
    const speak = own.has(path) ? helpSay(say) : say;
    const special = join(ROOT, "preklady", lang, path);
    const html = existsSync(special) ? readFileSync(special, "utf8") : translatePage(page, speak);
    out.set(path, withSwitch(relink(ownImages(html, lang).replace('<html lang="cs">', `<html lang="${lang}">`), path, lang, done), path, lang));
  }
  out.set("napoveda/hledani.js", own.get("napoveda/hledani.js"));
  for (const f of SCRIPTS) out.set(f, translateScript(readFileSync(join(ROOT, "site", f), "utf8"), map));
  return out;
}

/** České texty všech stránek podle souboru, kam patří jejich překlad. */
export function texts() {
  const out = new Map();
  const seen = new Set();
  const put = (file, text) => {
    if (seen.has(text)) return;
    seen.add(text);
    out.set(file, [...(out.get(file) ?? []), text]);
  };
  const collect = (file) => (s) => (put(file, s), s);
  const src = load();
  for (const g of src.toc.skupiny) {
    put("obsah", squash(g.nazev));
    for (const p of g.stranky) for (const s of [p.nazev, p.slova]) if (s) put("obsah", squash(s));
  }
  for (const t of src.toc.ukoly) put("obsah", squash(t.text));
  for (const p of PAGES) translatePage(readFileSync(join(ROOT, "site", `${p}.html`), "utf8"), collect(p));
  for (const p of src.pages) translatePage(p.body, collect(`napoveda-${p.slug}`));
  // texty kolem stránek nápovědy; odkazy z odstavců vedou v sestavené stránce jinam, proto se porovnávají bez nich
  const bare = (s) => s.replace(/ href="[^"]*"/g, "");
  const known = new Set([...seen].map(bare));
  const around = (s) => (known.has(bare(s)) || put("napoveda-rozvrzeni", s), s);
  // popis stránky (meta) se skládá z jejího prvního odstavce, zvlášť se nepřekládá
  for (const [path, text] of build(src)) {
    if (path.endsWith(".html")) translatePage(path.startsWith("napoveda/") && path !== "napoveda/vse.html" ? text.replace(/<meta [^>]*>/g, "") : text, helpSay(around));
  }
  for (const f of SCRIPTS) {
    for (const [, a, b] of readFileSync(join(ROOT, "site", f), "utf8").replace(/^\s*\/\/.*$/gm, "").matchAll(STRING)) if (/[áčďéěíňóřšťúůýž]/i.test(a ?? b)) put("skripty", `js: ${a ?? b}`);
  }
  return out;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [cmd, one] = process.argv.slice(2);
  const langs = one ? [one] : Object.keys(LANGS);
  if (cmd === "missing" || cmd === "unused") {
    const all = texts();
    const known = new Set([...all.values()].flat());
    for (const lang of langs) {
      const map = dictionary(lang);
      const list = cmd === "missing" ? [...all].flatMap(([f, t]) => t.filter((s) => !map.has(s)).map((s) => `${f}: ${s}`)) : [...map.keys()].filter((s) => !known.has(s) && !/^js: /.test(s));
      console.log(`${lang}: ${list.length ? `${cmd === "missing" ? "bez překladu" : "nepoužité"} ${list.length}` : "vše v pořádku"}`);
      for (const s of list) console.log(`  ${s}`);
    }
  } else {
    const site = cmd ?? join(ROOT, "site");
    // přepínač se dopisuje i do českých stránek, podruhé už ne
    if (readFileSync(join(ROOT, "site", "index.html"), "utf8").includes("lang.js")) {
      console.error("Web už je v jazycích sestavený. Vraťte české stránky (git checkout site) a spusťte to znovu.");
      process.exit(1);
    }
    for (const lang of langs) {
      const dir = join(site, lang);
      rmSync(dir, { recursive: true, force: true });
      for (const [path, text] of translate(lang)) {
        mkdirSync(dirname(join(dir, path)), { recursive: true });
        writeFileSync(join(dir, path), text);
      }
    }
    // přepínač i na české stránky (až po překladu, který z nich vychází)
    for (const [path, text] of czech()) writeFileSync(join(site, path), withSwitch(text, path, "cs"));
    console.log(`Web sestaven i v jazycích: ${langs.join(", ")}.`);
  }
}
