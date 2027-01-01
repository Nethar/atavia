// Snímky a ukázky v dalších jazycích. Scénáře jsou psané jednou, česky; s TUTORIAL_LANG=en (de, pl, sk)
// běží program v tom jazyce a české popisky, podle kterých scénář prvky hledá, se cestou přeloží:
//   popisky programu      podle překladů rozhraní a jádra, samy
//   titulky, zapisované údaje a popisky, které by se samy přeložily špatně
//                         podle app/tutorials/lang/<jazyk>.json („česky“: „překlad“)
// Jména osob a míst zůstávají, text nápovědy s nimi počítá v každém jazyce.
import { existsSync, readFileSync } from "node:fs";
import { after, test } from "node:test";
import { By, driver } from "../e2e/helpers.mjs";

export const LANG = process.env.TUTORIAL_LANG || "cs";
const file = new URL(`./lang/${LANG}.json`, import.meta.url);
const own = new Map(existsSync(file) ? Object.entries(JSON.parse(readFileSync(file, "utf8"))) : []);
const ui = new Map();
const unknown = new Set();
/** Jména ukázkové rodiny; nepřekládají se, ani když jsou shodou okolností součástí nějakého popisku. */
export const names = new Set();

/** Popisek bez ozdob kolem: „+ Přidat otce“ se najde i jako „Přidat otce“. */
const bare = (s) => s.replace(/^[^\p{L}]+|[^\p{L})]+$/gu, "");
function learn(cs, text) {
  if (typeof cs === "function" && typeof text === "function") {
    for (const sample of [["Ŵ", "Ŵ", "Ŵ"], ...[1, 3, 6].map((n) => [n, n, n])]) {
      try {
        const [a, b] = [cs(...sample), text(...sample)];
        if (typeof a === "string" && typeof b === "string") learn(a, b);
      } catch {
        // text chce jiné údaje, než jméno nebo číslo
      }
    }
  }
  if (typeof cs === "object" && cs && text) for (const k of Object.keys(cs)) learn(cs[k], text[k]);
  if (typeof cs !== "string" || typeof text !== "string" || !cs) return;
  const put = (k, v) => k && v && ui.set(k, (ui.get(k) ?? new Set()).add(v));
  put(cs, text);
  if (bare(cs) !== cs) put(bare(cs), bare(text));
}
/** Texty jádra: ("klíč", "text"). */
const core = (lang) =>
  new Map(
    [...readFileSync(new URL(`../../crates/atavia-core/src/i18n/${lang}.rs`, import.meta.url), "utf8").matchAll(/\(\s*"([^"\s]+)",\s*"((?:[^"\\]|\\.)*)"/g)].map((m) => [m[1], m[2]]),
  );
if (LANG !== "cs") {
  const { uiSources } = await import("../../.github/scripts/translations.mjs");
  const { main, features } = await uiSources();
  learn(main.cs, main[LANG]);
  for (const t of Object.values(features)) learn(t.cs, t[LANG]);
  const mine = core(LANG);
  for (const [key, text] of core("cs")) learn(text, mine.get(key));
}

/** Možné překlady popisku (týž český text může mít na různých místech různý). */
export function variants(text) {
  if (LANG === "cs" || names.has(text)) return [text];
  if (own.has(text)) return [own.get(text)];
  const found = ui.get(text);
  if (found) return [...found].sort((a, b) => a.length - b.length);
  // ozdoba kolem popisku („+ “) v překladech není, zůstane
  const word = bare(text);
  if (ui.has(word)) return [...ui.get(word)].map((v) => text.replace(word, () => v));
  if (/\p{L}{2}/u.test(text)) unknown.add(text);
  return [text];
}
/** Kus textu („uložit do mobilu“): nejdelší stálé části překladů, v jejichž češtině ten kus je. */
function pieces(text) {
  if (LANG === "cs" || names.has(text) || own.has(text) || ui.has(text) || ui.has(bare(text)) || text.length < 4) return variants(text);
  const found = [...ui].filter(([cs]) => cs.includes(text)).flatMap(([, list]) => [...list]);
  const parts = [...new Set(found.map((v) => v.split(/[Ŵ\d{}"]+/).reduce((a, b) => (b.trim().length > a.length ? b.trim() : a), "")).filter((v) => v.length > 2))];
  return parts.length && parts.length <= 8 ? parts : variants(text);
}
/** Překlad titulku ukázky; musí být v lang/<jazyk>.json. */
export function caption(text) {
  if (LANG === "cs") return text;
  if (!own.has(text)) throw new Error(`V app/tutorials/lang/${LANG}.json chybí titulek „${text}“.`);
  return own.get(text);
}
/** Překlad zapisovaného údaje („kovář“, „okolo 1940“); co v lang/<jazyk>.json není, zůstane. */
export const data = (text) => own.get(text) ?? text;
/** Jediný překlad popisku programu (do skriptů v okně, kde nejde hledat víc možností). */
export const label = (text) => variants(text)[0];

// ── české popisky v hledání prvků ──
const quote = (s) => (s.includes('"') ? `'${s}'` : `"${s}"`);
const LITERAL = `(?:"([^"]*)"|'([^']*)')`;
/** Čím se v XPath pozná viditelný text: normalize-space(…), tečka, nápisy v atributech. */
const TEXT = String.raw`(?:normalize-space\((?:[^()]|\([^()]*\))*\)|text\(\)|(?<![\w/])\.(?![\w/.])|@(?:placeholder|aria-label|title))`;
const EQUALS = new RegExp(`(${TEXT})\\s*=\\s*${LITERAL}`, "g");
const PART = new RegExp(`(contains|starts-with)\\((${TEXT}),\\s*${LITERAL}\\)`, "g");
const any = (list) => (list.length > 1 ? `(${list.join(" or ")})` : list[0]);
export function translateXPath(x) {
  return x
    .replace(PART, (m, fn, what, a, b) => any(pieces(a ?? b).map((v) => `${fn}(${what}, ${quote(v)})`)))
    .replace(EQUALS, (m, what, a, b) => any(variants(a ?? b).map((v) => `${what}=${quote(v)}`)));
}
export const translateCss = (c) =>
  c.replace(/\[(placeholder|aria-label|title)([\^*$]?=)(?:"([^"]*)"|'([^']*)')\]/g, (m, name, op, a, b) => {
    const list = variants(a ?? b).map((v) => `[${name}${op}"${v}"]`);
    return list.length > 1 ? `:is(${list.join(",")})` : list[0];
  });
if (LANG !== "cs") {
  const { xpath, css } = By;
  By.xpath = (x) => xpath.call(By, translateXPath(x));
  By.css = (c) => css.call(By, translateCss(c));
}

/** Přepne program do jazyka ukázek; volá se ve scénáři hned po useApp. */
export function inLanguage() {
  if (LANG === "cs") return;
  // ne before(): háčky přidané po načtení překladů by běžely dřív, než se program spustí
  test(`jazyk ${LANG}`, async () => {
    await driver.executeScript("localStorage.setItem('language', arguments[0])", LANG);
    await driver.navigate().refresh();
    await driver.wait(
      () => driver.executeScript("return document.documentElement.lang === arguments[0] && !!document.querySelector('button')", LANG).catch(() => false),
      20000,
    );
  });
  after(() => {
    if (unknown.size) console.log(`Bez překladu (jména a údaje v pořádku, popisky doplnit do lang/${LANG}.json):`, [...unknown].join(" | "));
  });
}
