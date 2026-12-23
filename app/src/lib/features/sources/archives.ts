// České archivy, které mají matriky. Políčko Archiv je napovídá za archivy, které už v rodokmenu
// jsou; napsat jde cokoli. Názvy jsou oficiální a stejně je zapisuje i průvodce „Vyplnit z webu archivu“.
export const CZECH_ARCHIVES = [
  "Archiv hlavního města Prahy",
  "Státní oblastní archiv v Praze",
  "Státní oblastní archiv v Třeboni",
  "Státní oblastní archiv v Plzni",
  "Státní oblastní archiv v Litoměřicích",
  "Státní oblastní archiv v Hradci Králové",
  "Moravský zemský archiv v Brně",
  "Zemský archiv v Opavě",
];

/** Nabídka archivů: použité v rodokmenu s počtem knih (nejčastější první) a ostatní české. */
export function archiveGroups(sources: { repository: string; citations: number }[]): {
  used: { name: string; books: number }[];
  other: { name: string }[];
} {
  const used = new Map<string, { books: number; weight: number }>();
  for (const s of sources) {
    const name = s.repository.trim();
    if (!name) continue;
    const x = used.get(name) ?? { books: 0, weight: 0 };
    used.set(name, { books: x.books + 1, weight: x.weight + 1 + s.citations });
  }
  return {
    used: [...used].sort((a, b) => b[1].weight - a[1].weight || a[0].localeCompare(b[0], "cs")).map(([name, x]) => ({ name, books: x.books })),
    other: CZECH_ARCHIVES.filter((a) => !used.has(a)).map((name) => ({ name })),
  };
}
