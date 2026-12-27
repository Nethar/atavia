// Rozepsané úpravy před zavřením nebo výměnou rodokmenu a před koncem programu.
//
// Karta i okna úprav ukládají průběžně (karta po opuštění políčka, okna při zavření).
// Než se rodokmen zavře, vymění za jiný (Soubor › Nedávné, soubor z Finderu nebo Průzkumníka)
// nebo než program skončí, musí se rozepsané uložit ještě do původního rodokmenu.
// Pozdě odeslaná úprava by jinak skončila v novém rodokmenu u osoby se stejným číslem.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { savingNow, whileClosing, type Closes } from "$lib/features/closing/closing.svelte";

type Hook = () => unknown;

const hooks: Hook[] = [];
/** Pořadové číslo otevřeného rodokmenu; mění se s každou výměnou. */
let epoch = 0;
/** Právě se rodokmen vyměňuje: úpravy se neposílají. */
let switching = false;

/** Nejdéle tolik se čeká na okno, které nic neukládá, aby se zavírání nikdy nezaseklo. */
const HOOK_TIMEOUT_MS = 3000;

/** Vyprší, když se `HOOK_TIMEOUT_MS` v kuse nic neukládá; na běžící uložení a na odpověď
 *  uživatele (`trackSave`) se čeká. */
async function idle(done: () => boolean): Promise<void> {
  for (let ms = 0; ms < HOOK_TIMEOUT_MS && !done(); ms = savingNow() ? 0 : ms + 100) await new Promise((r) => setTimeout(r, 100));
}

/**
 * Zaregistruje uložení rozepsané úpravy (okno, karta …). Vrací funkci, která ho zase odebere.
 * Volá se od naposledy zaregistrovaného (nejvrchnější okno první).
 */
export function onLeave(fn: Hook): () => void {
  hooks.push(fn);
  return () => {
    const i = hooks.indexOf(fn);
    if (i >= 0) hooks.splice(i, 1);
  };
}

/** Číslo právě otevřeného rodokmenu (pro `canSave`). */
export function treeEpoch(): number {
  return epoch;
}

/** Smí úprava rozepsaná v rodokmenu `mine` jít do jádra? (Ne během výměny ani po ní.) */
export function canSave(mine: number): boolean {
  return !switching && mine === epoch;
}

/** Uloží všechno rozepsané: opustí políčko a zavře okna (každé si při zavření uloží své). */
export async function flushEdits(): Promise<void> {
  const el = document.activeElement;
  if (el instanceof HTMLElement) el.blur();
  // ukládání po opuštění políčka běží přes setTimeout
  await new Promise((r) => setTimeout(r));
  for (const fn of [...hooks].reverse()) {
    try {
      let done = false;
      await Promise.race([Promise.resolve().then(fn).finally(() => (done = true)), idle(() => done)]);
    } catch (e) {
      console.error("Uložení před zavřením", e);
    }
  }
}

/** Totéž před zavřením: co se uložit nepodaří, na to se program zeptá (features/closing). */
export function saveBeforeClosing(closes: Closes): Promise<void> {
  return whileClosing(closes, async () => {
    await flushEdits();
    // uložení, na které okno při zavření nečekalo
    while (savingNow()) await new Promise((r) => setTimeout(r, 50));
  });
}

/**
 * Výměna nebo zavření rodokmenu: nejdřív uloží rozepsané do původního, pak provede `change`.
 * Úpravy odeslané později (rozepsané v okně, které zůstalo otevřené) se do nového rodokmenu
 * nedostanou. Když se výměna nepovede, původní rodokmen zůstává a ukládá se dál.
 */
export async function switchTree<T>(change: () => Promise<T>): Promise<T> {
  await saveBeforeClosing("tree");
  switching = true;
  try {
    const result = await change();
    epoch++;
    return result;
  } finally {
    switching = false;
  }
}

/**
 * Zavření okna a konec programu: jádro je odloží a pošle `before-close`; okno uloží rozepsané
 * a ohlásí `close_ready` (neodpoví-li, jádro program po chvíli ukončí samo). Vrací odhlášení.
 */
export function handleClose(): () => void {
  let closing = false;
  const off = listen("before-close", async () => {
    if (closing) return;
    closing = true;
    try {
      await saveBeforeClosing("program");
    } finally {
      await invoke("close_ready").catch(() => null);
    }
  });
  return () => {
    off.then((f) => f()).catch(() => null);
  };
}
