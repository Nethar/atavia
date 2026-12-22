// Druh svazku v okně „Svazek“: dokud ho uživatel nevybere sám, řídí se zapsanou svatbou.
import type { EventData } from "$lib/types";

const filled = (events: EventData[], kind: string) =>
  events.some((e) => e.kind === kind && !!(e.date.trim() || e.place.trim()));

/** Je u svazku zapsané datum nebo místo svatby? */
export const hasWedding = (events: EventData[]) => filled(events, "marriage");

/**
 * Druh svazku podle událostí. Mění se jen u partnerů, kteří svatbu dosud zapsanou neměli
 * (`hadWedding` při otevření okna); po vymazání svatby jsou z nich zase partneři.
 * Je-li zapsaný i rozvod, jde o rozvedené manželství, stejně jako při načtení GEDCOMu.
 */
export function unionKind(original: string, hadWedding: boolean, events: EventData[]): string {
  if (original !== "partners" || hadWedding || !hasWedding(events)) return original;
  return filled(events, "divorce") ? "divorced" : "married";
}
