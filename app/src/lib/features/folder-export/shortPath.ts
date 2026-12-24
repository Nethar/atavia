/** Cesta pro zobrazení: iCloud Drive a domovská složka zkráceně (celá je v bublině). */
export function shortPath(p: string): string {
  return p
    .replace(/^\/Users\/[^/]+\/Library\/Mobile Documents\/com~apple~CloudDocs/, "iCloud Drive")
    .replace(/^\/(Users|home)\/[^/]+(?=\/|$)/, "~");
}
