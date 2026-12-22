// Jiná nastavení (Ancestry 1: Nastavení → Jiné): řazení podle ID,
// osoba po otevření rodokmenu.
// Stav je reaktivní, aby se seznam osob po uložení nastavení hned přeřadil.
const STORAGE_KEY = "otherSettings";

export interface OtherSettings {
  /** Řadit ID podle abecedy, i když jsou to čísla (10 před 9). */
  idAlphabetical: boolean;
  /** Rodokmen otevírat na domovské osobě, ne na naposledy prohlížené. */
  openOnHome: boolean;
}

const DEFAULTS: OtherSettings = { idAlphabetical: false, openOnHome: false };

function load(): OtherSettings {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Partial<OtherSettings>;
    return {
      idAlphabetical: typeof raw.idAlphabetical === "boolean" ? raw.idAlphabetical : DEFAULTS.idAlphabetical,
      openOnHome: typeof raw.openOnHome === "boolean" ? raw.openOnHome : DEFAULTS.openOnHome,
    };
  } catch {
    return { ...DEFAULTS };
  }
}

const state = $state(load());

export function otherSettings(): OtherSettings {
  return state;
}

export function saveOtherSettings(s: OtherSettings): void {
  state.idAlphabetical = s.idAlphabetical;
  state.openOnHome = s.openOnHome;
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
