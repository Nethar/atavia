// Záloha do složky z okna i rovnou zkratkou: zapamatované složky a právě běžící záloha.
import { invoke } from "@tauri-apps/api/core";
import { tick } from "svelte";
import { flushEdits } from "$lib/leave";
import { errorText } from "$lib/util";
import type { AppApi } from "../types";
import { shortPath } from "./shortPath";
import { tx } from "./texts";

export interface Report {
  dir: string;
  people: number;
  families: number;
  media_files: number;
  written: number;
  removed: number;
  missing: string[];
}

/** Jak dopadla záloha bez okna, když je co ukázat. */
export interface Outcome {
  report: Report | null;
  failed: string;
}

export const backup = $state<{
  /** Záloha právě běží (z okna i bez něj), další se nespustí. */
  running: boolean;
  /** Okno otevřené po záloze bez okna: nedostupná složka, chyba nebo chybějící soubory. */
  window: Outcome | null;
  /** Otevřený rodokmen už má složku se zálohou (hlídá QuickBackup), takže jde zálohovat znovu. */
  repeatable: boolean;
}>({ running: false, window: null, repeatable: false });

/** Složka se pamatuje pro každý rodokmen zvlášť (podle cesty k souboru). */
const KEY = "folder-export";
export const treeKey = (app: AppApi) => app.tree?.path ?? app.tree?.name ?? "";

function remembered(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}");
  } catch {
    return {};
  }
}
export const rememberedDir = (key: string) => remembered()[key] ?? "";

/**
 * Uloží zálohu do složky `dir` a zapamatuje si ji pro rodokmen `key`. `knownOnly`: jen do
 * složky, ve které už záloha je, jinak vrátí null.
 */
export async function saveBackup(dir: string, key: string, knownOnly = false): Promise<Report | null> {
  backup.running = true;
  try {
    const report = await invoke<Report | null>("folder_export_save", { dir, knownOnly });
    // příště rovnou do složky se zálohou
    if (report) localStorage.setItem(KEY, JSON.stringify({ ...remembered(), [key]: report.dir }));
    return report;
  } finally {
    backup.running = false;
  }
}

/** Zálohuje rovnou do zapamatované složky; není-li dostupná, otevře okno. */
export async function backupNow(app: AppApi) {
  // rychlý skok, ze kterého se příkaz spustil, se nejdřív zavře
  await tick();
  if (!app.tree || !backup.repeatable || backup.running || document.querySelector("[aria-modal]")) return;
  backup.running = true;
  try {
    await flushEdits();
  } finally {
    backup.running = false;
  }
  if (!app.tree) return;
  const key = treeKey(app);
  const dir = rememberedDir(key);
  if (!dir) return;
  const ask = (outcome: Outcome) => (backup.window = outcome);
  app.notify(tx().running, 0);
  try {
    const report = await saveBackup(dir, key, true);
    if (!report) {
      app.notify("");
      ask({ report: null, failed: tx().gone(shortPath(dir)) });
    } else if (report.missing.length) {
      app.notify("");
      ask({ report, failed: "" });
    } else app.notify(tx().nowDone(shortPath(report.dir), report.written), 5000);
  } catch (e) {
    app.notify("");
    ask({ report: null, failed: errorText(e) });
  }
}
