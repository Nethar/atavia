// Žádost z pruhů Pokrytí: otevřít přehled Co mi chybí jen s předky, kteří chybí v daných generacích.
export interface MissingFilter {
  person: number;
  from: number;
  /** Poslední generace; `null` = i všechny starší. */
  to: number | null;
}
/** Hlavní okno po nastavení otevře přehled, přehled si žádost převezme a smaže. */
export const missingRequest = $state<{ filter: MissingFilter | null }>({ filter: null });
