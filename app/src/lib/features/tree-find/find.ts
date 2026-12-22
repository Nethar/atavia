// Hledání osoby ve zobrazeném stromu: výběr z boxů na ploše a pohled na box.
import { fold } from "$lib/peopleList";
import type { Rect, View } from "$lib/tree/camera";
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

/**
 * Pohled s boxem uprostřed plochy (o rozměrech `width` × `height`). Nejmenší přiblížení
 * po posunu je 100 %, větší zůstane.
 */
export function viewOf(from: View, box: Rect, width: number, height: number): View {
  const scale = Math.max(from.scale, 1);
  return {
    scale,
    tx: width / 2 - (box.x + box.w / 2) * scale,
    ty: height / 2 - (box.y + box.h / 2) * scale,
  };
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
