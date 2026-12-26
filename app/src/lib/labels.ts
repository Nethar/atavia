// Popisky pro kódy z jádra (druhy událostí, údajů, vztahů).
import { mediaVersion } from "./mediaVersion.svelte";
import { otherSurname, shownSurname } from "./nameDisplay.svelte";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { PersonRef, Sex } from "./types";
import { t } from "./i18n";

// Názvy se berou z překladů (i18n), aby byly stejné v oknech, výpisech i PDF.
const L = () => t().labels;

export const eventLabel = (kind: string) => L().events[kind] ?? kind;
/** Název údaje u události; oddávající se u křtu, biřmování a pohřbu jmenuje jinak (křtil, biřmoval, pohřbil). */
export const detailLabel = (kind: string, event?: string) => (event && L().details[`${kind}.${event}`]) || L().details[kind] || kind;
export const unionLabel = (kind: string) => L().unions[kind] ?? kind;
/** Nadpis rodiny podle vztahu dítěte k rodičům (u vlastních rodičů prázdný). */
export const relationLabel = (kind: string) => L().relations[kind] ?? kind;

export function attributeLabel(kind: string, label: string | null): string {
  if (label) return label;
  const custom = /^custom(\d)$/.exec(kind);
  if (custom) return L().customField(custom[1]);
  return L().attributes[kind] ?? kind;
}

export function lifespan(p: { birth: string | null; death: string | null }): string {
  const b = p.birth ? `* ${p.birth}` : "";
  const d = p.death ? `† ${p.death}` : "";
  return [b, d].filter(Boolean).join("  ");
}

/** Roky života do záhlaví karty: „(1860–1920)“, „(*1860)“, „(†1920)“; bez roků prázdné. */
export function headYears(p: { birth: string | null; death: string | null }): string {
  const y = (s: string | null) => (s ? (/\d{4}/.exec(s)?.[0] ?? "") : "");
  const b = y(p.birth);
  const d = y(p.death);
  if (b && d) return `(${b}–${d})`;
  if (b) return `(*${b})`;
  if (d) return `(†${d})`;
  return "";
}

/** Rodová podoba slova podle pohlaví (narozen/narozena …). */
export function bySex(sex: Sex, male: string, female: string, unknown = male): string {
  return sex === "Male" ? male : sex === "Female" ? female : unknown;
}

/** Adresa obrázku uloženého v rodokmenu (fotka, dokument, portrét). */
export function mediaUrl(id: number): string {
  const url = convertFileSrc(String(id), "media");
  return mediaVersion() ? `${url}?r=${mediaVersion()}` : url;
}

/** Jméno osoby s příjmením podle volby Nastavení › Vzhled › Jména žen. */
export function displayName(p: PersonRef | null): string {
  if (p && p.given !== undefined && (p.surname || p.birth_surname)) {
    const name = [p.given, shownSurname({ surname: p.surname ?? "", birth_surname: p.birth_surname ?? "" })].filter(Boolean).join(" ");
    if (name) return name;
  }
  return p?.name || t().common.noName;
}

/** Druhé příjmení osoby drobně u jména („roz. Dvořáková“, „provd. Nováková“), nebo prázdné. */
export function secondSurname(p: PersonRef | null): string {
  if (!p) return "";
  const o = otherSurname({ surname: p.surname ?? "", birth_surname: p.birth_surname ?? "", sex: p.sex });
  if (!o) return "";
  return `${o.kind === "born" ? t().list.born : o.kind === "later" ? t().list.later : t().list.married} ${o.name}`;
}

/** Druhy událostí osoby nabízené ve formuláři. */
export const PERSON_EVENT_KINDS = [
  "birth",
  "baptism",
  "confirmation",
  "death",
  "burial",
  "residence",
  "occupation",
  "education",
];

/**
 * Události, které má osoba nejvýš jednou; druhá se v nabídce nenabídne.
 * Sňatek ani rozvod mezi nimi nejsou: dvojice má v rodokmenu jen jeden svazek,
 * a když se rozvede a znovu vezme, zapisuje se obojí do něj.
 */
export const SINGLE_EVENT_KINDS = ["birth", "baptism", "confirmation", "death", "burial"];

/** Druhy událostí svazku. */
export const FAMILY_EVENT_KINDS = ["marriage", "divorce"];

/** Doplňující údaje nabízené k jednotlivým druhům událostí. */
export const EVENT_DETAILS: Record<string, string[]> = {
  birth: ["midwife"],
  baptism: ["godparent", "officiant"],
  confirmation: ["godparent", "officiant"],
  death: ["cause", "last_rites"],
  burial: ["officiant"],
  marriage: ["officiant", "witness"],
};

/** Osobní údaje a kontakty; mezi nimi mají místo vlastní údaje 1–5. */
const PERSONAL_ATTRIBUTES = ["citizenship", "nationality", "religion"];
const CONTACT_ATTRIBUTES = ["email", "phone", "web"];

/** Druhy dalších údajů v nabídce, v pořadí, v jakém jsou na kartě; `custom` = počet vlastních údajů. */
export const attributeKinds = (custom: number): string[] => [
  ...PERSONAL_ATTRIBUTES,
  ...Array.from({ length: custom }, (_, i) => `custom${i + 1}`),
  ...CONTACT_ATTRIBUTES,
];

/** Pevné pořadí dalších údajů, stejné jako v jádře (`ATTRIBUTE_ORDER` v `person_fields/mod.rs`). */
const ATTRIBUTE_ORDER = [...PERSONAL_ATTRIBUTES, "*", "custom1", "custom2", "custom3", "custom4", "custom5", ...CONTACT_ATTRIBUTES, "address"];
const attributeRank = (kind: string) => {
  const i = ATTRIBUTE_ORDER.indexOf(kind);
  return i >= 0 ? i : ATTRIBUTE_ORDER.indexOf("*");
};

/** Místo, na které se zařadí nový údaj: za poslední stejný, jinak podle pevného pořadí. */
export function attributePosition(attributes: { kind: string }[], kind: string): number {
  const rank = attributeRank(kind);
  const next = attributes.findIndex((a) => attributeRank(a.kind) > rank);
  return next < 0 ? attributes.length : next;
}

export const UNION_KINDS = ["married", "partners", "divorced"];

/** Ženská podoba příjmení pro předvyplnění (Novák → Nováková, Novotný → Novotná, Kurek → Kurková). */
export function femaleSurname(surname: string): string {
  const s = surname.trim();
  // přídavná jména na -í (Krejčí, Jarní) mají stejný tvar pro muže i ženy
  if (!s || /ová$|á$|í$/i.test(s)) return s;
  if (/ý$/.test(s)) return s.slice(0, -1) + "á";
  // pohyblivé e: Kurek → Kurková, Hájek → Hájková (krátká jako Bek beze změny)
  if (s.length > 4 && /ek$/.test(s)) return s.slice(0, -2) + "ková";
  if (/[aeě]$/i.test(s)) return s.slice(0, -1) + "ová";
  return s + "ová";
}

/**
 * Příjmení pro muže z příjmení příbuzného. Z ženského tvaru se mužský neodvozuje
 * (Kurková je Kurek, ne „Kurk“; Matušková je Matoušek i Matuška), proto vrátí prázdný
 * text: předvyplnit jde jen skutečné příjmení mužského příbuzného.
 */
export function maleSurname(surname: string): string {
  const s = surname.trim();
  return /á$/i.test(s) ? "" : s;
}
