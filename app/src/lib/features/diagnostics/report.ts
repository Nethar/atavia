// Popis chyby, který uživatel zkopíruje a pošle: vždy česky, čte ho autor programu.
import type { Entry, Pending, Run } from "./log";
import { redact, stackFrames } from "./redact.ts";

/** Část okna, která se nevykreslila. */
export type Part = "card" | "tree" | "list" | "window" | "other";

export type Problem =
  /** Část okna se nepodařilo vykreslit. */
  | { kind: "render"; part: Part; where: string; error: unknown }
  /** Chyba mimo vykreslování, kterou nic nezachytilo. */
  | { kind: "script"; error: unknown }
  /** Minule spadl celý program. */
  | { kind: "crash"; crash: Crash }
  /** Okno se samo načetlo znovu (spadl prohlížeč, ve kterém program běží). */
  | { kind: "reload" }
  /** Příkaz jádra běží podezřele dlouho. */
  | { kind: "slow"; command: string }
  /** Popis na žádost z nabídky. */
  | { kind: "manual" };

/** Pád jádra zapsaný při pádu (`features/diagnostics.rs`). */
export interface Crash {
  version: string;
  /** Milisekundy od roku 1970. */
  at: number;
  thread: string;
  /** Soubor a řádek ve zdrojovém kódu. */
  place: string;
  message: string;
  commands: string[];
}

export interface SystemInfo {
  os: string;
  arch: string;
  webview: string;
  package: string;
}

/** Co se do popisu bere z okna. */
export interface State {
  version: string;
  system: SystemInfo | null;
  language: string;
  /** Velikost okna, písmo, motiv. */
  window: string;
  /** Otevřená záložka a okna. */
  where: string;
  /** Rodokmen v číslech, null = žádný není otevřený. */
  tree: string | null;
  started: number;
  log: Entry[];
  pending: Pending[];
  /** Chyby, které přišly předtím. */
  earlier: { at: number; error: unknown }[];
  previous: Run | null;
  words: Set<string>;
}

const two = (n: number) => String(n).padStart(2, "0");
const clock = (ms: number) => {
  const d = new Date(ms);
  return `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
};
const day = (ms: number) => {
  const d = new Date(ms);
  return `${d.getDate()}. ${d.getMonth() + 1}. ${d.getFullYear()} ${clock(ms)}`;
};

/** Druh a text chyby; hlášky z jádra mají místo druhu kód. */
export function errorLine(error: unknown, words: Set<string>): string {
  if (error instanceof Error || (typeof DOMException !== "undefined" && error instanceof DOMException)) {
    return `${error.name}: ${redact(error.message, error instanceof Error ? error.name : "DOMException", words)}`;
  }
  const e = error as { code?: unknown; message?: unknown } | null | undefined;
  const text = typeof error === "string" ? error : typeof e?.message === "string" ? e.message : typeof error;
  return `${typeof e?.code === "string" ? `z jádra [${e.code}]` : "bez druhu"}: ${redact(text, "", words)}`;
}

function errorBlock(error: unknown, words: Set<string>): string[] {
  const frames = stackFrames(error instanceof Error ? error.stack : undefined);
  return [`Chyba: ${errorLine(error, words)}`, ...(frames.length ? ["Stopa:", ...frames.map((f) => `  ${f}`)] : ["Stopa: není"])];
}

const entry = (e: Entry) => `  ${clock(e.at)} ${e.text}${e.n > 1 ? ` ×${e.n}` : ""}`;

function what(p: Problem): string {
  if (p.kind === "render") return `nevykreslilo se: ${p.where}`;
  if (p.kind === "script") return "nezachycená chyba v okně";
  if (p.kind === "crash") return "pád programu při minulém spuštění";
  if (p.kind === "reload") return "okno spadlo a samo se načetlo znovu";
  if (p.kind === "slow") return `dlouho běží příkaz ${p.command}`;
  return "popis na žádost";
}

export function buildReport(p: Problem, s: State, now = Date.now()): string {
  const sys = s.system;
  const out = [
    `Atavia ${s.version}, ${sys ? `${sys.os}, ${sys.arch}, ${sys.package}` : "systém nezjištěn"}, jazyk ${s.language}`,
    `Prohlížeč: ${sys?.webview ?? "?"}; okno ${s.window}`,
    `Kdy: ${day(now)}, program běží ${Math.round((now - s.started) / 60_000)} min`,
    `Co: ${what(p)}`,
    `Kde: ${s.where || "?"}`,
    `Rodokmen: ${s.tree ?? "není otevřený"}`,
  ];
  if (p.kind === "render" || p.kind === "script") out.push(...errorBlock(p.error, s.words));
  if (p.kind === "crash") {
    const c = p.crash;
    out.push(
      `Chyba: ${redact(c.message, "", s.words)}`,
      `Místo v kódu: ${c.place}, vlákno ${c.thread}, verze ${c.version}, ${day(c.at)}`,
      `Poslední příkazy jádra: ${c.commands.join(", ") || "žádné"}`,
    );
  }
  if (s.pending.length) out.push(`Právě běží: ${s.pending.map((x) => `${x.command} ${Math.round((now - x.since) / 1000)} s`).join(", ")}`);
  if (s.earlier.length) {
    out.push("Dřívější chyby:");
    for (const e of s.earlier) out.push(`  ${clock(e.at)} ${errorLine(e.error, s.words)}`, ...stackFrames(e.error instanceof Error ? e.error.stack : undefined, 6).map((f) => `    ${f}`));
  }
  if (s.previous && p.kind !== "render" && p.kind !== "script") {
    out.push(`Minulé spuštění (${s.previous.version}, ${day(s.previous.started)}) neskončilo řádně, naposledy:`, ...s.previous.log.map(entry));
  }
  out.push("Naposledy:", ...s.log.slice(-30).map(entry));
  return out.join("\n");
}
