// Virtuální seznam: u dlouhého seznamu (velký rodokmen) se vykreslí jen řádky,
// které jsou právě vidět, a nad nimi a pod nimi prázdné místo stejné výšky.
// Posuvník se tak chová jako u celého seznamu a okno zůstane svižné i u 100 000 osob.
// Krátký seznam se vykreslí celý jako dřív.

/** Od kolika řádků se seznam vykresluje jen po viditelných částech. */
export const VIRTUAL_FROM = 400;
/** Kolik pixelů nad a pod viditelnou částí se vykreslí navíc (plynulé posouvání). */
const OVERSCAN = 600;

export interface VirtualRange {
  start: number;
  end: number;
  /** Výška prázdného místa nad vykreslenými řádky (px). */
  top: number;
  /** Výška prázdného místa pod nimi (px). */
  bottom: number;
  /** Nadpis skupiny vykreslený navíc nad řádky (index), jinak -1. */
  head?: number;
}

export class VirtualRows<R extends { key: string }> {
  #rows: () => R[];
  #isGroup: (r: R) => boolean;
  #heights = new Map<string, number>();
  #avg = { group: 30, row: 44 };
  #sum = { group: 0, row: 0, ng: 0, nr: 0 };
  #pending = false;
  #measured = $state(0);
  scrollTop = $state(0);
  viewport = $state(900);

  constructor(rows: () => R[], isGroup: (r: R) => boolean) {
    this.#rows = rows;
    this.#isGroup = isGroup;
  }

  /** Začátky řádků (px); `null`, když je seznam krátký a vykreslí se celý. */
  offsets = $derived.by(() => {
    void this.#measured;
    const rows = this.#rows();
    if (rows.length < VIRTUAL_FROM) return null;
    const o = new Float64Array(rows.length + 1);
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      o[i + 1] = o[i] + (this.#heights.get(r.key) ?? (this.#isGroup(r) ? this.#avg.group : this.#avg.row));
    }
    return o;
  });

  range = $derived.by((): VirtualRange => {
    const rows = this.#rows();
    const o = this.offsets;
    if (!o) return { start: 0, end: rows.length, top: 0, bottom: 0 };
    const start = Math.max(0, find(o, this.scrollTop - OVERSCAN));
    const end = Math.min(rows.length, find(o, this.scrollTop + this.viewport + OVERSCAN) + 1);
    // nadpis skupiny (příjmení) nad první vykreslenou osobou zůstane vykreslený,
    // aby byl dál vidět nahoře; jeho výška se odečte z místa nad řádky
    let head = -1;
    for (let i = start; i >= 0 && start < rows.length; i--) {
      if (this.#isGroup(rows[i])) {
        head = i < start ? i : -1;
        break;
      }
    }
    const top = head >= 0 ? o[start] - (o[head + 1] - o[head]) : o[start];
    return { start, end, top, bottom: o[rows.length] - o[end], head };
  });

  visible = $derived.by(() => {
    const rows = this.#rows();
    const { start, end, head } = this.range;
    const slice = rows.slice(start, end);
    return head !== undefined && head >= 0 ? [rows[head], ...slice] : slice;
  });

  /** Zapomene změřené výšky (jiný vzhled řádků); řádky se pak změří znovu. */
  reset() {
    this.#heights.clear();
    this.#sum = { group: 0, row: 0, ng: 0, nr: 0 };
    this.#avg = { group: 30, row: 44 };
    this.#measured++;
  }

  /** Akce pro posouvaný prvek seznamu: sleduje posun a výšku. */
  attach = (node: HTMLElement) => {
    const onscroll = () => (this.scrollTop = node.scrollTop);
    const ro = new ResizeObserver(() => (this.viewport = node.clientHeight));
    node.addEventListener("scroll", onscroll, { passive: true });
    ro.observe(node);
    this.viewport = node.clientHeight || this.viewport;
    // nově vykreslený seznam (rozbalený z proužku, po zavření přehledu) začíná nahoře
    this.scrollTop = node.scrollTop;
    return {
      destroy() {
        node.removeEventListener("scroll", onscroll);
        ro.disconnect();
      },
    };
  };

  /** Akce pro řádek: změří jeho skutečnou výšku, aby místo nad a pod sedělo. */
  measure = (node: HTMLElement, key: string) => {
    const take = () => {
      const h = node.offsetHeight;
      if (!h) return;
      const old = this.#heights.get(key);
      if (old !== undefined && Math.abs(old - h) < 0.5) return;
      this.#heights.set(key, h);
      if (old === undefined) {
        const g = key.startsWith("g");
        if (g) {
          this.#sum.group += h;
          this.#sum.ng++;
          this.#avg.group = this.#sum.group / this.#sum.ng;
        } else {
          this.#sum.row += h;
          this.#sum.nr++;
          this.#avg.row = this.#sum.row / this.#sum.nr;
        }
      }
      if (!this.#pending) {
        this.#pending = true;
        queueMicrotask(() => {
          this.#pending = false;
          this.#measured++;
        });
      }
    };
    take();
    return {
      update(next: string) {
        key = next;
        take();
      },
    };
  };

  /** Posune seznam tak, aby byl řádek s daným klíčem vidět. */
  reveal(list: HTMLElement | null, key: string) {
    const o = this.offsets;
    if (!list || !o) return;
    const i = this.#rows().findIndex((r) => r.key === key);
    if (i < 0) return;
    const top = o[i];
    const bottom = o[i + 1];
    if (top < list.scrollTop) list.scrollTop = top;
    else if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight;
    this.scrollTop = list.scrollTop;
  }
}

/** Index posledního řádku, který začíná nejpozději v `y`. */
function find(o: Float64Array, y: number): number {
  let lo = 0;
  let hi = o.length - 2;
  if (hi < 0) return 0;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (o[mid] <= y) lo = mid;
    else hi = mid - 1;
  }
  return lo;
}
