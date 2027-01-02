// Hláška o chybě. Skládá se přímo z prvků stránky, bez Svelte: musí se ukázat a fungovat,
// i když se zbytek okna přestal překreslovat.
import { openUrl } from "@tauri-apps/plugin-opener";
import { saveBeforeClosing } from "$lib/leave";
import type { Part, Problem } from "./report";
import { currentReport, currentTreePath } from "./state";
import { ended } from "./log";
import { tx } from "./texts";

// složeno po částech, aby adresu nesbírali roboti
const EMAIL = ["atavia", "atavia.cz"].join("@");
/** Rodokmen, který se má po načtení okna znovu otevřít. */
const REOPEN = "atavia.reopen";
/** Jak dlouho se čeká na uložení rozepsaného, než jde okno načíst i bez něj. */
const SAVE_WAIT_MS = 5000;

const CSS = `
.problem { color: var(--ink, #1b2230); line-height: 1.45; }
.problem h2 { margin: 0 0 0.4rem; font-size: 1.1rem; font-family: var(--font-name); }
.problem p { margin: 0 0 0.6rem; }
.problem .muted { color: var(--muted, #69717d); }
.problem .link { border: none; background: transparent; padding: 0; color: var(--accent, #2f66d8); text-decoration: underline; }
.problem textarea { display: block; box-sizing: border-box; width: 100%; height: 13rem; margin: 0.4rem 0 0.2rem; resize: vertical;
  font: 0.8rem/1.4 ui-monospace, Menlo, Consolas, monospace; white-space: pre; user-select: text; -webkit-user-select: text; }
.problem [hidden] { display: none; }
.problem .buttons { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.8rem; }
.problem.floating { position: fixed; top: 3.5rem; left: 50%; transform: translateX(-50%); z-index: 900; box-sizing: border-box;
  width: min(36rem, 94vw); max-height: calc(100vh - 5rem); overflow-y: auto; padding: 1rem 1.2rem;
  background: var(--panel, #fff); border: 1px solid var(--danger, #c0392b); border-radius: var(--radius-lg, 14px);
  box-shadow: var(--shadow-lg, 0 24px 60px rgb(0 0 0 / 0.3)); }
.problem.floating.calm { border-color: var(--border-strong, #c9d0db); }
.problem.inline { max-width: 36rem; margin: 1rem; padding: 1rem 1.2rem; background: var(--panel, #fff);
  border: 1px solid var(--danger, #c0392b); border-radius: var(--radius-lg, 14px); }
`;

type Child = Node | string;
function node<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, ...children: Child[]): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (className) e.className = className;
  e.append(...children);
  return e;
}
function button(label: string, className: string, onclick: (b: HTMLButtonElement) => void): HTMLButtonElement {
  const b = node("button", className, label);
  b.type = "button";
  b.addEventListener("click", () => onclick(b));
  return b;
}

const PART: Record<Part, () => string> = {
  card: () => tx().card,
  tree: () => tx().tree,
  list: () => tx().list,
  window: () => tx().window,
  other: () => tx().other,
};

/** Nadpis a věty hlášky. */
function words(p: Problem): { title: string; lines: string[] } {
  const s = tx();
  switch (p.kind) {
    case "render":
      return { title: s.title, lines: [`${PART[p.part]()} ${s.blame} ${p.part === "card" ? s.cardHint : s.retryHint}`] };
    case "script":
      return { title: s.title, lines: [`${s.script} ${s.blame}`, s.reloadHint] };
    case "crash":
      return { title: s.crashTitle, lines: [`${s.crash} ${s.blame}`] };
    case "reload":
      return { title: s.reloadedTitle, lines: [`${s.reloaded} ${s.blame}`] };
    case "slow":
      return { title: s.slowTitle, lines: [s.slow] };
    case "manual":
      return { title: s.manualTitle, lines: [s.manual] };
  }
}

async function copy(text: string, area: HTMLTextAreaElement): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    // schránka odmítla: starší způsob přes označený text
    const hidden = area.hidden;
    area.hidden = false;
    area.select();
    document.execCommand("copy");
    area.hidden = hidden;
  }
}

/** Znovu načte okno; nejdřív uloží rozepsané, druhý klik po chvíli už na uložení nečeká. */
function reload(b: HTMLButtonElement) {
  const go = () => {
    const path = currentTreePath();
    try {
      if (path) sessionStorage.setItem(REOPEN, path);
    } catch {
      // rodokmen se po načtení otevře ručně
    }
    ended();
    location.reload();
  };
  if (b.dataset.saving) return go();
  b.dataset.saving = "1";
  b.disabled = true;
  b.textContent = tx().saving;
  setTimeout(() => {
    b.disabled = false;
    b.textContent = tx().reloadNow;
  }, SAVE_WAIT_MS);
  saveBeforeClosing("tree").then(go, go);
}

/** Rodokmen otevřený před načtením okna po chybě (jen jednou). */
export function takeReopen(): string | null {
  try {
    const path = sessionStorage.getItem(REOPEN);
    sessionStorage.removeItem(REOPEN);
    return path;
  } catch {
    return null;
  }
}

/** Naplní `host` hláškou. Popis chyby se sestaví hned, dokud je stav okna takový, jaký byl. */
export function fillPanel(host: HTMLElement, p: Problem, actions: { retry?: () => void; close?: () => void }) {
  if (!document.getElementById("problem-style")) {
    const style = node("style", "", CSS);
    style.id = "problem-style";
    document.head.append(style);
  }
  const s = tx();
  const { title, lines } = words(p);
  const area = node("textarea", "");
  area.readOnly = true;
  area.hidden = p.kind !== "manual";
  area.value = currentReport(p);
  // systém a webview se zjišťují na pozadí, popis se doplní
  currentReport.ready.then(() => (area.value = currentReport(p)));

  const email = button(EMAIL, "link", () => void openUrl(`mailto:${EMAIL}?subject=Atavia%202`).catch(() => null));
  const show = button(s.show, "link", () => (area.hidden = !area.hidden));
  const buttons = node(
    "div",
    "buttons",
    button(s.copy, "primary", (b) => {
      void copy(area.value, area).then(() => {
        b.textContent = s.copied;
        setTimeout(() => (b.textContent = s.copy), 2000);
      });
    }),
  );
  if (actions.retry) buttons.append(button(s.retry, "", actions.retry));
  if (p.kind === "script") buttons.append(button(s.reload, "", reload));
  if (actions.close) buttons.append(button(s.close, "", actions.close));

  host.setAttribute("role", "alert");
  host.dataset.problem = p.kind;
  host.replaceChildren(
    node("h2", "", title),
    ...lines.map((l) => node("p", "", l)),
    node("p", "", `${s.send} `, email, "."),
    node("p", "muted", `${s.privacy} `, ...(p.kind === "manual" ? [] : [show])),
    area,
    buttons,
  );
}

let shown: HTMLElement | null = null;

/** Hláška nad oknem. Je vždy jedna: první chyba bývá příčinou dalších, ty jsou v jejím popisu. */
export function showPanel(p: Problem, actions: { retry?: () => void; close?: () => void } = {}): () => void {
  // chyba má přednost před poznámkou, že něco trvá dlouho, a před hláškou otevřenou z nabídky
  const calm = (kind: string | undefined) => kind === "slow" || kind === "manual";
  if (shown) {
    if (!calm(shown.dataset.problem) && calm(p.kind)) return () => {};
    if (!calm(shown.dataset.problem) && p.kind === "script") return () => {};
    shown.remove();
  }
  const host = node("div", `problem floating${calm(p.kind) ? " calm" : ""}`);
  const hide = () => {
    host.remove();
    if (shown === host) shown = null;
  };
  fillPanel(host, p, {
    retry: actions.retry && (() => (hide(), actions.retry!())),
    close: () => (hide(), actions.close?.()),
  });
  document.body.append(host);
  shown = host;
  return hide;
}
