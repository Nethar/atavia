// Zavření panelu Řazení seznamu klepnutím mimo něj a klávesou Esc.
import { personClicked } from "$lib/doubleClick";
import { escapeTaken } from "$lib/features/full-tree/state.svelte";

interface Options {
  onclose: () => void;
  /** Tlačítko, které panel otevírá: samo ho i zavírá a po Esc dostane zpátky kurzor. */
  opener: string;
}

export function dismiss(panel: HTMLElement, { onclose, opener }: Options) {
  // zachytávání: panel se zavře, i když si prvek pod myší klik nechá pro sebe
  const click = (e: MouseEvent) => {
    const target = e.target as Element;
    if (panel.contains(target) || target.closest?.(opener)) return;
    // seznam se po zavření posune, druhý klik dvojkliku by v něm vybral jinou osobu
    if (target.closest?.("aside")) personClicked(e);
    onclose();
  };
  const keydown = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || e.defaultPrevented || escapeTaken()) return;
    e.preventDefault();
    if (panel.contains(document.activeElement)) document.querySelector<HTMLElement>(opener)?.focus();
    onclose();
  };
  window.addEventListener("click", click, true);
  window.addEventListener("keydown", keydown);
  return {
    destroy() {
      window.removeEventListener("click", click, true);
      window.removeEventListener("keydown", keydown);
    },
  };
}
