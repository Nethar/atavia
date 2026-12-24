// Údaje osoby pro formuláře: karta, okno Události nad stromem, okno Upravit a nová osoba.
import { cardToData, emptyEvent, newPersonData } from "./edit";
import { preparedFields } from "./features/card-edit/prefs.svelte";
import { prepareEvents } from "./eventDetails";
import { lifeOrder } from "./eventOrder";
import type { PersonCard, PersonData, Sex } from "./types";

/** U narození připraví křest a políčka pro kmotry (jde vypnout v Nastavení). */
function prepare(data: PersonData): PersonData {
  if (preparedFields()) data.events = prepareEvents(data.events, emptyEvent);
  return data;
}

/** Nová osoba do okna s tlačítkem Přidat. Rodič a partner (`baptism` = false) mají místo křtu jen
 *  odkaz „+ Křest“: ze zápisu dítěte nebo svatby se o nich ví hlavně bydliště a povolání, a ta by křest odsunul dolů. */
export function newPersonForm(sex: Sex | null = null, surname = "", baptism = true): PersonData {
  const data = newPersonData(sex, surname);
  return baptism ? prepare(data) : data;
}

/** Osoba do okna Upravit (úpravy na kartě vypnuté v Nastavení). */
export const editForm = (card: PersonCard) => prepare(cardToData(card));

/** Údaje do formuláře: narození a úmrtí mají vždy své řádky, u narození je
 *  připravený i křest s kmotry (prázdné se neukládají; křest se ukáže až s rozbaleným narozením). */
export function cardForm(card: PersonCard): PersonData {
  const data = cardToData(card);
  const missing = ["birth", "death"].filter((kind) => !data.events.some((e) => e.kind === kind));
  data.events = lifeOrder([...data.events, ...missing.map(emptyEvent)]);
  return prepare(data);
}
