// Klik na osobu, po kterém se obsah okna hned překreslí (strom, vějíř, karta, příbuzní).
// Druhý klik dvojkliku pak dopadne na jinou osobu, tlačítko nebo prázdné místo. Patří ale
// osobě z prvního kliku: okno ho zachytí dřív než prvek pod kurzorem. Kde by překreslení při
// dvojkliku mátlo (strom, vějíř), počká jeden klik myší krátkou chvíli, jestli nepřijde druhý.

/** Nejdelší doba mezi dvěma kliky dvojkliku (ms); obvyklé nastavení systému. */
export const DOUBLE_MS = 500;
/** Jak dlouho čeká jeden klik myší, než se strom překreslí (ms). */
export const SINGLE_WAIT_MS = 250;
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

/** Jeden klik, který ještě čeká, jestli nepřijde druhý. */
let waiting: { run: () => void; timer: ReturnType<typeof setTimeout> | undefined } | null = null;
/** Čím se naposledy kliklo: dotyk a pero nečekají. */
let pointer = "mouse";

/** Zahodí čekající klik (dvojklik, zavření stromu). */
export function cancelWaiting() {
  clearTimeout(waiting?.timer);
  waiting = null;
}
/** Provede čekající klik hned. */
function flushWaiting() {
  const run = waiting?.run;
  cancelWaiting();
  run?.();
}

function stop(e: Event) {
  e.preventDefault();
  e.stopImmediatePropagation();
}

if (typeof window !== "undefined") {
  window.addEventListener("pointerdown", (e) => (pointer = e.pointerType), true);
  // druhé stisknutí nesmí přenést kurzor do políčka, které se pod myší mezitím objevilo
  window.addEventListener(
    "mousedown",
    (e) => {
      if (!first || e.button !== 0 || !isSecondClick(first.at, e)) return;
      e.preventDefault();
      // tlačítko je podruhé dole: na jeho puštění se počká, ať to trvá jakkoli dlouho
      clearTimeout(waiting?.timer);
    },
    true,
  );
  window.addEventListener(
    "mouseup",
    () => {
      // nebyl-li to dvojklik (myš se mezitím posunula), platí první klik
      if (waiting) {
        clearTimeout(waiting.timer);
        waiting.timer = setTimeout(flushWaiting, SINGLE_WAIT_MS);
      }
    },
    true,
  );
  window.addEventListener(
    "click",
    (e) => {
      swallowed = !!first && isSecondClick(first.at, e);
      if (!swallowed) {
        first = null;
        // klik jinam: předchozí osoba se vybere hned, aby kliky platily ve svém pořadí
        flushWaiting();
        return;
      }
      stop(e);
      cancelWaiting();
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

/**
 * Klik na osobu ve stromu: `single` strom přenese, `double` otevře kartu. Klik myší s `single`
 * chvíli počká, aby se strom při dvojkliku vůbec nepřekreslil; klávesnice, dotyk a pero nečekají.
 */
export function clickOrDouble(e: MouseEvent, single: () => void, double: () => void) {
  cancelWaiting();
  personClicked(e, double);
  if (e.detail === 0 || pointer !== "mouse") single();
  else waiting = { run: single, timer: setTimeout(flushWaiting, SINGLE_WAIT_MS) };
}
