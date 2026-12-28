// @ts-nocheck: vnitřní modul Svelte nemá typy
// Vykreslovací funkce Svelte pro komponenty programu; vite.config.js sem přesměruje jejich import.
// Liší se jen seznamy: opakovaná položka seznam nezastaví (uniqueKeys.ts), jen se zapíše
// do posledních akcí v popisu chyby.
import * as svelte from "svelte/internal/client";
import { note } from "./log";
import { uniqueKeys } from "./uniqueKeys";

export * from "svelte/internal/client";

export function each(node, flags, getCollection, getKey, ...rest) {
  if (getKey === svelte.index) return svelte.each(node, flags, getCollection, getKey, ...rest);
  const repeated = () => {
    // komponenta ve stopě často chybí (vykresluje se později), seznam se pozná podle zápisu klíče
    const text = `dvakrát stejná položka v seznamu s klíčem ${String(getKey).replace(/\s+/g, " ").slice(0, 80)}`;
    console.error(text);
    note(text);
  };
  return svelte.each(node, flags, getCollection, uniqueKeys(getKey, repeated), ...rest);
}
