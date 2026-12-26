// Otevírání předaných souborů a naposledy otevřeného rodokmenu po spuštění jde jednou řadou:
// vždy se otevírá jen jeden a soubor, který vybral uživatel, má přednost.
import { invoke } from "@tauri-apps/api/core";

let queue: Promise<unknown> = Promise.resolve();
/** Uživatel už nějaký soubor předal: naposledy otevřený se sám neotevře, ani když vybraný čeká třeba na heslo. */
let passed = false;

function enqueue<T>(job: () => Promise<T>): Promise<T> {
  const done = queue.then(job);
  queue = done.catch(() => null);
  return done;
}

/** Otevře soubor předaný programu, když nějaký čeká. */
async function openWaiting(openFile: (path: string) => Promise<void>): Promise<void> {
  const files = await invoke<string[]>("take_open_files");
  // otevřený může být jen jeden rodokmen: platí poslední předaný soubor
  const last = files.at(-1);
  if (!last) return;
  passed = true;
  await openFile(last);
}

/** Soubor předaný běžícímu oknu. */
export function openPassed(openFile: (path: string) => Promise<void>): Promise<void> {
  return enqueue(() => openWaiting(openFile));
}

/**
 * Spuštění programu: předaný soubor, a když žádný není, `openLast` (naposledy otevřený).
 * Soubor, který systém předá až během otevírání, přijde na řadu po něm a zůstane otevřený.
 */
export function openAtStart(openFile: (path: string) => Promise<void>, openLast: () => Promise<void>): Promise<void> {
  return enqueue(async () => {
    await openWaiting(openFile);
    if (!passed) await openLast();
  });
}
