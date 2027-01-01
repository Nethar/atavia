// Nápověda na webu a výběr kapitoly podle toho, co je právě otevřené.
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { toCzech } from "$lib/i18n";
import { webPage } from "$lib/webPage";
import { helpAnchors } from "./texts";

/** Kapitola nápovědy k otevřenému oknu, kartě, stromu nebo úvodní obrazovce. */
export function helpAnchor(doc: Document = document): string {
  const dialogs = doc.querySelectorAll<HTMLElement>("[aria-modal]");
  // přehledy v levém sloupci (hledání, kontrola, výročí …) nejsou okna, ale mají titulek stejně
  const top = dialogs[dialogs.length - 1] ?? doc.querySelector<HTMLElement>("[data-panel]");
  if (top) {
    // okno se záložkami řekne kapitolu samo podle té otevřené
    const own = top.querySelector<HTMLElement>("[data-help]")?.dataset.help;
    if (own) return own;
    // kapitoly se párují podle českých titulků; v jiném jazyce se titulek převede zpět
    const title = toCzech(top.getAttribute("aria-label") ?? "");
    return helpAnchors.find(([prefix]) => title.startsWith(prefix))?.[1] ?? "";
  }
  if (!doc.querySelector(".main")) return "otevreni";
  // ručně upravený strom (Moje stromy) má vlastní kapitolu, automatický strom svou
  if (doc.querySelector(".views")) return "zobrazeni";
  if (doc.querySelector("[data-side-bar] [data-view=tree].on")) return "stromy";
  return "karta";
}

export function helpUrl(anchor: string): string {
  return webPage(anchor ? `napoveda.html#${anchor}` : "napoveda.html");
}

/** Otevře nápovědu v prohlížeči (k aktuálnímu oknu, není-li kapitola zadaná). */
export function openHelp(anchor = helpAnchor()) {
  const url = helpUrl(anchor);
  // testy ovládání si adresu jen poznamenají, prohlížeč neotevírají
  const w = window as unknown as { __helpOpened?: string[] };
  if (w.__helpOpened) {
    w.__helpOpened.push(url);
    return;
  }
  openUrl(url).catch(() => null);
}

const TIPS_KEY = "tipsAtStart";
const TIP_INDEX_KEY = "tipIndex";
const TIP_DAY_KEY = "tipShownOn";

export function tipsAtStart(): boolean {
  return localStorage.getItem(TIPS_KEY) !== "false";
}

export function setTipsAtStart(on: boolean) {
  localStorage.setItem(TIPS_KEY, on ? "true" : "false");
}

/** Další tip v pořadí (každý tip jednou, pak znovu od začátku). */
export function nextTipIndex(count: number): number {
  const last = Number(localStorage.getItem(TIP_INDEX_KEY) ?? "-1");
  const next = Number.isFinite(last) ? (last + 1) % count : 0;
  localStorage.setItem(TIP_INDEX_KEY, String(next));
  return next;
}

/** Ukázat tip při spuštění? Jen jednou za den, je-li zapnutý, a ne v testech ovládání. */
export async function shouldShowTipAtStart(): Promise<boolean> {
  if (!tipsAtStart() || (await invoke<boolean>("automated_test").catch(() => false))) return false;
  if (localStorage.getItem(TIP_DAY_KEY) === today()) return false;
  skipTipToday();
  return true;
}

const today = () => new Date().toISOString().slice(0, 10);

/** Dnes už tip při spuštění neukazovat. */
export function skipTipToday() {
  localStorage.setItem(TIP_DAY_KEY, today());
}
