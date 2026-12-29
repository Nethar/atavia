// Text chyby bez osobních údajů. Popis chyby posílá uživatel autorovi, a chybová hláška
// v sobě může mít jméno, místo, datum nebo cestu k souboru. Co by údajem být mohlo, se nahradí
// „…“; raději zmizí něco navíc. Modul nemá závislosti, aby šel testovat.

export const HIDDEN = "…";

/** Chyby, které tvoří prohlížeč sám: v jejich textu jsou názvy z kódu, které se hodí nechat. */
const ENGINE = new Set(["TypeError", "RangeError", "ReferenceError", "SyntaxError", "InternalError", "DOMException"]);

/** Slova, která smí být uprostřed hlášky s velkým písmenem. */
const TECHNICAL = new Set([
  "SQLite", "SQL", "GEDCOM", "GEDZIP", "UTF", "XML", "JSON", "ZIP", "PDF", "PNG", "JPG", "JPEG", "SVG", "HTML", "HTTP", "URL",
  "Windows", "Linux", "Access", "Error", "None", "Some", "Ok", "Err", "Utf8Error", "ParseIntError", "Atavia",
]);

/** Slova z rodokmenu (jména, místa …), která se v popisu nesmí objevit. */
export function privateWords(texts: Iterable<string | null | undefined>): Set<string> {
  const words = new Set<string>();
  for (const text of texts) {
    for (const w of text?.match(/[\p{L}\p{M}]{2,}/gu) ?? []) if (/^\p{Lu}/u.test(w)) words.add(w.toLowerCase());
  }
  return words;
}

// Adresy programu samotného a nápovědy Svelte se nechávají, nic osobního v nich není.
const OWN_URL = /(?:tauri|https?):\/\/(?:tauri\.localhost|localhost(?::\d+)?)\/_app\/[\w./-]+|https:\/\/svelte\.dev\/e\/\w+/g;
// Jiné adresy a cesty k souboru: až po příponu, za kterou už není cesta, jinak do konce řádku.
const PATH = /(?:\w+:\/\/|[A-Za-z]:[\\/]|\\\\|~[\\/]|\/(?=[^\s/]))(?:[^\n]*\.[A-Za-z]\w{0,7}(?=[\s:,;)\]"'`“”»]|$)|[^\n]*)/g;
const QUOTED = /„[^“”"\n]*[“”"]|“[^”\n]*”|»[^«\n]*«|«[^»\n]*»|"[^"\n]*"|`[^`\n]*`|'[^'\n]*'/g;
const DATE = /[\dx?]{1,2}[./]\s?[\dx?]{1,2}[./]\s?\d[\dx?]{1,3}|\d{4}-\d{2}(?:-\d{2})?/gi;
const CODE = /^[\w$.()[\]?]+$/;

/**
 * Text chyby `message` bez údajů. `name` je druh chyby (`TypeError` …), prázdný u hlášek z jádra;
 * `words` slova z otevřeného rodokmenu (`privateWords`).
 */
export function redact(message: string, name: string, words: Set<string>): string {
  const engine = ENGINE.has(name) && !/JSON/.test(message);
  const kept: string[] = [];
  const keep = (s: string) => `\u0001${kept.push(s) - 1}\u0002`;
  let out = message.replace(/[\u0001\u0002]/g, "").replace(OWN_URL, keep);
  // „(evaluating 'a.b')“ a „(reading 'given')“ jsou názvy z kódu
  out = out.replace(QUOTED, (q) => {
    const inside = q.slice(1, -1);
    return engine && CODE.test(inside) && !hasWord(inside, words) ? keep(q) : HIDDEN;
  });
  out = out.replace(PATH, HIDDEN).replace(DATE, HIDDEN);
  // letopočet; čísla chyb systému („os error 1006“) zůstávají
  out = out.replace(/(error |code )?\b(1\d{3}|20\d{2})\b/gi, (all, before) => (before ? all : HIDDEN));
  out = out.replace(/[\p{L}\p{M}\d_$]+/gu, (w, at: number) => {
    if (words.has(w.toLowerCase()) && /^\p{Lu}/u.test(w)) return HIDDEN;
    if (engine || TECHNICAL.has(w) || !/^\p{Lu}/u.test(w)) return w;
    // velké písmeno uprostřed věty je nejspíš jméno
    return /(?:^|[.:!?(]\s*)$/.test(out.slice(0, at)) ? w : HIDDEN;
  });
  return out
    .replace(/…(?:[\s,.-]*…)+/g, HIDDEN)
    .replace(/\u0001(\d+)\u0002/g, (_, i) => kept[Number(i)])
    .slice(0, 600);
}

function hasWord(text: string, words: Set<string>): boolean {
  return (text.match(/[\p{L}\p{M}]+/gu) ?? []).some((w) => /^\p{Lu}/u.test(w) && words.has(w.toLowerCase()));
}

/**
 * Stopa volání: jen řádky tvaru „funkce (soubor:řádek:sloupec)“ s adresou programu. Zprávu chyby,
 * kterou Chrome dává na začátek stopy, tím vynechá. Na řádek a sloupec zdroje ji převede
 * `.github/scripts/stack.mjs`.
 */
export function stackFrames(stack: string | undefined, max = 40): string[] {
  const frames: string[] = [];
  for (const line of (stack ?? "").split("\n")) {
    // Chrome: „at fn (url:1:2)“ nebo „at url:1:2“; WebKit: „fn@url:1:2“
    const m = /^\s*(?:at\s+(?:(.*?)\s+\()?|(.*?)@)?((?:tauri|https?):\/\/[^\s()]+):(\d+):(\d+)\)?\s*$/.exec(line);
    if (!m) continue;
    const fn = (m[1] ?? m[2] ?? "").replace(/[^\w$.<>[\] ]/g, "").trim() || "?";
    const file = m[3].replace(/^\w+:\/\/[^/]+\//, "").replace(/^_app\/immutable\//, "").replace(/\?.*$/, "");
    frames.push(`${fn} (${file}:${m[4]}:${m[5]})`);
    if (frames.length >= max) break;
  }
  return frames;
}
