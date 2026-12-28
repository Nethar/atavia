// Hlídá chyby celého okna. Pouští se ještě před vykreslením programu (hooks.client.ts).
import { invoke } from "@tauri-apps/api/core";
import { language, preferredLanguage, setLanguage } from "$lib/i18n";
import { describeClick, ended, note, watchSlow } from "./log";
import { showPanel } from "./panel";
import { redact } from "./redact";
import { errorLine, type Crash, type Part } from "./report";
import { begin, rememberError, treeWords } from "./state";

/** V tomto okně už program jednou běžel (značka přežije jen znovunačtení, ne konec programu). */
const SESSION = "atavia.session";

/** Prohlížeč tím jen hlásí, že rozměry dopočítá v dalším snímku; nic se nestalo. */
const HARMLESS = /ResizeObserver loop/;

let leaving = false;
/** Poslední klik nebo klávesa: tatáž chyba bez zásahu uživatele se podruhé neukazuje. */
let acted = 0;
const shownAt = new Map<string, number>();

function uncaught(error: unknown) {
  if (leaving) return;
  console.error("Nezachycená chyba", error);
  const line = errorLine(error, treeWords());
  note(`nezachycená chyba: ${line}`);
  rememberError(error);
  const last = shownAt.get(line);
  if (last !== undefined && last > acted) return;
  shownAt.set(line, Date.now());
  showPanel({ kind: "script", error });
}

/** Část okna, která se nevykreslila (Guard.svelte). */
export function renderFailed(part: Part, where: string, error: unknown) {
  console.error(`Nevykreslilo se: ${where}`, error);
  note(`nevykreslilo se: ${where}`);
  rememberError(error);
}

/** Hláška, kterou okno ukázalo uživateli. */
export function noteMessage(text: string) {
  note(`hláška: ${redact(text, "", treeWords())}`);
}

export function watchErrors() {
  // Chrome jinak zapisuje jen 10 volání, a ta bývají celá uvnitř Svelte
  (Error as { stackTraceLimit?: number }).stackTraceLimit = 50;

  const previous = begin();
  let reloaded = false;
  try {
    reloaded = sessionStorage.getItem(SESSION) !== null;
    sessionStorage.setItem(SESSION, "1");
  } catch {
    // bez úložiště se pád okna nepozná
  }

  window.addEventListener("error", (e) => {
    if (!HARMLESS.test(e.message)) uncaught(e.error ?? e.message);
  });
  window.addEventListener("unhandledrejection", (e) => uncaught(e.reason));
  window.addEventListener("pagehide", () => {
    leaving = true;
    ended();
  });
  window.addEventListener(
    "click",
    (e) => {
      if (!(e.target instanceof Element)) return;
      // zavření hlášky ještě není nový pokus
      if (!e.target.closest("[data-problem]")) acted = Date.now();
      note(`klik ${describeClick(e.target)}`);
    },
    true,
  );
  window.addEventListener(
    "keydown",
    (e) => {
      acted = Date.now();
      // jen zkratky a ovládací klávesy, nikdy psaný text
      const combo = (e.ctrlKey || e.metaKey) && !e.altKey;
      if (combo ? /^[a-z0-9]$/i.test(e.key) : /^(Escape|Enter|Delete|F\d+)$/.test(e.key)) note(`klávesa ${combo ? "Ctrl/⌘ " : ""}${e.key}`);
    },
    true,
  );
  watchSlow((command) => showPanel({ kind: "slow", command }));
  watchFreeze();

  invoke<Crash | null>("take_crash")
    .then(async (crash) => {
      if (!crash && !(reloaded && previous)) return;
      // jazyk nastavuje až hlavní okno, hláška může přijít dřív
      if (language() !== preferredLanguage()) await setLanguage(preferredLanguage(), false);
      if (crash) showPanel({ kind: "crash", crash });
      // stránka, která spadla i s prohlížečem, na rozdíl od běžného načtení neohlásila konec
      else showPanel({ kind: "reload" });
    })
    .catch(() => null);
}

/** Zapíše, když okno několik sekund nereagovalo. */
function watchFreeze() {
  let last = Date.now();
  setInterval(() => {
    const now = Date.now();
    const late = now - last - 1000;
    last = now;
    // skryté okno časovače zpomaluje
    if (late > 5000 && !document.hidden) note(`okno ${Math.round(late / 1000)} s nereagovalo (nebo počítač spal)`);
  }, 1000);
}
