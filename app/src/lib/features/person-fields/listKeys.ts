// Ovládání seznamu osob klávesnicí jako v Ancestry 1: šipky, PageUp/PageDown,
// Home/End a skok na osobu napsáním začátku jména. Seznam je <ul> s tlačítky
// <button data-id="…">; vybraná osoba má třídu „active“.

export interface ListKeysOptions {
  /** Vybere osobu (zobrazí její kartu). */
  select: (id: number) => void;
  /** Celý seznam osob, když se vykreslují jen viditelné řádky (velký rodokmen). */
  items?: () => { id: number; name: string }[];
  /** Vybraná osoba (pro seznam s `items`). */
  selected?: () => number | null;
  /** Posune seznam na osobu (pro seznam s `items`). */
  reveal?: (id: number) => void;
}

const fold = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();

/** Čas, po kterém se psaný text pro skok začne znovu (ms). */
const TYPE_RESET = 900;

export function listKeys(node: HTMLElement, options: ListKeysOptions) {
  let opts = options;
  let typed = "";
  let typedAt = 0;
  /** Osoba zvolená klávesou, jejíž řádek ještě nemá fokus (další klávesa pokračuje od ní). */
  let pending: number | null = null;

  const buttons = () => Array.from(node.querySelectorAll<HTMLButtonElement>("button[data-id]"));

  function current(list: HTMLButtonElement[]): number {
    const focused = list.indexOf(document.activeElement as HTMLButtonElement);
    if (focused >= 0) return focused;
    return list.findIndex((b) => b.classList.contains("active"));
  }

  function pick(b: HTMLButtonElement | undefined) {
    if (!b) return;
    b.focus({ preventScroll: true });
    b.scrollIntoView({ block: "nearest" });
    const id = Number(b.dataset.id);
    if (!b.classList.contains("active")) opts.select(id);
  }

  function pageSize(list: HTMLButtonElement[]): number {
    const h = list[0]?.offsetHeight || 1;
    return Math.max(1, Math.floor(node.clientHeight / h) - 1);
  }

  /** Seznam vykreslený jen zčásti: pohyb podle dat, řádek se pak dovykreslí. */
  function onkeydownData(e: KeyboardEvent, items: { id: number; name: string }[]) {
    const focusedId = Number((document.activeElement as HTMLElement | null)?.dataset?.id);
    const sel = pending !== null ? pending : Number.isFinite(focusedId) && focusedId ? focusedId : opts.selected?.() ?? null;
    const i = sel === null ? -1 : items.findIndex((x) => x.id === sel);
    const last = items.length - 1;
    const page = pageSize(buttons());
    let target: number | null = null;
    switch (e.key) {
      case "ArrowDown":
        target = i < 0 ? 0 : Math.min(last, i + 1);
        break;
      case "ArrowUp":
        target = i < 0 ? 0 : Math.max(0, i - 1);
        break;
      case "PageDown":
        target = Math.min(last, Math.max(i, 0) + page);
        break;
      case "PageUp":
        target = Math.max(0, Math.max(i, 0) - page);
        break;
      case "Home":
        target = 0;
        break;
      case "End":
        target = last;
        break;
      default:
        if (e.key.length === 1 && e.key !== " ") {
          const now = Date.now();
          typed = now - typedAt > TYPE_RESET ? e.key : typed + e.key;
          typedAt = now;
          target = findTypedIn(items.map((x) => fold(x.name)), i);
          if (target === null) return;
        } else {
          return;
        }
    }
    e.preventDefault();
    const id = items[target].id;
    opts.reveal?.(id);
    if (id !== opts.selected?.()) opts.select(id);
    // řádek se vykreslí až po posunu seznamu, u osoby ze sbalené rodiny až po jejím rozbalení
    let tries = 0;
    pending = id;
    const focus = () => {
      if (pending !== id) return;
      // uživatel mezitím píše jinam, třeba do hledání
      const at = document.activeElement;
      if (at && at !== document.body && !node.contains(at)) return void (pending = null);
      const button = node.querySelector<HTMLButtonElement>(`button[data-id="${id}"]`);
      if (!button && ++tries < 60) return void requestAnimationFrame(focus);
      pending = null;
      button?.focus({ preventScroll: true });
    };
    requestAnimationFrame(() => requestAnimationFrame(focus));
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.altKey || e.metaKey || e.ctrlKey) return;
    const items = opts.items?.();
    if (items) {
      if (items.length) onkeydownData(e, items);
      return;
    }
    const list = buttons();
    if (!list.length) return;
    const i = current(list);
    const last = list.length - 1;
    let target: number | null = null;
    switch (e.key) {
      case "ArrowDown":
        target = i < 0 ? 0 : Math.min(last, i + 1);
        break;
      case "ArrowUp":
        target = i < 0 ? 0 : Math.max(0, i - 1);
        break;
      case "PageDown":
        target = Math.min(last, Math.max(i, 0) + pageSize(list));
        break;
      case "PageUp":
        target = Math.max(0, Math.max(i, 0) - pageSize(list));
        break;
      case "Home":
        target = 0;
        break;
      case "End":
        target = last;
        break;
      default:
        if (e.key.length === 1 && e.key !== " ") {
          const now = Date.now();
          typed = now - typedAt > TYPE_RESET ? e.key : typed + e.key;
          typedAt = now;
          target = findTyped(list, i);
          if (target === null) return;
        } else {
          return;
        }
    }
    e.preventDefault();
    pick(list[target]);
  }

  /** První osoba, jejíž jméno (jak je v seznamu) začíná napsaným textem. */
  function findTyped(list: HTMLButtonElement[], from: number): number | null {
    return findTypedIn(
      list.map((b) => fold(b.dataset.name ?? b.querySelector(".name")?.textContent?.trim() ?? b.textContent ?? "")),
      from,
    );
  }

  function findTypedIn(names: string[], from: number): number | null {
    const q = fold(typed);
    // opakované stisknutí stejného písmene projde osoby na toto písmeno postupně
    const repeat = q.length > 1 && [...q].every((c) => c === q[0]);
    const needle = repeat ? q[0] : q;
    const start = repeat || q.length === 1 ? from + 1 : Math.max(from, 0);
    for (let k = 0; k < names.length; k++) {
      const j = (start + k) % names.length;
      if (names[j].startsWith(needle)) return j;
    }
    return null;
  }

  // Safari a WebKit na Macu po kliknutí tlačítko nezaměří: šipky by pak posouvaly celý seznam
  // místo výběru osoby. Kliknutá osoba proto dostane fokus sama.
  function onclick(e: MouseEvent) {
    pending = null;
    const b = (e.target as HTMLElement | null)?.closest<HTMLButtonElement>("button[data-id]");
    if (b && node.contains(b) && document.activeElement !== b) b.focus({ preventScroll: true });
  }

  node.addEventListener("keydown", onkeydown);
  node.addEventListener("click", onclick);
  return {
    update(next: ListKeysOptions) {
      opts = next;
    },
    destroy() {
      node.removeEventListener("keydown", onkeydown);
      node.removeEventListener("click", onclick);
    },
  };
}

/** Přesune kurzor z hledání do seznamu (na vybranou osobu, jinak na první). */
export function focusList(list: HTMLElement | null) {
  const target =
    list?.querySelector<HTMLButtonElement>("button[data-id].active") ??
    list?.querySelector<HTMLButtonElement>("button[data-id]");
  target?.focus();
  target?.scrollIntoView({ block: "nearest" });
}
