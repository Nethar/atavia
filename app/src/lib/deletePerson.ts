// Smazání osoby: stejné z karty osoby i z nabídky pravého tlačítka ve stromu.
import { invoke } from "@tauri-apps/api/core";
import { ask } from "@tauri-apps/plugin-dialog";
import { announceDeleted } from "./deleted.svelte";
import { t } from "./i18n";
import type { Edited, PersonCard } from "./types";

/**
 * Smaže osobu a po použití změn ukáže oznámení „Smazáno … Zpět“. `apply` dostane změny
 * a blízkého příbuzného (otec, matka nebo partner), na kterého se přejde, když se není kam
 * vrátit v historii procházení. Chybu vyhodí volajícímu.
 */
export async function deleteCardPerson(card: PersonCard, apply: (edited: Edited<unknown>, near?: number) => void) {
  const name = card.person.name || t().common.noName;
  // uzamčenou osobu chrání potvrzení; jinak se smaže hned a vrátí se tlačítkem Zpět v oznámení
  if (card.locked) {
    const ok = await ask(t().card.deleteLockedQuestion(name), {
      title: t().card.deleteTitle,
      kind: "warning",
      okLabel: t().card.deleteOk,
      cancelLabel: t().card.keep,
    });
    if (!ok) return;
  }
  const near = card.parents[0]?.father?.id ?? card.parents[0]?.mother?.id ?? card.unions[0]?.partner?.id;
  const edited = await invoke<Edited<unknown>>("delete_person", { id: card.person.id });
  apply(edited, near);
  announceDeleted(name, edited);
}
