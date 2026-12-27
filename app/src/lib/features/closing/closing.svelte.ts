// Ukládání rozepsaných změn před zavřením programu nebo rodokmenu.
//
// Když soubor rodokmenu zrovna drží záloha nebo jiný program, zkouší se změna uložit několik
// sekund znovu. Pokud to pořád nejde, nic se potichu nezahodí: okno ukáže, co uložené není
// a proč, a zeptá se, jestli to zkusit znovu, nebo pokračovat bez uložení.
import { mount } from "svelte";
import { invoke } from "@tauri-apps/api/core";
import type { UiError } from "$lib/types";
import { errorText } from "$lib/util";

/** Neuložená změna: koho nebo čeho se týká a co přesně se změnilo. */
export interface Unsaved {
  title: string;
  lines: string[];
}

/** Co se zavírá (podle toho se jmenuje tlačítko). */
export type Closes = "program" | "tree";

export const closing = $state({
  on: false,
  closes: "program" as Closes,
  /** Ukládání trvá déle, okno ukáže, na co se čeká. */
  slow: false,
  /** Změna, kterou se uložit nepodařilo; okno se ptá. */
  failed: null as (Unsaved & { reason: string; at: Date }) | null,
  /** Zkouší se to znovu na žádost uživatele. */
  retrying: false,
  /** Právě se to na druhý pokus povedlo. */
  done: false,
});

/** Jak dlouho se zkouší samo, než se program zeptá, a jak často. */
const AUTO_MS = 6000;
const PAUSE_MS = 400;
const SLOW_MS = 600;
const DONE_MS = 900;

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

let running = 0;
/** Uživatel zvolil pokračovat bez uložení, dál už se neptá. */
let discarded = false;
let answer: ((again: boolean) => void) | null = null;

/** Ukládá se právě něco (nebo se čeká na odpověď uživatele)? */
export const savingNow = () => running > 0;

export function decide(again: boolean) {
  answer?.(again);
  answer = null;
}

/** Zkouší uložit, dokud je soubor jen zaneprázdněný a nevyprší čas. */
async function attempt<T>(call: () => Promise<T>): Promise<T> {
  const until = Date.now() + AUTO_MS;
  for (;;) {
    try {
      return await call();
    } catch (e) {
      if ((e as UiError | null)?.code !== "busy" || discarded || Date.now() > until) throw e;
      await sleep(PAUSE_MS);
    }
  }
}

/**
 * Uložení úpravy (`call`), které se při zavírání nesmí potichu ztratit. Mimo zavírání se jen
 * provede a chybu ukáže volající. `what` popíše změnu, až když je potřeba.
 */
export async function trackSave<T>(what: () => Unsaved, call: () => Promise<T>): Promise<T> {
  running++;
  try {
    try {
      return await call();
    } catch (e) {
      if (!closing.on || discarded) throw e;
    }
    for (;;) {
      try {
        const result = await attempt(call);
        if (closing.failed) {
          closing.done = true;
          await sleep(DONE_MS);
        }
        return result;
      } catch (e) {
        if (discarded) throw e;
        closing.failed = { ...what(), reason: errorText(e), at: new Date() };
        closing.retrying = false;
        report();
        const again = await new Promise<boolean>((r) => (answer = r));
        if (!again) {
          discarded = true;
          throw e;
        }
        closing.retrying = true;
        report();
      } finally {
        if (closing.done || discarded) Object.assign(closing, { failed: null, retrying: false, done: false });
      }
    }
  } finally {
    running--;
  }
}

/** Dá jádru vědět, že okno ještě ukládá, nebo se ptá (jinak by program za chvíli skončil sám). */
function report() {
  const asking = closing.failed !== null && !closing.retrying;
  invoke("closing_save", { step: asking ? "asking" : "alive" }).catch(() => null);
}

let shown = false;

/** Uloží rozepsané (`flush`) a hlídá, aby se nic neztratilo bez vědomí uživatele. */
export async function whileClosing(closes: Closes, flush: () => Promise<void>): Promise<void> {
  if (closing.on) return flush();
  Object.assign(closing, { on: true, closes, slow: false, failed: null, retrying: false, done: false });
  discarded = false;
  if (!shown) {
    shown = true;
    const { default: ClosingWindow } = await import("./ClosingWindow.svelte");
    mount(ClosingWindow, { target: document.body });
  }
  await invoke("closing_save", { step: "start" }).catch(() => null);
  const slow = setTimeout(() => (closing.slow = true), SLOW_MS);
  const alive = setInterval(report, 1000);
  try {
    await flush();
  } finally {
    clearTimeout(slow);
    clearInterval(alive);
    Object.assign(closing, { on: false, slow: false, failed: null, retrying: false, done: false });
    await invoke("closing_save", { step: "end" }).catch(() => null);
  }
}
