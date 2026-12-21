// Bublina nad odkazem na osobu (čipy příbuzných, mini strom, cesta): na prvním řádku celé
// jméno i s druhým příjmením a daty, aby bylo vidět i jméno, které se do čipu nevešlo.
import { displayName, lifespan, secondSurname } from "./labels";
import type { PersonRef } from "./types";

/** Celé jméno osoby i s druhým příjmením („Marie Rambousková provd. Doležalová“). */
export function fullPersonName(p: PersonRef): string {
  return [displayName(p), secondSurname(p)].filter(Boolean).join(" ");
}

/** Text bubliny: celé jméno, data života a další řádky (štítky, „Přejít na kartu osoby“). */
export function personTitle(p: PersonRef, ...lines: (string | null | undefined | false)[]): string {
  return [fullPersonName(p), lifespan(p), ...lines].filter(Boolean).join("\n");
}
