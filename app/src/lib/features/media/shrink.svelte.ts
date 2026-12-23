// Velký obrázek z disku (PNG, BMP, TIFF) jde do rodokmenu uložit jako úsporné JPG. Podle
// nastavení se program zeptá (ShrinkAsk.svelte), převede ho rovnou, nebo ho nechá být.
import { api, prefs, savePrefs } from "./api";

/** Otevřený dotaz: kolik souborů, jejich velikost teď a po převodu. */
interface Question {
  paths: string[];
  before: number;
  after: number;
  answer: (yes: boolean) => void;
}

export const shrinkQuestion = $state({ open: null as Question | null });

/** Které ze souborů uložit jako JPG. Na víc souborů najednou se zeptá jednou. */
export async function chooseShrink(paths: string[]): Promise<string[]> {
  const mode = prefs().shrink;
  if (!paths.length || mode === "never") return [];
  // když se úspora nezjistí, vloží se soubor, jak je
  const savings = await api.fileSavings(paths).catch(() => []);
  const worth = paths.filter((_, i) => savings[i]);
  if (!worth.length || mode === "always") return worth;
  const sum = (key: "before" | "after") => savings.reduce((n, s) => n + (s?.[key] ?? 0), 0);
  const yes = await new Promise<boolean>((answer) => {
    shrinkQuestion.open = { paths: worth, before: sum("before"), after: sum("after"), answer };
  });
  return yes ? worth : [];
}

/** Odpověď na dotaz; `remember` ji použije i příště bez ptaní (změní se v Nastavení). */
export function answerShrink(yes: boolean, remember: boolean) {
  if (remember) savePrefs({ shrink: yes ? "always" : "never" });
  const question = shrinkQuestion.open;
  shrinkQuestion.open = null;
  question?.answer(yes);
}
