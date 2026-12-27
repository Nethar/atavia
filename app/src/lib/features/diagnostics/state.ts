// Stav programu pro popis chyby: verze, systém, co je otevřené a rodokmen v číslech.
import { version } from "$app/environment";
import { invoke } from "@tauri-apps/api/core";
import { language } from "$lib/i18n";
import type { TreeOverview } from "$lib/types";
import { lastEntries, pendingCommands, startedAt, startRun, type Run } from "./log";
import { privateWords } from "./redact";
import { buildReport, type Problem, type SystemInfo } from "./report";

/** Co o sobě řekne hlavní okno. */
export interface WindowState {
  tree: TreeOverview | null;
  /** Záložka a otevřené okno funkce (názvy z kódu). */
  where: string;
}

let read: () => WindowState = () => ({ tree: null, where: "" });
/** Hlavní okno předá, odkud se stav bere. */
export function describeWindow(fn: () => WindowState) {
  read = fn;
}
function windowState(): WindowState {
  try {
    return read();
  } catch {
    // i čtení stavu může po chybě selhat
    return { tree: null, where: "stav okna nejde přečíst" };
  }
}

export const currentTreePath = () => windowState().tree?.path ?? null;

/** Slova z otevřeného rodokmenu, která se v popisu nesmí objevit. */
export function treeWords(): Set<string> {
  const tree = windowState().tree;
  if (!tree) return new Set();
  function* texts() {
    yield tree!.name;
    yield tree!.path;
    yield* tree!.places;
    yield* tree!.custom_labels;
    for (const p of tree!.people) {
      yield p.given;
      yield p.surname;
      yield p.birth_surname;
      yield p.ident;
    }
  }
  return privateWords(texts());
}

let system: SystemInfo | null = null;
let previous: Run | null = null;
const errors: { at: number; error: unknown }[] = [];

export function rememberError(error: unknown) {
  errors.push({ at: Date.now(), error });
  if (errors.length > 6) errors.splice(1, 1);
}

/** Začátek běhu: vrací záznam minulého, který neskončil řádně. */
export function begin(): Run | null {
  previous = startRun(version);
  currentReport.ready = invoke<SystemInfo>("system_info").then(
    (s) => void (system = s),
    () => {},
  );
  return previous;
}

/** Popis chyby `p` s dnešním stavem programu. */
export function currentReport(p: Problem): string {
  const { tree, where } = windowState();
  const html = document.documentElement;
  const own = p.kind === "render" || p.kind === "script" ? p.error : undefined;
  return buildReport(p, {
    version,
    system,
    language: language(),
    window: `${innerWidth}×${innerHeight}, měřítko ${devicePixelRatio}, motiv ${html.dataset.theme ?? "výchozí"} ${html.dataset.scheme ?? ""}`,
    where: [where, `oken ${document.querySelectorAll("[aria-modal]").length}`].filter(Boolean).join(", "),
    tree: tree && treeNumbers(tree),
    started: startedAt(),
    log: lastEntries(),
    pending: pendingCommands(),
    earlier: errors.filter((e) => e.error !== own),
    previous,
    words: treeWords(),
  });
}
currentReport.ready = Promise.resolve() as Promise<void>;

function treeNumbers(tree: TreeOverview): string {
  const s = tree.stats;
  const mode = tree.read_only ? ", jen pro čtení" : tree.lock.locked ? ", zamčený" : "";
  return `osob ${s.people}, svazků ${s.families}, událostí ${s.events}, souborů ${s.media}, skupin ${s.groups}${mode}`;
}
