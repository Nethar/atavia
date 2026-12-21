// Název pramene a jeho rozsah (typ N/O/Z, období, obce) se doplňují navzájem:
// z názvu se odhadne rozsah (jádro, `source_guess_scope`), a když uživatel změní rozsah,
// upraví se podle něj název. Tady je ta druhá půlka: složení nebo úprava názvu.
import { SCOPE_KINDS, type SourceScope } from "./state.svelte";

const YEAR = String.raw`(?:1[0-9]{3}|20[0-9]{2})`;
const RANGE = new RegExp(String.raw`(?<![0-9])${YEAR}(?:\s*[–-]\s*${YEAR})?(?![0-9])`);
const LETTERS = /(^|\s)([NOZ](?:[-+/]?[NOZ]){0,2})(?=\s|,|;|$)/;

export function yearsText(scope: SourceScope): string {
  const { from, to } = scope;
  if (from != null && to != null) return from === to ? `${from}` : `${from}–${to}`;
  return `${from ?? to ?? ""}`;
}

export function kindLetters(scope: SourceScope, short: Record<string, string>): string {
  return SCOPE_KINDS.filter((k) => scope.kinds.includes(k)).map((k) => short[k]).join("");
}

/** Nový název z rozsahu, např. „Matrika N Zhoř 1843–1892“. */
export function composeTitle(scope: SourceScope, short: Record<string, string>, register: string): string {
  const letters = kindLetters(scope, short);
  return [letters ? register : "", letters, scope.places.join(", "), yearsText(scope)]
    .filter(Boolean)
    .join(" ");
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
/** Text jako celé slovo (ne „Z“ uvnitř „NOZ“ nebo „Zhoř“). */
const wordRe = (s: string) => new RegExp(`(?<!\\p{L})${escape(s)}(?!\\p{L})`, "u");

const tidy = (s: string) => s.replace(/\s{2,}/g, " ").replace(/\s+,/g, ",").replace(/^[\s,]+|[\s,]+$/g, "");

/** Upraví existující název tak, aby odpovídal rozsahu; zbytek názvu nechá být. */
export function patchTitle(
  title: string,
  before: SourceScope,
  after: SourceScope,
  short: Record<string, string>,
): string {
  let t = title;
  const comma = t.indexOf(",");
  const head = comma < 0 ? t : t.slice(0, comma);

  // typ: písmena N/O/Z jako samostatné slovo
  const letters = kindLetters(after, short);
  if (kindLetters(before, short) !== letters) {
    if (LETTERS.test(head)) t = t.replace(LETTERS, (_m, sp) => (letters ? sp + letters : sp));
    else if (letters) t = t.replace(/^(\S+)/, `$1 ${letters}`);
  }

  // obce: nahradí se stejný text, nebo se přidají
  const oldPlaces = before.places.join(", ");
  const newPlaces = after.places.join(", ");
  if (oldPlaces !== newPlaces) {
    const old = oldPlaces ? wordRe(oldPlaces) : null;
    if (old && old.test(t)) t = t.replace(old, newPlaces);
    else if (newPlaces && !oldPlaces) {
      if (t.includes(",")) t = `${t}, ${newPlaces}`;
      else {
        const m = RANGE.exec(t);
        t = m ? `${t.slice(0, m.index)}${newPlaces} ${t.slice(m.index)}` : `${t} ${newPlaces}`;
      }
    }
  }

  // období: první letopočet nebo rozsah let
  const years = yearsText(after);
  if (yearsText(before) !== years) {
    if (RANGE.test(t)) t = t.replace(RANGE, years);
    else if (years) {
      const c = t.indexOf(",");
      t = c < 0 ? `${t} ${years}` : `${t.slice(0, c)} ${years}${t.slice(c)}`;
    }
  }
  return tidy(t);
}

/** Název pro pramen, kterému uživatel název nevyplnil: z rozsahu, signatury nebo jiného údaje. */
export function fallbackTitle(
  data: { title: string; author: string; repository: string; call_number: string; url: string; note: string; scope: SourceScope },
  short: Record<string, string>,
  register: string,
  sign: (s: string) => string,
  untitled: string,
): string {
  if (data.title.trim()) return data.title.trim();
  const fromScope = composeTitle(data.scope, short, register);
  const call = data.call_number.trim();
  if (fromScope) return call ? `${fromScope}, ${sign(call)}` : fromScope;
  if (call) return [data.repository.trim(), sign(call)].filter(Boolean).join(", ");
  const other = [data.author, data.repository, data.note.split("\n")[0], data.url].map((x) => x.trim()).find(Boolean);
  return other || untitled;
}

/** Je ve formuláři pramene vůbec něco vyplněné? */
export function anythingFilled(data: {
  title: string;
  author: string;
  repository: string;
  call_number: string;
  url: string;
  note: string;
  scope: SourceScope;
}): boolean {
  const s = data.scope;
  return (
    [data.title, data.author, data.repository, data.call_number, data.url, data.note].some((x) => x.trim()) ||
    s.kinds.length > 0 ||
    s.from != null ||
    s.to != null ||
    s.places.length > 0
  );
}
