// Údaje osoby pro formulář na kartě a pro okno Události nad stromem.
import { cardToData, emptyEvent } from "./edit";
import { lifeOrder } from "./eventOrder";
import type { PersonCard, PersonData } from "./types";

/** Údaje do formuláře: narození a úmrtí mají vždy své řádky (prázdné se neukládají). */
export function cardForm(card: PersonCard): PersonData {
  const data = cardToData(card);
  const missing = ["birth", "death"].filter((kind) => !data.events.some((e) => e.kind === kind));
  data.events = lifeOrder([...data.events, ...missing.map(emptyEvent)]);
  return data;
}
