// Klik na osobu, po kterém se obsah okna hned překreslí (strom, vějíř, karta, příbuzní).
// Druhý klik dvojkliku pak dopadne na jinou osobu, tlačítko nebo prázdné místo. Patří ale
// osobě z prvního kliku: okno ho zachytí dřív než prvek pod kurzorem. Jeden klik se provede
// hned, na případný druhý se nečeká.

/** Nejdelší doba mezi dvěma kliky dvojkliku (ms); obvyklé nastavení systému. */
export const DOUBLE_MS = 500;
/** O kolik se smí myš mezi kliky pohnout (px). */
export const DOUBLE_PX = 6;

/** Údaje kliku, podle kterých se pozná dvojklik (`detail` = pořadí kliku podle systému, 0 = klávesnice). */
export type ClickPoint = Pick<MouseEvent, "clientX" | "clientY" | "timeStamp" | "detail">;

/** Je `e` druhým klikem dvojkliku, který začal klikem `first`? Rozhoduje místo a doba, ne prvek pod kurzorem. */
export function isSecondClick(first: ClickPoint, e: ClickPoint): boolean {
  if (!first.detail || !e.detail) return false;
  if (Math.hypot(e.clientX - first.clientX, e.clientY - first.clientY) > DOUBLE_PX) return false;
  // systém může mít nastavenou delší dobu dvojkliku, pak ji pozná podle pořadí kliku
  return e.detail === 2 || e.timeStamp - first.timeStamp <= DOUBLE_MS;
}

let first: { at: ClickPoint; action?: () => void } | null = null;
/** Poslední klik byl druhý: událost dblclick, která po něm přijde, patří také k němu. */
let swallowed = false;

function stop(e: Event) {
  e.preventDefault();
  e.stopImmediatePropagation();
}

if (typeof window !== "undefined") {
  // druhé stisknutí nesmí přenést kurzor do políčka, které se pod myší mezitím objevilo
  window.addEventListener(
    "mousedown",
    (e) => {
      if (first && e.button === 0 && isSecondClick(first.at, e)) e.preventDefault();
    },
    true,
  );
  window.addEventListener(
    "click",
    (e) => {
      swallowed = !!first && isSecondClick(first.at, e);
      if (!swallowed) {
        first = null;
        return;
      }
      stop(e);
      // další rychlé kliky (trojklik) se už jen zahodí
      const action = first?.action;
      if (first) first.action = undefined;
      action?.();
    },
    true,
  );
  window.addEventListener(
    "dblclick",
    (e) => {
      if (swallowed) stop(e);
    },
    true,
  );
}

/**
 * Zapamatuje klik na osobu. Přijde-li hned po něm na stejném místě druhý, provede se `action`
 * (třeba otevření karty této osoby) a prvek pod kurzorem ho nedostane; bez `action` se jen zahodí.
 */
export function personClicked(e: MouseEvent, action?: () => void) {
  first = { at: { clientX: e.clientX, clientY: e.clientY, timeStamp: e.timeStamp, detail: e.detail }, action };
}
