// Výběr nejnovější aktualizace: program může zůstat otevřený, zatímco vyjde několik dalších verzí,
// a vydání `nightly` přitom starší soubory nahradí (stažení staré nabídky skončí chybou 404).
// Proto se před instalací vždy znovu zeptá na nejnovější verzi a hodinová kontrola běží dál
// i po nalezení aktualizace. Modul nemá závislosti, aby šel testovat samostatně.

/** Co je z aktualizace potřeba (splňuje ho `Update` z pluginu updater). */
export interface Offer {
  version: string;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- druh událostí stahování určuje plugin
  downloadAndInstall(onEvent?: (e: any) => void): Promise<unknown>;
}

/** Je verze `a` novější než `b`? Porovnává číselné části (2.0.170 > 2.0.169). */
export function isNewer(a: string, b: string): boolean {
  const pa = a.split(/[.+-]/).map((x) => parseInt(x, 10) || 0);
  const pb = b.split(/[.+-]/).map((x) => parseInt(x, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d) return d > 0;
  }
  return false;
}

/** Nová nabídka nahradí známou, jen když je novější (nebo žádná známá není). */
export function newerOffer<T extends Offer>(known: T | null, found: T | null): T | null {
  if (!found) return null;
  return !known || isNewer(found.version, known.version) ? found : null;
}

/** Chyba stažení, kdy soubor na serveru už není (starou verzi nahradila novější). */
export function isMissing(e: unknown): boolean {
  return /\b404\b|not found/i.test(String(e));
}

/**
 * Nainstaluje nejnovější aktualizaci: nejdřív se znovu zeptá (`check`), a když nic nenajde
 * nebo kontrola selže, použije známou nabídku. Když stažení skončí chybou 404, zeptá se ještě
 * jednou a zkusí nejnovější nabídku. Vrací nainstalovanou nabídku.
 */
export async function installNewest<T extends Offer>(
  known: T | null,
  check: () => Promise<T | null>,
  onEvent?: Parameters<T["downloadAndInstall"]>[0],
): Promise<T> {
  const fresh = await check().catch(() => null);
  let offer = fresh && (!known || !isNewer(known.version, fresh.version)) ? fresh : known;
  if (!offer) throw new Error("no update");
  try {
    await offer.downloadAndInstall(onEvent);
  } catch (e) {
    if (!isMissing(e)) throw e;
    const again = await check().catch(() => null);
    if (!again) throw e;
    offer = again;
    await offer.downloadAndInstall(onEvent);
  }
  return offer;
}
