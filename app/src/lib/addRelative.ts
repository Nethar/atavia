// Přidání rodiče, partnera nebo dítěte k osobě: jaký vztah, nadpis okna a předvyplněná
// nová osoba (pohlaví, příjmení podle pravidel z nastavení). Používá karta osoby i strom.
import { t } from "$lib/i18n";
import { tx as parentsTx } from "./features/child-relation/texts";
import { newPersonForm } from "./cardForm";
import { surnamePrefill } from "./features/surname-rules/rules";
import type { ParentFamily, PersonCard, PersonData, Relative, Sex, Union } from "./types";

export type AddAction = "parent" | "partner" | "child";

export interface AddRequest {
  relative: Relative;
  title: string;
  initial: PersonData;
}

const primaryName = (card: PersonCard) => card.names.find((n) => n.kind === "Primary") ?? card.names[0];

/** Příjmení, se kterým se osoba narodila (rodné, jinak hlavní). */
export function ownBirthSurname(card: PersonCard): string {
  return card.names.find((n) => n.kind === "Birth" && n.surname)?.surname ?? primaryName(card)?.surname ?? "";
}

/** Příjmení po otci pro rodiče a sourozence (tvar podle pohlaví doplní surnamePrefill). */
export function familySurname(card: PersonCard): string {
  const father = card.parents[0]?.father;
  if (card.person.sex === "Male") return ownBirthSurname(card);
  return father?.surname || father?.birth_surname || ownBirthSurname(card);
}

/** Příjmení dítěte: po otci, u matky po partnerovi ze svazku. */
export function childSurname(card: PersonCard, u: Union | null): string {
  const own = primaryName(card)?.surname ?? "";
  if (card.person.sex === "Male") return own;
  const father = u?.partner?.sex === "Male" ? u.partner : null;
  return father?.surname || father?.birth_surname || own;
}

/** Přidává se rodič (první, do dané rodiny, nebo z dalších rodičů)? */
export const isParent = (r: Relative) => r === "parent" || r === "other_parents" || (typeof r === "object" && "parent_in" in r);

/** Který vlastní rodič v rodině chybí, i když je na jeho místě jiný (adoptivní otec vedle vlastní matky). */
export function missingOwnParent(fam: ParentFamily | null): Sex | null {
  if (!fam?.father || !fam.mother || fam.father_relation === fam.mother_relation) return null;
  if (fam.mother_relation === "birth") return "Male";
  return fam.father_relation === "birth" ? "Female" : null;
}

/**
 * Rodina, u které karta nabídne vlastního otce nebo „vlastní otec neznámý“: jeho místo zabírá
 * adoptivní, nevlastní nebo pěstoun. U vlastního nebo nevyplněného otce žádná (`null`).
 */
export function ownFatherSpot(parents: ParentFamily[]): number | null {
  const own = parents.find((f) => f.relation === "birth");
  if (own) return missingOwnParent(own) === "Male" ? own.family_id : null;
  return parents[0]?.family_id ?? null;
}

/** Žádost o nového příbuzného s předvyplněnou osobou. */
export function addRequest(relative: Relative, title: string, sex: Sex | null, surname = ""): AddRequest {
  const who = isParent(relative) ? "parent" : relative === "partner" ? "partner" : "child";
  return { relative, title, initial: newPersonForm(sex, surnamePrefill(surname, sex, who), who === "child") };
}

/** Rodič (nejdřív otec, pak matka), partner nebo dítě; text chyby, když to nejde. */
export function relativeRequest(card: PersonCard, action: AddAction): AddRequest | string {
  if (card.locked) return t().card.lockedTitle;
  const sex = card.person.sex;
  if (action === "parent") {
    // jen adoptivní, nevlastní nebo pěstounští rodiče: přidávají se vlastní
    const fam = card.parents.find((f) => f.relation === "birth");
    if (!fam && card.parents.length) return addRequest("other_parents", t().card.addFather, "Male", familySurname(card));
    // vedle vlastní matky je třeba otčím: přidává se ten vlastní (a naopak)
    const missing = missingOwnParent(fam ?? null);
    if (missing) return addRequest("other_parents", missing === "Male" ? parentsTx().addOwnFather : t().card.addMother, missing);
    if (!fam?.father) return addRequest("parent", t().card.addFather, "Male", familySurname(card));
    if (!fam.mother) return addRequest("parent", t().card.addMother, "Female", familySurname(card));
    return t().personMenu.hasParents;
  }
  if (action === "partner") {
    return addRequest("partner", t().card.addPartner, sex === "Male" ? "Female" : sex === "Female" ? "Male" : null, primaryName(card)?.surname ?? "");
  }
  const u = card.unions.length === 1 ? card.unions[0] : null;
  return addRequest({ child: { family: u?.family_id ?? null } }, t().card.addChild, null, childSurname(card, u));
}
