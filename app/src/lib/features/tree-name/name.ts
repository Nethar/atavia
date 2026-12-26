import { fileName } from "$lib/recent";

/** Co se v horní liště ukáže u rodokmenu bez názvu: jméno souboru bez přípony (stejně jako po otevření). */
export function shownWithoutName(tree: { name: string; path: string | null }): string {
  return tree.path ? fileName(tree.path).replace(/\.[^.]+$/, "") : tree.name;
}
