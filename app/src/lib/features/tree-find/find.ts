// Hledání osoby ve zobrazeném stromu: výběr z boxů na ploše a plynulý posun k boxu.
import { fold } from "$lib/peopleList";
import type { NodeBox } from "$lib/treeLayout";

/** Boxy, které odpovídají hledání (každé slovo ve jménu, rodném příjmení, textu boxu nebo datech), každá osoba jednou. */
export function findNodes(nodes: NodeBox[], query: string, limit = 12): NodeBox[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const seen = new Set<number>();
  const out: NodeBox[] = [];
  // první výskyt osoby (opakovaný předek až za ním)
  for (const n of [...nodes].sort((a, b) => Number(!!a.repeat) - Number(!!b.repeat))) {
    if (seen.has(n.person.id)) continue;
    // jméno, rodné příjmení a text boxu (příjmení podle volby Jména žen může být jiné než v `name`)
    const p = n.person;
    const text = fold([p.name, p.given ?? "", p.surname ?? "", p.birth_surname ?? "", ...(n.lines ?? []).map((l) => l.text), p.birth ?? "", p.death ?? ""].join(" "));
    if (!words.every((w) => text.includes(w))) continue;
    seen.add(n.person.id);
    out.push(n);
  }
  out.sort((a, b) => a.person.name.localeCompare(b.person.name, undefined, { sensitivity: "base" }));
  return out.slice(0, limit);
}

/** Jméno do nabídky: s rodným příjmením v závorce, když se liší od příjmení ve jménu. */
export function findLabel(n: NodeBox): string {
  const p = n.person;
  const born = p.birth_surname?.trim();
  return born && !fold(p.name).includes(fold(born)) ? `${p.name} (${born})` : p.name;
}

export type View = { tx: number; ty: number; scale: number };

/**
 * Plynulý posun a přiblížení plochy tak, aby byl box uprostřed (plocha o rozměrech
 * `width` × `height`). Nejmenší přiblížení po posunu je 100 %, větší zůstane.
 */
export function flyTo(from: View, box: { x: number; y: number; w: number; h: number }, width: number, height: number, set: (v: View) => void) {
  const scale = Math.max(from.scale, 1);
  const to: View = {
    scale,
    tx: width / 2 - (box.x + box.w / 2) * scale,
    ty: height / 2 - (box.y + box.h / 2) * scale,
  };
  const reduce = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduce || typeof requestAnimationFrame === "undefined") {
    set(to);
    return;
  }
  const start = performance.now();
  const ms = 350;
  const step = (now: number) => {
    const k = Math.min(1, (now - start) / ms);
    const e = 1 - Math.pow(1 - k, 3);
    set({
      tx: from.tx + (to.tx - from.tx) * e,
      ty: from.ty + (to.ty - from.ty) * e,
      scale: from.scale + (to.scale - from.scale) * e,
    });
    if (k < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

/** Ctrl+F (⌘F) nad viditelnou plochou stromu otevře hledání ve stromu místo hledání v seznamu osob. */
export function findShortcut(visible: () => boolean, open: () => void): () => void {
  const h = (e: KeyboardEvent) => {
    if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "f") return;
    if (!visible() || document.querySelector("[aria-modal]")) return;
    e.preventDefault();
    e.stopPropagation();
    open();
  };
  window.addEventListener("keydown", h, true);
  return () => window.removeEventListener("keydown", h, true);
}
