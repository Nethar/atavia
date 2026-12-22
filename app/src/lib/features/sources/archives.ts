// České archivy, které mají matriky. Políčko Archiv je napovídá za archivy, které už v rodokmenu
// jsou; napsat jde cokoli. Názvy jsou oficiální a stejně je zapisuje i průvodce „Vyplnit z archivu“.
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

/** Nabídka archivů: nejdřív použité (nejčastější první), pak ostatní české. */
export function archiveOptions(sources: { repository: string; citations: number }[]): string[] {
  const used = new Map<string, number>();
  for (const s of sources) {
    const name = s.repository.trim();
    if (name) used.set(name, (used.get(name) ?? 0) + 1 + s.citations);
  }
  const names = [...used].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0], "cs")).map(([name]) => name);
  return [...names, ...CZECH_ARCHIVES.filter((a) => !used.has(a))];
}
