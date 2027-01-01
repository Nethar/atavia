// Popisek a hodnoty změněného údaje ve zvoleném jazyce.
import { t } from "$lib/i18n";
import { attributeLabel, detailLabel, eventLabel, unionLabel } from "$lib/labels";
import { tx as relationTx } from "$lib/features/child-relation/texts";
import { tx as placesTx } from "$lib/features/places/texts";
import { tx as searchTx } from "$lib/features/search-log/texts";
import { tx as sourcesTx } from "$lib/features/sources/texts";
import { tx as verifyTx } from "$lib/features/unverified/texts";
import type { ChangeItem } from "./history";
import { tx } from "./texts";

const low = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

function nameLabel(i: ChangeItem): string {
  const e = t().editor;
  const field = { given: e.given, surname: e.surname, prefix: e.prefixTitle, suffix: e.suffixTitle }[i.field ?? ""] ?? "";
  const kind = { birth: e.nameBirth, married: e.nameMarried, nickname: e.nameNickname }[i.kind ?? ""];
  if (!kind) return field;
  return i.field === "surname" || (i.kind === "nickname" && i.field === "given") ? kind : `${kind}, ${low(field)}`;
}

/** U povolání a vzdělání je popis samotný údaj, jinde poznámka k události. */
const ownText = (kind: string) => kind === "occupation" || kind === "education";

function eventField(i: ChangeItem): string {
  const event = eventLabel(i.kind ?? "");
  switch (i.field) {
    case "place":
      return `${event}, ${tx().place}`;
    case "description":
      return ownText(i.kind ?? "") ? event : `${event}, ${detailLabel("description")}`;
    case "unverified":
      return `${event}, ${verifyTx().mark}`;
    case "verify_note":
      return `${event}, ${low(verifyTx().what.replace(/\s*:$/, ""))}`;
    case "kind":
      return `${event}, ${tx().kind}`;
    default:
      return event;
  }
}

function sourceField(field: string): string {
  const s = sourcesTx();
  return (
    { title: tx().title, author: s.author, repository: s.repository, call_number: s.callNumber, volume: s.volume, url: s.url, note: s.note, page: tx().page }[field] ?? field
  );
}

/** Název údaje, například „Narození“ nebo „Křest, kmotr“. */
export function itemLabel(i: ChangeItem): string {
  const field = i.field ?? "";
  switch (i.what) {
    case "name":
      return nameLabel(i);
    case "person":
      return cap({ sex: t().editor.sex, living: t().editor.living, locked: t().editor.locked, father_unknown: t().card.fatherUnknown, portrait: tx().portrait }[field] ?? field);
    case "event":
      return eventField(i);
    case "detail":
      return `${eventLabel(i.kind ?? "")}, ${detailLabel(field, i.kind)}`;
    case "attribute":
      return attributeLabel(field, i.label || null);
    case "note":
      return field === "registry" ? t().editor.registry : t().editor.notes;
    case "parents":
      return tx().parents;
    case "partner":
      return tx().partner;
    case "union":
      return tx().union;
    case "relation":
      return i.label ? tx().withParent(i.label) : tx().relation;
    case "parent_unverified":
      return tx().unverifiedParent;
    case "citation": {
      const source = detailLabel("source");
      const where = i.kind ? `${eventLabel(i.kind)}, ${source}` : cap(source);
      return field ? `${where}${i.label ? ` ${i.label}` : ""}, ${low(sourceField(field))}` : where;
    }
    case "source":
      return sourceField(field);
    case "search":
      return i.label ? `${searchTx().title}: ${i.label}` : searchTx().title;
    case "group":
      return tx().group;
    case "media_link":
      return tx().file;
    case "media":
      return { title: tx().title, year: tx().year }[field] ?? cap(detailLabel("description"));
    case "place":
      return { name: tx().title, coords: placesTx().coords, other_name: tx().otherName }[field] ?? cap(detailLabel("description"));
    default:
      return field || i.what;
  }
}

/** Hodnota údaje pro zobrazení; kódy (pohlaví, zaškrtnutí, druh svazku) slovy. */
function shown(i: ChangeItem, v: string): string {
  if (i.what === "person") {
    if (i.field === "sex") return v === "M" ? t().editor.male : v === "F" ? t().editor.female : v;
    if (i.field !== "portrait") return low(v === "1" ? t().common.yes : t().common.no);
  }
  if (i.what === "event" && i.field === "unverified") return low(v ? t().common.yes : t().common.no);
  if (i.what === "event" && i.field === "kind") return eventLabel(v);
  if (i.what === "union") return unionLabel(v);
  if (i.what === "relation") return (relationTx().relations as Record<string, string>)[v] ?? v;
  if (i.what === "search" && i.field === "state") return (searchTx().states as Record<string, string>)[v] ?? v;
  return v;
}

/** Stará a nová hodnota; prázdná hodnota znamená jen, že údaj je (portrét, událost bez data). */
export function itemValues(i: ChangeItem): { old: string | null; new: string | null; note: string | null } {
  if (i.what === "event" && i.field === "unverified") return { old: shown(i, i.old ?? ""), new: shown(i, i.new ?? ""), note: null };
  if (i.what === "media_link" && !(i.old || i.new)) {
    return i.new === undefined ? { old: tx().unnamed, new: null, note: null } : { old: null, new: tx().unnamed, note: null };
  }
  if (!(i.old || i.new)) {
    const note = i.old !== undefined && i.new !== undefined ? tx().changed : i.new !== undefined ? tx().added : tx().removed;
    return { old: null, new: null, note };
  }
  return { old: i.old === undefined ? null : shown(i, i.old), new: i.new === undefined ? null : shown(i, i.new), note: null };
}
