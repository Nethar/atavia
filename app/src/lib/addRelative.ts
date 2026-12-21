// Přidání rodiče, partnera nebo dítěte k osobě: jaký vztah, nadpis okna a předvyplněná
// nová osoba (pohlaví, příjmení podle pravidel z nastavení). Používá karta osoby i strom.
import { t } from "$lib/i18n";
import { newPersonData } from "./edit";
import { surnamePrefill } from "./features/surname-rules/rules";
import type { PersonCard, PersonData, Relative, Sex, Union } from "./types";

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
  return father?.name.split(" ").slice(1).join(" ") || ownBirthSurname(card);
}

/** Příjmení dítěte: po otci, u matky po partnerovi ze svazku. */
export function childSurname(card: PersonCard, u: Union | null): string {
  const own = primaryName(card)?.surname ?? "";
  if (card.person.sex === "Male") return own;
  const partnerName = u?.partner?.sex === "Male" ? u.partner.name.split(" ").slice(1).join(" ") : "";
  return partnerName || own;
}

/** Přidává se rodič (první, do dané rodiny, nebo z dalších rodičů)? */
export const isParent = (r: Relative) => r === "parent" || r === "other_parents" || (typeof r === "object" && "parent_in" in r);

/** Žádost o nového příbuzného s předvyplněnou osobou. */
export function addRequest(relative: Relative, title: string, sex: Sex | null, surname = ""): AddRequest {
  const who = isParent(relative) ? "parent" : relative === "partner" ? "partner" : "child";
  return { relative, title, initial: newPersonData(sex, surnamePrefill(surname, sex, who)) };
}

/** Rodič (nejdřív otec, pak matka), partner nebo dítě; text chyby, když to nejde. */
export function relativeRequest(card: PersonCard, action: AddAction): AddRequest | string {
  if (card.locked) return t().card.lockedTitle;
  const sex = card.person.sex;
  if (action === "parent") {
    // jen adoptivní, nevlastní nebo pěstounští rodiče: přidávají se vlastní
    const fam = card.parents.find((f) => f.relation === "birth");
    if (!fam && card.parents.length) return addRequest("other_parents", t().card.addFather, "Male", familySurname(card));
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
