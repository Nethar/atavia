// Poslední akce v programu pro popis chyby: na co se kliklo, co dělalo jádro a jak dlouho.
// Zapisují se jen názvy z kódu (příkazy, třídy prvků, id oken), nikdy texty z okna.

export interface Entry {
  at: number;
  text: string;
  /** Kolikrát za sebou. */
  n: number;
}

const MAX = 60;
/** Záznam posledních akcí zůstává v počítači i pro případ, že program spadne nebo se zasekne. */
const KEY = "atavia.lastRun";
const SAVED = 25;

interface Run {
  version: string;
  started: number;
  /** Program skončil řádně. */
  clean: boolean;
  log: Entry[];
}

const entries: Entry[] = [];
const run = { version: "", started: Date.now(), clean: false };
let timer: ReturnType<typeof setTimeout> | undefined;

export function note(text: string) {
  const last = entries.at(-1);
  if (last?.text === text) {
    last.n++;
    last.at = Date.now();
  } else {
    entries.push({ at: Date.now(), text, n: 1 });
    if (entries.length > MAX) entries.shift();
  }
  timer ??= setTimeout(store, 1000);
}

function store() {
  clearTimeout(timer);
  timer = undefined;
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...run, log: entries.slice(-SAVED) } satisfies Run));
  } catch {
    // plné úložiště: záznam pro příští spuštění prostě nebude
  }
}

/** Program nebo stránka řádně končí. */
export function ended() {
  run.clean = true;
  store();
}

export function lastEntries(): Entry[] {
  return [...entries];
}

export const startedAt = () => run.started;

/** Začátek běhu; vrací záznam minulého, jen když neskončil řádně. */
export function startRun(version: string): Run | null {
  run.version = version;
  let previous: Run | null = null;
  try {
    previous = JSON.parse(localStorage.getItem(KEY) ?? "null");
  } catch {
    // nečitelný záznam se nepoužije
  }
  store();
  return previous && !previous.clean && Array.isArray(previous.log) ? previous : null;
}
export type { Run };

// ── Práce jádra ──

export interface Pending {
  command: string;
  since: number;
}
const pending = new Set<Pending>();
export const pendingCommands = (): Pending[] => [...pending];

/** Tak dlouho může práce běžet, než se program ozve, že to trvá podezřele dlouho. */
const SLOW_MS = 60_000;
let onSlow: ((command: string) => () => void) | null = null;
/** `show` se zavolá u práce, která trvá přes minutu; co vrátí, se zavolá po jejím konci. */
export function watchSlow(show: (command: string) => () => void) {
  onSlow = show;
}

/** Příkaz jádra začal; vrácená funkce se zavolá po jeho konci. `quiet`: má vlastní ukazatel postupu. */
export function commandStarted(command: string, quiet: boolean): (failed?: string) => void {
  const p: Pending = { command, since: Date.now() };
  pending.add(p);
  if (command === "close_ready") ended();
  let hide: (() => void) | undefined;
  const slow = quiet ? undefined : setTimeout(() => (hide = onSlow?.(command)), SLOW_MS);
  return (failed) => {
    clearTimeout(slow);
    hide?.();
    pending.delete(p);
    const ms = Date.now() - p.since;
    note(`${command}${failed ? ` CHYBA ${failed}` : ""}${ms >= 300 ? ` (${(ms / 1000).toFixed(1)} s)` : ""}`);
  };
}

// ── Klikání ──

/** Prvek podle kódu: značka a třídy, bez textu a bez id (v těch může být údaj). */
function describe(e: Element): string {
  const classes = [...e.classList].filter((c) => !c.startsWith("svelte-") && /^[a-zA-Z][\w-]{0,30}$/.test(c));
  const role = e.getAttribute("role");
  return [e.tagName.toLowerCase() + (role && /^\w+$/.test(role) ? `[${role}]` : ""), ...classes].join(".");
}

/** Kde se kliklo: „footer > button.primary (2. z 3)“. */
export function describeClick(target: Element): string {
  const e = target.closest("button, a, input, select, textarea, summary, label, li, [role]") ?? target;
  const same = e.parentElement ? [...e.parentElement.children].filter((x) => x.tagName === e.tagName) : [];
  const place = same.length > 1 ? ` (${same.indexOf(e) + 1}. z ${same.length})` : "";
  const path = [describe(e) + place];
  for (let p = e.parentElement; p && p !== document.body && path.length < 4; p = p.parentElement) {
    if (p.classList.length || p.getAttribute("role") || /^(footer|header|section|aside|form)$/i.test(p.tagName)) path.unshift(describe(p));
  }
  return path.join(" > ");
}
