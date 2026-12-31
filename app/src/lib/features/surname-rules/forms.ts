// Ženské a mužské podoby příjmení pro předvyplnění. Bez závislostí na rozhraní, aby šel modul
// testovat samostatně (forms.test.mjs). Stejná pravidla má jádro (`female_surname`
// v gedcom/maiden.rs).

const VOWEL = "aáeéěiíoóuúůyý";
const CONSONANT = `[^${VOWEL}\\s-]`;
const LONG = "(?:[áíóúýĺŕô]|i[aeu])";

/**
 * Slovenské přídavné jméno s krátkým -y po dlouhé slabice (Čierny, Biely, Krásny, Slánsky).
 * Maďarská příjmení (Nagy, Király, Csáky, Pálffy) mezi ně nepatří.
 */
const SLOVAK_ADJECTIVE = new RegExp(
  `(?:${LONG}${CONSONANT}+ny|${LONG}${CONSONANT}*[sc]ky|${LONG}[tdz]ky|(?:ie|[íúý]${CONSONANT}*)ly|[íúý][dt]?ry|[íúý]ty)$`,
);

/** Pohyblivé e v -ec: vypadne po jediné souhlásce (Vrabec → Vrabcová), jinak zůstane (Kadlec → Kadlecová). */
const MOVABLE_EC = new RegExp(`[${VOWEL}]${CONSONANT}ec$`);

/** Příjmení na -el, kterým e vypadává (Kysel → Kyselová ho nechává). */
const MOVABLE_EL = new Set(["havel", "pavel", "karel", "kozel", "orel"]);

/** Polské přídavné jméno (Kowalski, Wysocki, Zawadzki): žena má -ska, -cka, -dzka. */
const POLISH_ADJECTIVE = /(?:[sc]k|dzk)i$/;
/** Ženský tvar k němu. Mužská příjmení Laska nebo Placka mezi ně nepatří. */
const POLISH_FEMALE = /(?:.{2}[jlłmnńrw]sk|.{4,}[sc]k|dzk)a$/;
/** Písmena, která má jen polština: takové příjmení (Zięba, Wałęsa) se u ženy nemění. */
const POLISH_LETTER = /[ąęłńśźżć]/;
/** Písmena, která polština nemá: Novák i v polském programu → Nováková. */
const CZECH_LETTER = /[áéíýúůěščřžďťňľĺŕäô]/;
/** Totéž pro němčinu, která na rozdíl od polštiny ä má. */
const NOT_GERMAN = /[áéíýúůěščřžďťňľĺŕô]/;

export type Custom = "" | "pl" | "de";
let custom: () => Custom = () => "";

/** Čí zvyklostí se řídit: polských (Nowak je i žena), německých (beze změny vše), jinak českých; nastavuje hlavní okno. */
export function useCustomOf(which: () => Custom): void {
  custom = which;
}

/** Zvyklosti podle jazyka programu a zemí, kde uživatel pátrá. */
export function customFor(lang: string, countries: readonly string[]): Custom {
  const only = (...list: string[]) => countries.length > 0 && countries.every((c) => list.includes(c));
  if (lang === "pl" || only("PL")) return "pl";
  return lang === "de" || only("AT", "DE") ? "de" : "";
}

/** Ženská podoba příjmení (Novák → Nováková, Novotný → Novotná, Čierny → Čierna, Vrabec → Vrabcová, Kowalski → Kowalska). */
export function femaleSurname(surname: string): string {
  const s = surname.trim();
  const lower = s.toLowerCase();
  // celé příjmení velkými písmeny (NOVÁK → NOVÁKOVÁ)
  if (s.length > 1 && s !== lower && s === s.toUpperCase()) return femaleSurname(lower).toUpperCase();
  // přídavná jména na -í (Krejčí, Jarní) mají stejný tvar pro muže i ženy
  if (!s || /[áí]$/.test(lower)) return s;
  if (custom() === "de" && !NOT_GERMAN.test(lower)) return s;
  if (POLISH_ADJECTIVE.test(lower)) return s.slice(0, -1) + "a";
  if (POLISH_LETTER.test(lower) || (custom() === "pl" && !CZECH_LETTER.test(lower))) return s;
  if (s.endsWith("ý")) return s.slice(0, -1) + "á";
  if (SLOVAK_ADJECTIVE.test(lower)) return s.slice(0, -1) + "a";
  // pohyblivé e: Kurek → Kurková, Hájek → Hájková (krátká jako Bek beze změny)
  if (s.length > 4 && s.endsWith("ek")) return s.slice(0, -2) + "ková";
  if (MOVABLE_EC.test(lower)) return s.slice(0, -2) + "cová";
  if (MOVABLE_EL.has(lower)) return s.slice(0, -2) + "lová";
  if (/[aeěo]$/.test(s)) return s.slice(0, -1) + "ová";
  return s + "ová";
}

/**
 * Příjmení pro muže z příjmení příbuzného. Z ženského tvaru se mužský neodvozuje
 * (Kurková je Kurek, ne „Kurk“; Matušková je Matoušek i Matuška), proto vrátí prázdný
 * text: předvyplnit jde jen skutečné příjmení mužského příbuzného.
 */
export function maleSurname(surname: string): string {
  const s = surname.trim();
  const slovak = /a$/i.test(s) && SLOVAK_ADJECTIVE.test(s.slice(0, -1).toLowerCase() + "y");
  return /(?:á|ówna)$/i.test(s) || slovak || POLISH_FEMALE.test(s.toLowerCase()) ? "" : s;
}

/** Možné mužské tvary k ženskému příjmení, malými písmeny; stejné má jádro (`male_forms`). */
function maleForms(female: string): string[] {
  const s = female.toLowerCase();
  if (s.endsWith("ová")) {
    const base = s.slice(0, -3);
    const out = [base, base + "a", base + "o", base + "e"];
    const last = base.slice(-1);
    if ("lkc".includes(last)) out.push(base.slice(0, -1) + "e" + last);
    return out;
  }
  if (s.endsWith("á")) return [s.slice(0, -1) + "ý"];
  // dřívější polské tvary vdaných žen a dcer: Nowakowa, Nowakówna → Nowak
  const old = /^(.{2,}?)(?:owa|ówna)$/.exec(s);
  if (old) return [old[1], old[1] + "a", old[1] + "o"];
  return s.endsWith("a") ? [s.slice(0, -1) + "y", s.slice(0, -1) + "ý", s.slice(0, -1) + "i"] : [];
}

/**
 * Mužské příjmení rodiny, ke které patří ženské příjmení (Šimková → Šimek), vybrané z příjmení mužů
 * v rodokmenu (`men`, malými písmeny). Když sedí víc různých (Kurek i Kurk), nevybere se žádné.
 */
export function familyOf(female: string, men: ReadonlySet<string>): string | null {
  const s = female.trim().toLowerCase();
  const fits = [...new Set(maleForms(s))].filter(
    (m) => men.has(m) && (!s.endsWith("a") || /(?:owa|ówna)$/.test(s) || femaleSurname(m) === s),
  );
  return fits.length === 1 ? fits[0] : null;
}

type Listed = { surname: string; birth_surname: string; sex: string | null };

let people: () => readonly Listed[] = () => [];
let built: { list: readonly Listed[]; forms: Map<string, string> } | null = null;

/** Odkud brát osoby otevřeného rodokmenu (nastavuje hlavní okno). */
export function useSurnamesOf(list: () => readonly Listed[]): void {
  people = list;
}

/** Nejčastější ženský tvar každého mužského příjmení, které v rodokmenu je. */
export function treeForms(list: readonly Listed[]): Map<string, string> {
  const men = new Set<string>();
  const women = new Map<string, number>();
  for (const p of list) {
    if (p.sex === "Male" && p.surname) men.add(p.surname.trim().toLowerCase());
    if (p.sex !== "Female") continue;
    for (const s of new Set([p.surname.trim(), p.birth_surname.trim()])) {
      if (s) women.set(s, (women.get(s) ?? 0) + 1);
    }
  }
  const forms = new Map<string, string>();
  for (const [form] of [...women].sort((a, b) => b[1] - a[1])) {
    for (const man of maleForms(form)) {
      if (men.has(man) && !forms.has(man)) forms.set(man, form);
    }
  }
  // rodina, kde ženy mají příjmení beze změny (Nowak)
  for (const form of women.keys()) {
    const man = form.toLowerCase();
    if (men.has(man) && !forms.has(man)) forms.set(man, form);
  }
  return forms;
}

/** Ženský tvar, který už v rodokmenu je, jinak podle pravidel. */
export function knownFemaleSurname(surname: string): string {
  const list = people();
  if (built?.list !== list) built = { list, forms: treeForms(list) };
  return built.forms.get(surname.trim().toLowerCase()) ?? femaleSurname(surname);
}
