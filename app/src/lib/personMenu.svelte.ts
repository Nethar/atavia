// Nabídka akcí s osobou na pravém tlačítku. Je všude stejná: v seznamu osob, u příbuzných
// na kartě, ve výsledcích hledání … Hlavní okno ji vykreslí (+page.svelte) a akce, které
// patří kartě osoby (přidat příbuzného, smazat), jí předá přes `cardRequest`.

import type { MenuItem } from "./ContextMenu.svelte";

/** Akce, kterou provede karta osoby, až se osoba ukáže. */
export type CardAction = "parent" | "partner" | "child" | "delete" | "edit";

export const personMenu = $state<{
  /** Otevřená nabídka: kde a pro koho. */
  open: { x: number; y: number; id: number; extra: MenuItem[] } | null;
  /** Akce čekající na kartu osoby. */
  request: { id: number; action: CardAction } | null;
}>({ open: null, request: null });

/** Obsluha pravého tlačítka na osobě; `extra` jsou položky navíc na konci (u rodiče na kartě). */
export function openPersonMenu(e: MouseEvent, id: number, extra: MenuItem[] = []) {
  e.preventDefault();
  e.stopPropagation();
  personMenu.open = { x: e.clientX, y: e.clientY, id, extra };
}
