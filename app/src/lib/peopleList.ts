// Seznam osob vlevo: hledání po slovech, zvýraznění nalezeného, skupiny podle
// příjmení a rozlišení stejnojmenných osob.
import type { PersonSummary } from "./types";
import { familyOf } from "./features/surname-rules/forms.ts";
import { hasAllWords, wordAt } from "./wordMatch.ts";

/** Malá písmena bez diakritiky; každý znak zůstane jedním znakem (kvůli zvýraznění). */
function foldChar(c: string): string {
  return c.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().charAt(0) || c;
}
export function fold(s: string): string {
  return Array.from(s, foldChar).join("");
}

/** Slova hledání („petr 1872“ → ["petr", "1872"]). */
export function searchWords(query: string): string[] {
  return fold(query).split(/\s+/).filter(Boolean);
}

/** Místo narození a otec (příkaz `list_extras`, načítá se zvlášť). */
export type ListExtra = { id: number; birth_place: string | null; father: string | null };

/** Osoba vyhovuje, když každé slovo najde ve jménu, datech, místě narození nebo ID (číslo jen celé). */
export function matches(p: PersonSummary, words: string[], place = ""): boolean {
  if (!words.length) return true;
  // upravený text osoby se pamatuje, aby hledání ve velkém rodokmenu nepřepočítávalo
  // při každém písmenu všechna jména (osoba po úpravě je nový objekt, takže se přepočítá)
  let cached = folded.get(p);
  if (!cached || cached.place !== place) {
    cached = { place, name: fold([p.given, p.surname, p.birth_surname, p.ident].join(" ")), foldedPlace: fold(place), dates: fold(`${p.birth ?? ""} ${p.death ?? ""}`) };
    folded.set(p, cached);
  }
  return hasAllWords(words, cached.name, cached.foldedPlace, cached.dates);
}
const folded = new WeakMap<PersonSummary, { place: string; name: string; foldedPlace: string; dates: string }>();

export type Piece = { text: string; hit: boolean };

/** Rozdělí text na kousky, kde jsou zvýrazněná nalezená slova. */
export function highlight(text: string, words: string[]): Piece[] {
  if (!words.length || !text) return [{ text, hit: false }];
  const chars = Array.from(text);
  const folded = chars.map(foldChar).join("");
  const hit = new Array<boolean>(chars.length).fill(false);
  for (const w of words) {
    let from = 0;
    for (;;) {
      const i = wordAt(folded, w, true, from);
      if (i < 0) break;
      for (let k = i; k < i + w.length && k < hit.length; k++) hit[k] = true;
      from = i + 1;
    }
  }
  const pieces: Piece[] = [];
  chars.forEach((c, i) => {
    const last = pieces[pieces.length - 1];
    if (last && last.hit === hit[i]) last.text += c;
    else pieces.push({ text: c, hit: hit[i] });
  });
  return pieces;
}

/** Řádek seznamu: nadpis skupiny příjmení, nebo osoba. */
export type ListRow = { group: string; /** Klíč rodiny (`keyOf`). */ family: string; count: number; key: string } | { person: PersonSummary; key: string };

/**
 * Rodina, pod kterou se osoba v seznamu řadí: mužský tvar příjmení, když ho v rodokmenu někdo z mužů
 * má (Šimková → šimek), jinak příjmení samo. Malými písmeny, na jejich velikosti nezáleží.
 */
export function familyKeys(people: readonly PersonSummary[], surnameOf: (p: PersonSummary) => string): (p: PersonSummary) => string {
  const men = new Set<string>();
  for (const p of people) if (p.sex === "Male") men.add(surnameOf(p).trim().toLocaleLowerCase());
  men.delete("");
  const known = new Map<string, string>();
  return (p) => {
    const own = surnameOf(p).trim().toLocaleLowerCase();
    if (p.sex !== "Female" || men.has(own)) return own;
    let key = known.get(own);
    if (key === undefined) known.set(own, (key = familyOf(own, men) ?? own));
    return key;
  };
}

/** Vloží nadpisy skupin podle příjmení (seznam už musí být seřazený podle `keyOf`); velikost písmen
 *  nerozhoduje („Kluiber“ a „KLUIBER“ jsou jedna skupina). Mužský a ženský tvar téhož příjmení
 *  mají společný nadpis („Šimek, Šimková“). */
export function withGroups(
  list: PersonSummary[],
  surnameOf: (p: PersonSummary) => string,
  keyOf: (p: PersonSummary) => string = (p) => surnameOf(p).toLocaleLowerCase(),
): ListRow[] {
  const rows: ListRow[] = [];
  let current: { group: string; family: string; count: number; key: string } | null = null;
  let currentKey = "";
  // tvary příjmení ve skupině: malými písmeny → jak je zapsané
  let forms = new Map<string, string>();
  for (const p of list) {
    const s = surnameOf(p);
    const k = keyOf(p);
    if (!current || currentKey !== k) {
      current = { group: s, family: k, count: 0, key: `g${rows.length}` };
      currentKey = k;
      forms = new Map();
      rows.push(current);
    }
    const form = s.trim().toLocaleLowerCase();
    if (!forms.has(form)) {
      forms.set(form, s);
      // mužský tvar první, ať je v seznamu nahoře kdokoli
      current.group = [...forms].sort(([a], [b]) => Number(b === k) - Number(a === k)).map(([, name]) => name).join(", ");
    }
    current.count++;
    rows.push({ person: p, key: `p${p.id}` });
  }
  return rows;
}

/** Id osob, jejichž celé jméno má v rodokmenu ještě někdo další. */
export function sameNames(people: PersonSummary[], nameOf: (p: PersonSummary) => string): Set<number> {
  const count = new Map<string, number>();
  for (const p of people) {
    const k = fold(nameOf(p));
    count.set(k, (count.get(k) ?? 0) + 1);
  }
  return new Set(people.filter((p) => (count.get(fold(nameOf(p))) ?? 0) > 1).map((p) => p.id));
}
