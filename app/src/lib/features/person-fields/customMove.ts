// Převod vlastního údaje k události: kam jde převádět a odhad cíle podle názvu údaje.
// Stejný seznam cílů hlídá jádro (`person_fields/custom_move.rs`).

export interface CustomTarget {
  event: string;
  /** Údaj u události; `null` = popis události. */
  detail: string | null;
}

export type MoveStatus = "move" | "move_new_event" | "same" | "conflict" | "locked" | "living";

export interface MoveItem {
  person: number;
  name: string;
  value: string;
  status: MoveStatus;
  current: string;
}

export interface MoveReport {
  items: MoveItem[];
  empties_field: boolean;
}

/** Nabízené údaje podle událostí; ke každé události patří ještě popis. */
export const MOVE_TARGETS: { event: string; details: string[] }[] = [
  { event: "birth", details: ["midwife"] },
  { event: "baptism", details: ["officiant", "godparent"] },
  { event: "confirmation", details: ["officiant", "godparent"] },
  { event: "death", details: ["last_rites", "cause"] },
  { event: "burial", details: ["officiant"] },
];

/** Bez diakritiky a malými písmeny; „ł“ se na „l“ samo nerozloží. */
const fold = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/ł/g, "l");

const NAME = /jmen|\bmeno|name|\bimie|\bnom\b|prenom|\bnome/;
const GODPARENT = /kmotr|krstn(y|a) (otec|matka)|godparent|godfather|godmother|\bpate|parrain|marraine|chrzestn(y|a)|padrinh|madrinh/;

/** Odhad, kam údaj podle názvu patří („Pokřtil“ → kdo křtil); nejistý název nechá na uživateli. */
export function guessTarget(label: string): CustomTarget | null {
  const l = fold(label.trim());
  if (!l) return null;
  if (/\bbab(a|ka|icka)\b|midwife|hebamme|sage-femme|akuszerk|polozn|parteira/.test(l)) return { event: "birth", detail: "midwife" };
  if (/zaopatr|last rites|versehen|sakrament/.test(l)) return { event: "death", detail: "last_rites" };
  if (/pricina (umrti|smrti)|cause of death|todesursache|przyczyna (zgonu|smierci)|cause du deces|causa d. (obito|morte)/.test(l))
    return { event: "death", detail: "cause" };
  if (/pohrbil|pochov|pohreb|pochowal|buried by|beerdigt/.test(l)) return { event: "burial", detail: "officiant" };
  const event = /birmov|confirm|firmung|gefirmt|firmname|bierzm|crisma/.test(l)
    ? "confirmation"
    : /krtil|krest|krst|bapti|batis|batiz|getauft|tauf|chrzci|chrzest/.test(l) || GODPARENT.test(l)
      ? "baptism"
      : null;
  if (!event) return null;
  if (GODPARENT.test(l)) return { event, detail: "godparent" };
  if (NAME.test(l)) return { event, detail: null };
  return { event, detail: "officiant" };
}
