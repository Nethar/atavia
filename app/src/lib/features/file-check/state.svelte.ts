// Výsledek kontroly souboru otevřeného rodokmenu.
import { invoke } from "@tauri-apps/api/core";

/** Záznamy, které odkazují na něco, co v rodokmenu není (viz crates/atavia-core/src/links.rs). */
export interface BrokenLink {
  table: string;
  /** Prázdné u události bez osoby i rodiny. */
  target: string;
  count: number;
  rows: number[];
}

export interface FileReport {
  broken: BrokenLink[];
  /** Kdy se zjistilo, že do souboru zapisoval jiný program. */
  outside: { at: string; sqlite: string }[];
  version: string;
}

/** Nálezy, které už se samy ukázaly: soubor → jejich otisk. */
const SEEN_KEY = "atavia.fileCheckSeen";

export const fileCheck = $state({ report: null as FileReport | null, open: false });

export const brokenCount = (r: FileReport | null) => (r?.broken ?? []).reduce((n, b) => n + b.count, 0);

let last = 0;

/** Zkontroluje otevřený rodokmen; chyba kontroly nikoho nezdržuje, výsledek jen chybí. */
export async function checkFile(): Promise<void> {
  const mine = ++last;
  const report = await invoke<FileReport>("check_file").catch(() => null);
  if (mine === last) fileCheck.report = report;
}

/** Zapomene výsledek (jiný nebo zavřený rodokmen), i kontrolu, která ještě běží. */
export function clearCheck(): void {
  last++;
  fileCheck.report = null;
  fileCheck.open = false;
}

/** Je nález nový? Tentýž se po dalším otevření sám neukáže, zůstane v Kontrole rodokmenu. */
export function firstTime(path: string): boolean {
  const mark = JSON.stringify((fileCheck.report?.broken ?? []).map((b) => [b.table, b.target, b.count]));
  let seen: Record<string, string> = {};
  try {
    seen = JSON.parse(localStorage.getItem(SEEN_KEY) ?? "{}") ?? {};
  } catch {
    // nečitelný údaj se založí znovu
  }
  if (seen[path] === mark) return false;
  seen[path] = mark;
  localStorage.setItem(SEEN_KEY, JSON.stringify(seen));
  return true;
}

/** Podrobnosti k odeslání: jen druhy a čísla záznamů, žádné údaje z rodokmenu. */
export function details(r: FileReport): string {
  return [
    `Atavia ${r.version}`,
    ...r.broken.map((b) => `${b.table} → ${b.target || "?"}: ${b.count}× (${b.rows.join(", ")}${b.rows.length < b.count ? ", …" : ""})`),
    ...r.outside.map((o) => `SQLite ${o.sqlite}: ${o.at}`),
  ].join("\n");
}
