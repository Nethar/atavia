// Popis neuložené změny osoby pro okno při zavírání.
import { t } from "$lib/i18n";
import { attributeLabel, displayName, eventLabel } from "$lib/labels";
import type { PersonData, PersonRef } from "$lib/types";
import type { Unsaved } from "./closing.svelte";
import { describeChanges } from "./describe";
import { tx } from "./texts";

export function personChange(person: PersonRef, before: PersonData | null | "", after: PersonData): Unsaved {
  const e = t().editor;
  const lines = before
    ? describeChanges(before, after, {
        given: e.given,
        surname: e.surname,
        birthSurname: e.nameBirth,
        prefix: e.prefixTitle,
        suffix: e.suffixTitle,
        otherName: tx().otherName,
        sex: e.sex,
        living: e.living,
        locked: e.locked,
        notes: e.notes,
        place: e.place.toLocaleLowerCase(),
        description: tx().description,
        event: eventLabel,
        attribute: (kind) => attributeLabel(kind, null),
        other: tx().otherData,
        more: tx().more,
      })
    : [];
  return { title: displayName(person), lines };
}
