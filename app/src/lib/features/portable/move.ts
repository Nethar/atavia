// Flash disk dostane v každém počítači jiné písmeno (E:, F: …). Uložené cesty k rodokmenům
// se proto převedou podle toho, kam se posunula složka programu. Modul bez závislostí kvůli testům.

const DRIVE = /^[a-z]:/i;

/** Začíná cesta složkou `dir` (na hranici názvu)? */
function inside(path: string, dir: string): boolean {
  const p = path.toLowerCase();
  const d = dir.toLowerCase();
  return p === d || p.startsWith(d + "\\") || p.startsWith(d + "/");
}

/**
 * Cesta po přesunu programu ze složky `from` do `to`. Soubory ve složce programu jdou s ní;
 * změnilo-li se jen písmeno disku, posunou se i ostatní soubory na tomtéž disku.
 */
export function movePath(path: string, from: string, to: string): string {
  if (from === to) return path;
  if (inside(path, from)) return to + path.slice(from.length);
  const onlyDrive =
    DRIVE.test(from) && DRIVE.test(to) && from.slice(2).toLowerCase() === to.slice(2).toLowerCase();
  if (onlyDrive && path.slice(0, 2).toLowerCase() === from.slice(0, 2).toLowerCase()) return to.slice(0, 2) + path.slice(2);
  return path;
}

/** Totéž pro všechny cesty v uloženém nastavení (JSON: klíče objektů i texty). */
export function moveAll(value: unknown, from: string, to: string): unknown {
  if (typeof value === "string") return movePath(value, from, to);
  if (Array.isArray(value)) return value.map((v) => moveAll(v, from, to));
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [movePath(k, from, to), moveAll(v, from, to)]));
  }
  return value;
}

/**
 * Naposledy otevřené rodokmeny a složky pro zálohu, když se místo rodokmenu `from` otevírá `to`.
 * `folder`: kde je teď složka pro jeho zálohu; ta, kterou už rodokmen `to` má, zůstane.
 */
export function replaceTree(recent: unknown, folders: unknown, from: string, to: string, folder: string | null) {
  const list: { path: string }[] = Array.isArray(recent) ? recent : [];
  const known = list.some((f) => f?.path === to);
  const dirs = { ...(folders as Record<string, string> | null) };
  if (folder && folder !== dirs[from] && !dirs[to]) dirs[to] = folder;
  return {
    recent: known ? list.filter((f) => f?.path !== from) : list.map((f) => (f?.path === from ? { ...f, path: to } : f)),
    folders: dirs,
  };
}
