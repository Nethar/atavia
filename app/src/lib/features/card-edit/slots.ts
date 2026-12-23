// Umístění oddílů karty do sloupců. Oddíl se do sloupce přesune jako hotový prvek stránky, takže
// po přetažení ani po změně počtu sloupců se nevykresluje znovu: rozepsaný údaj, rozbalené
// události i náhledy fotek zůstanou, jak byly.
import type { SectionId, SectionLayout } from "./sections";

/** `info` je řádek s číslem osoby: vždy na konci prvního sloupce. */
export type SlotId = SectionId | "info";
export type SlotAction = (node: HTMLElement, id: SlotId) => { destroy(): void };

export class Slots {
  private nodes = new Map<SlotId, HTMLElement>();
  private columns: HTMLElement[] = [];
  private layout: SectionLayout = [];

  /** Akce `use:slot={id}` na oddílu (jediný kořenový prvek). */
  slot: SlotAction = (node, id) => {
    node.dataset.section = id;
    this.nodes.set(id, node);
    this.arrange();
    return {
      destroy: () => {
        if (this.nodes.get(id) === node) this.nodes.delete(id);
        // prvek už není na místě, kde ho Svelte vytvořil, takže ho musí odebrat sám
        node.remove();
      },
    };
  };

  /** Nové rozložení nebo jiný počet sloupců. */
  update(columns: HTMLElement[], layout: SectionLayout) {
    this.columns = columns;
    this.layout = layout;
    this.arrange();
  }

  /** Oddíly, které v daném sloupci právě jsou (některé osoba nemá), shora dolů. */
  shown(column: number): { id: SectionId; node: HTMLElement }[] {
    return (this.layout[column] ?? []).flatMap((id) => {
      const node = this.nodes.get(id);
      return node ? [{ id, node }] : [];
    });
  }

  private arrange() {
    if (!this.columns.length) return;
    const focused = document.activeElement as HTMLElement | null;
    // jeden sloupec: [nad záhlavím, pod záhlavím], řádek s číslem osoby patří až pod záhlaví
    const last = this.columns[0].dataset.top === undefined ? 0 : 1;
    this.columns.forEach((column, c) => {
      const info = c === last ? this.nodes.get("info") : undefined;
      let next: HTMLElement | null = null;
      for (const node of [...this.shown(c).map((s) => s.node), ...(info ? [info] : [])].reverse()) {
        if (node.parentElement !== column || node.nextElementSibling !== next) column.insertBefore(node, next);
        next = node;
      }
    });
    // přesun prvku bere kurzor z políčka
    if (focused && focused !== document.body && focused !== document.activeElement && focused.isConnected) focused.focus({ preventScroll: true });
  }
}
