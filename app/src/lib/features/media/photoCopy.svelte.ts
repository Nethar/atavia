// Pravé tlačítko na fotce z rodokmenu (v okně zápisu, na kartě, v seznamech …) nabídne
// „Kopírovat do schránky“. Nabídku vykreslí hlavní okno (+page.svelte) jen tam, kde fotka nemá
// vlastní; zkopíruje se vždy celá fotka v plné velikosti, i když je vidět jen výřez.
import { mediaUrl } from "$lib/labels";
import type { MenuItem } from "$lib/ContextMenu.svelte";
import { copyPhoto } from "./api";
import { vx } from "./viewerTexts";

/** Jak dopadlo kopírování; hlavní okno to ukáže dole. */
export const copyNotice = $state<{ text: string; n: number; busy: boolean }>({ text: "", n: 0, busy: false });

/** `busy` = kopírování ještě běží, oznámení zůstane až do dalšího. */
export function announce(text: string, busy = false) {
  copyNotice.busy = busy;
  copyNotice.text = text;
  copyNotice.n++;
}

/** Adresa fotky z rodokmenu pod ukazatelem, i pod rámečkem nebo popiskem, které jsou přes ni. */
export function photoAt(e: MouseEvent): string | null {
  const media = mediaUrl(0).split("?")[0].slice(0, -1);
  // fotky v okně nebo na stránce pod tím, na co se kliklo, se nepočítají
  const layer = (el: Element | null) => el?.closest("[aria-modal]") ?? null;
  const own = layer(e.target as Element);
  const photo = document
    .elementsFromPoint(e.clientX, e.clientY)
    .find((el): el is HTMLImageElement => el instanceof HTMLImageElement && el.src.startsWith(media) && layer(el) === own);
  return photo?.naturalWidth ? photo.src : null;
}

export function copyPhotoItem(url: string): MenuItem {
  return {
    label: vx().copy,
    action: async () => {
      announce(vx().copying, true);
      try {
        await copyPhoto(url);
        announce(vx().copied);
      } catch {
        announce(vx().copyFailed);
      }
    },
  };
}
