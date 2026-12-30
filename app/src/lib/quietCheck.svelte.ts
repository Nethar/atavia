// Klidná kontrola formuláře: rozepsaný údaj se nekontroluje (než se dopíše, je vždy „špatně“),
// upozornění se přepočítají až po opuštění políčka. Po výběru, zaškrtnutí nebo tlačítku hned.
// Když upozornění přibude nebo zmizí, políčko, ve kterém uživatel je, zůstane na obrazovce na místě.
import { tick } from "svelte";
import { on } from "svelte/events";
import type { Warning } from "./types";

/** Políčko, do kterého se píše (ne zaškrtávátko nebo tlačítko). */
function isTextField(el: EventTarget | null): boolean {
  if (el instanceof HTMLTextAreaElement) return true;
  return el instanceof HTMLInputElement && !["checkbox", "radio", "button", "file"].includes(el.type);
}

/** Nejbližší předek, který jde svisle posouvat. */
function scrollerOf(el: HTMLElement): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(p).overflowY)) return p;
  }
  return null;
}

/** Provede změnu a posune okno tak, aby `anchor` zůstal na obrazovce tam, kde byl. */
async function keepInPlace(anchor: HTMLElement | null, change: () => void) {
  const scroller = anchor?.isConnected ? scrollerOf(anchor) : null;
  if (!anchor || !scroller) return change();
  const top = anchor.getBoundingClientRect().top;
  // vlastní ukotvení prohlížeče (WebView2) by se s posunem sečetlo
  const own = scroller.style.overflowAnchor;
  scroller.style.overflowAnchor = "none";
  change();
  await tick();
  // Když se nic nepohnulo, na posun se nesahá: i přiřazení téže hodnoty zastaví plynulé posouvání
  // (návrat karty nahoru po kliknutí na proužek se jménem by skončil v půlce).
  const moved = anchor.isConnected ? anchor.getBoundingClientRect().top - top : 0;
  if (Math.abs(moved) >= 0.5) scroller.scrollTop += moved;
  requestAnimationFrame(() => (scroller.style.overflowAnchor = own));
}

/**
 * Upozornění k údajům formuláře. `snapshot` vrací údaje ke kontrole (sleduje jejich změny),
 * `check` je zkontroluje v jádru. Akce `watch` patří na obal formuláře.
 */
export function createQuietCheck<T>(snapshot: () => T, check: (data: T) => Promise<Warning[]> | undefined) {
  let warnings = $state<Warning[]>([]);
  let typing = $state(false);
  /** Políčko, ve kterém uživatel je nebo naposledy byl. */
  let field: HTMLElement | null = null;

  $effect(() => {
    const data = snapshot();
    if (typing) return;
    let current = true;
    const timer = setTimeout(async () => {
      const found = (await check(data)?.catch(() => [])) ?? [];
      if (current) await keepInPlace(field, () => (warnings = found));
    }, 300);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  return {
    get warnings() {
      return warnings;
    },
    /** Uživatel právě píše do některého políčka. */
    get typing() {
      return typing;
    },
    watch(node: HTMLElement) {
      const input = (e: Event) => {
        if (isTextField(e.target)) typing = true;
      };
      const done = () => (typing = false);
      const focus = (e: FocusEvent) => (field = e.target as HTMLElement);
      // `on` ze Svelte, ne addEventListener: Chromium (Windows) pošle focusout už při odebrání políčka
      // ze stránky, tedy uprostřed překreslení, a zápis stavu by tam skončil chybou.
      const off = [on(node, "input", input), on(node, "change", done), on(node, "focusout", done), on(node, "focusin", focus)];
      return {
        destroy() {
          for (const stop of off) stop();
        },
      };
    },
  };
}
