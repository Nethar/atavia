// Klávesy v řádcích formulářů. Tabulátor chodí jen po políčkách a tlačítkách, která něco přidávají;
// křížky a ikony u políček přeskakuje (mají tabindex -1), proto na ně vedou zkratky:
//   Alt+Enter             ikona u políčka (kalendář, mapa, propojení s osobou): data-side
//   Mod+Shift+Backspace   odebere řádek, ve kterém je kurzor (i s Delete): data-row-remove
//   Alt+↑                 sbalí rozbalenou událost na kartě: data-row-collapse
// Řádky se do sebe vnořují (svědek v události); zkratku vyřídí nejbližší, který to tlačítko má.
import { tick } from "svelte";

const TABBABLE = "input:not([type=hidden]), select, textarea, button, a[href], [tabindex]";
const FIELD = "input, select, textarea";

/** Kam se dá v okně (nebo na stránce) dojít tabulátorem, v pořadí. */
function stops(root: ParentNode): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(TABBABLE)].filter((x) => x.tabIndex >= 0 && !x.matches(":disabled") && x.offsetParent !== null);
}

/** Ikona hned za políčkem (před dalším políčkem), nebo společná pro celý řádek. */
function sideButton(field: HTMLElement, row: HTMLElement): HTMLElement | null {
  for (let x = field.nextElementSibling; x && !x.matches(FIELD) && !x.querySelector(FIELD); x = x.nextElementSibling) {
    const button = x.matches("[data-side]") ? x : x.querySelector("[data-side]");
    if (button) return button as HTMLElement;
  }
  return row.querySelector<HTMLElement>("[data-side=row]");
}

/** Stiskne tlačítko, které řádek (nebo políčko s kurzorem) změní, a kurzor nechá na stejném místě pořadí. */
async function press(button: HTMLElement, row: HTMLElement) {
  const root = row.closest("[aria-modal]") ?? document;
  const at = stops(root).findIndex((x) => row.contains(x));
  button.click();
  await tick();
  const left = stops(root);
  left[Math.min(Math.max(at, 0), left.length - 1)]?.focus();
}

export function rowKeys(row: HTMLElement) {
  row.dataset.keyRow = "";
  /** Tlačítko tohoto řádku, ne řádku vnořeného. */
  const own = (selector: string) => [...row.querySelectorAll<HTMLElement>(selector)].find((x) => x.closest("[data-key-row]") === row);

  function onKey(e: KeyboardEvent) {
    if (e.defaultPrevented || e.isComposing) return;
    const target = e.target as HTMLElement;
    // okno otevřené z řádku (výběr osoby) má klávesy vlastní
    if (target.closest("[aria-modal]") !== row.closest("[aria-modal]")) return;
    const mod = e.metaKey || e.ctrlKey;
    let button: HTMLElement | null | undefined;
    if (e.key === "Enter" && e.altKey && !mod && !e.shiftKey) {
      button = target.matches(FIELD) ? sideButton(target, row) : null;
      if (!button) return;
      e.preventDefault();
      button.click();
      return;
    }
    if ((e.key === "Backspace" || e.key === "Delete") && mod && e.shiftKey && !e.altKey) button = own("[data-row-remove]");
    else if (e.key === "ArrowUp" && e.altKey && !mod && !e.shiftKey) button = own("[data-row-collapse]");
    if (!button) return;
    e.preventDefault();
    void press(button, row);
  }
  row.addEventListener("keydown", onKey);
  return { destroy: () => row.removeEventListener("keydown", onKey) };
}
