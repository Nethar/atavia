// Historie procházení po smazání osob: kam se vrátit, když vybraná osoba zmizí.

export interface Visited {
  ids: number[];
  /** Od koho byl strom u jednotlivých kroků. */
  roots: number[];
  pos: number;
}

/**
 * Vynechá z historie osoby, které v rodokmenu už nejsou, aby Zpět a Vpřed nevedly na prázdnou
 * kartu. Pozice zůstane na téže osobě; zmizela-li, přejde na naposledy zobrazenou před ní,
 * a není-li taková, na nejbližší po ní. Prázdná historie má pozici -1.
 */
export function pruneVisited({ ids, roots, pos }: Visited, exists: (id: number) => boolean): Visited {
  const out: Visited = { ids: [], roots: [], pos: -1 };
  ids.forEach((id, i) => {
    if (!exists(id)) return;
    // po vynechání mohou zbýt dva stejné kroky vedle sebe: zůstane jen jeden
    if (out.ids.at(-1) !== id) {
      out.ids.push(id);
      out.roots.push(roots[i] ?? id);
    } else if (i <= pos) {
      out.roots[out.roots.length - 1] = roots[i] ?? id;
    }
    if (i <= pos) out.pos = out.ids.length - 1;
  });
  if (out.pos < 0 && out.ids.length) out.pos = 0;
  return out;
}
