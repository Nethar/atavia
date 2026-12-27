// Úpravy rodičů, partnerů a dětí, které by změnily i někoho dalšího (sourozence,
// děti svazku): program se zeptá, komu se mají týkat. Rodiče jsou v Atavii společná
// rodina sourozenců; v Ancestry 1 měl rodiče každý zvlášť, proto musí jít změnit
// i jen jedné osobě. Bez dalších dotčených osob se neptá.
import { t } from "$lib/i18n";
import { chooseScope, names } from "./scopeQuestion.svelte";
import type { ParentFamily, PersonCard, PersonRef, PersonSummary, Relative, RelativeSource, Union } from "./types";

type Call = { cmd: string; args: Record<string, unknown> } | null;

/** Sourozenci zapsaní ve stejné rodině: jen jich se změna rodičů dotkne také. */
const sharing = (fam: ParentFamily) => fam.siblings.filter((s) => !(s.id in fam.sibling_families));

/** ✕ u otce nebo matky na kartě dítěte. */
export async function removeParent(child: PersonRef, fam: ParentFamily, parent: PersonRef): Promise<Call> {
  const all: Call = { cmd: "remove_partner", args: { family: fam.family_id, person: parent.id } };
  const siblings = sharing(fam);
  if (!siblings.length) return all;
  const c = await chooseScope({
    title: t().scope.removeParentTitle,
    text: `${parent.name}. ${t().scope.shared(names(siblings))}`,
    options: [{ label: t().scope.onlyThis(child.name) }, { label: t().scope.withSiblings(child.name) }],
  });
  if (c === null) return null;
  return c === 0 ? { cmd: "remove_parent_of", args: { child: child.id, family: fam.family_id, parent: parent.id } } : all;
}

/**
 * Přidání rodiče osobě, která má sourozence: jen jí (`true`), i sourozencům (`false`),
 * nebo zrušeno (`null`). U ostatních vztahů a u dalších rodičů se neptá.
 */
export async function parentAlone(card: PersonCard, relative: Relative, parentName: string): Promise<boolean | null> {
  const fam =
    relative === "parent"
      ? card.parents[0]
      : typeof relative === "object" && "parent_in" in relative
        ? card.parents.find((f) => f.family_id === relative.parent_in.family)
        : undefined;
  const siblings = fam ? sharing(fam) : [];
  if (!siblings.length) return false;
  const child = card.person.name;
  const c = await chooseScope({
    title: t().scope.addParentTitle,
    text: `${parentName}. ${t().scope.shared(names(siblings))}`,
    options: [{ label: t().scope.onlyThis(child) }, { label: t().scope.withSiblings(child) }],
  });
  return c === null ? null : c === 0;
}

/**
 * Výměna partnera ve svazku s dětmi: nový partner i rodičem dětí (`true`), nebo jen
 * nový svazek a děti zůstanou s dosavadním partnerem (`false`); `null` = zrušeno.
 */
export async function partnerForChildren(children: PersonRef[]): Promise<boolean | null> {
  if (!children.length) return true;
  const c = await chooseScope({
    title: t().scope.changePartnerTitle,
    text: t().scope.children(names(children)),
    options: [{ label: t().scope.newPartnerParent }, { label: t().scope.newPartnerOnly }],
  });
  return c === null ? null : c === 0;
}

/** ✕ u partnera ve svazku s dětmi: děti o tohoto rodiče přijdou, proto se zeptá. */
export async function removePartner(u: Union, partner: PersonRef): Promise<Call> {
  const call: Call = { cmd: "remove_partner", args: { family: u.family_id, person: partner.id } };
  if (!u.children.length) return call;
  const c = await chooseScope({
    title: t().scope.removePartnerTitle,
    text: t().scope.removePartnerText(partner.name, names(u.children)),
    options: [{ label: t().scope.removePartnerOk }],
  });
  return c === null ? null : call;
}

/**
 * ✕ u dítěte svazku nebo u sourozence: od obou rodičů, nebo jen od jednoho
 * (druhý rodič dítěti zůstane). S jedním rodičem se neptá.
 */
export async function removeChild(family: number, child: PersonRef, parents: (PersonRef | null)[]): Promise<Call> {
  const both: Call = { cmd: "remove_child", args: { family, child: child.id } };
  const known = parents.filter((x): x is PersonRef => !!x);
  if (known.length < 2) return both;
  const c = await chooseScope({
    title: t().scope.removeChildTitle,
    text: t().scope.removeChildText(child.name),
    options: [{ label: t().scope.fromBoth }, ...known.map((x) => ({ label: t().scope.fromOnly(x.name) }))],
  });
  if (c === null) return null;
  return c === 0 ? both : { cmd: "remove_parent_of", args: { child: child.id, family, parent: known[c - 1].id } };
}

/** Jméno připojované osoby (z rodokmenu, nebo nově zapsané) do otázky. */
export function sourceName(source: RelativeSource, people: PersonSummary[]): string {
  const join = (given: string, surname: string) => [given, surname].filter(Boolean).join(" ");
  if ("existing" in source) {
    const p = people.find((x) => x.id === source.existing);
    return p ? join(p.given, p.surname) : "";
  }
  const n = source.new.names.find((x) => x.kind === "Primary") ?? source.new.names[0];
  return n ? join(n.given, n.surname) : "";
}
