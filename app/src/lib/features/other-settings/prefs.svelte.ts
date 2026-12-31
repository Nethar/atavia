// Jiná nastavení (Ancestry 1: Nastavení → Jiné): řazení podle ID,
// osoba po otevření rodokmenu, kontrola pravopisu.
// Stav je reaktivní, aby se seznam osob po uložení nastavení hned přeřadil.
const STORAGE_KEY = "otherSettings";

export interface OtherSettings {
  /** Řadit ID podle abecedy, i když jsou to čísla (10 před 9). */
  idAlphabetical: boolean;
  /** Rodokmen otevírat na domovské osobě, ne na naposledy prohlížené. */
  openOnHome: boolean;
  /** Nechat systém podtrhávat slova, která nezná (v jazyce, který si vybere sám). */
  spellcheck: boolean;
}

const DEFAULTS: OtherSettings = { idAlphabetical: false, openOnHome: false, spellcheck: true };

function load(): OtherSettings {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Partial<OtherSettings>;
    return {
      idAlphabetical: typeof raw.idAlphabetical === "boolean" ? raw.idAlphabetical : DEFAULTS.idAlphabetical,
      openOnHome: typeof raw.openOnHome === "boolean" ? raw.openOnHome : DEFAULTS.openOnHome,
      spellcheck: typeof raw.spellcheck === "boolean" ? raw.spellcheck : DEFAULTS.spellcheck,
    };
  } catch {
    return { ...DEFAULTS };
  }
}

const state = $state(load());

/** Atribut na <html> dědí všechna pole v programu; bez něj platí chování systému. */
function applySpellcheck(): void {
  if (typeof document === "undefined") return;
  if (state.spellcheck) document.documentElement.removeAttribute("spellcheck");
  else document.documentElement.setAttribute("spellcheck", "false");
}
applySpellcheck();

export function otherSettings(): OtherSettings {
  return state;
}

export function saveOtherSettings(s: OtherSettings): void {
  state.idAlphabetical = s.idAlphabetical;
  state.openOnHome = s.openOnHome;
  state.spellcheck = s.spellcheck;
  applySpellcheck();
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(s));
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Porovnání ID pro řazení seznamu osob. */
export function compareIdent(a: string, b: string): number {
  return a.localeCompare(b, "cs", { numeric: !state.idAlphabetical });
}
