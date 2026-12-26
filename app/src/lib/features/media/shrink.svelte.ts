// Velký obrázek z disku (PNG, BMP, TIFF) jde do rodokmenu uložit jako úsporné JPG. Podle
// nastavení se program zeptá (ShrinkAsk.svelte), převede ho rovnou, nebo ho nechá být.
import { api, fileName, prefs, savePrefs } from "./api";

/** Obrázek, který se vyplatí převést: název a velikost teď a po převodu. */
export interface ImageSaving {
  name: string;
  before: number;
  after: number;
}

/** Otevřený dotaz: které soubory, jejich velikost teď a po převodu. */
interface Question {
  names: string[];
  before: number;
  after: number;
  answer: (yes: boolean) => void;
}

export const shrinkQuestion = $state({ open: null as Question | null });

/** Které ze souborů uložit jako JPG. Na víc souborů najednou se zeptá jednou. */
export async function chooseShrink(paths: string[]): Promise<string[]> {
  if (!paths.length || prefs().shrink === "never") return [];
  // když se úspora nezjistí, vloží se soubor, jak je
  const savings = await api.fileSavings(paths).catch(() => []);
  const worth = paths.flatMap((path, i) => (savings[i] ? [{ path, name: fileName(path), ...savings[i] }] : []));
  return (await agreed(worth)) ? worth.map((w) => w.path) : [];
}

/** Totéž pro obrázky ze souboru GEDCOM: jedna otázka na celý soubor. Zjišťuje je `find`;
 * `null` = podle nastavení se nezjišťovaly. */
export async function shrinkLoaded(find: () => Promise<ImageSaving[]>): Promise<boolean | null> {
  if (prefs().shrink === "never") return null;
  return agreed(await find());
}

/** Podle nastavení převést rovnou, nebo se zeptat (jednou na všechny). */
async function agreed(images: ImageSaving[]): Promise<boolean> {
  if (!images.length) return false;
  if (prefs().shrink === "always") return true;
  const sum = (key: "before" | "after") => images.reduce((n, s) => n + s[key], 0);
  return new Promise<boolean>((answer) => {
    shrinkQuestion.open = { names: images.map((i) => i.name), before: sum("before"), after: sum("after"), answer };
  });
}

/** Odpověď na dotaz; `remember` ji použije i příště bez ptaní (změní se v Nastavení). */
export function answerShrink(yes: boolean, remember: boolean) {
  if (remember) savePrefs({ shrink: yes ? "always" : "never" });
  const question = shrinkQuestion.open;
  shrinkQuestion.open = null;
  question?.answer(yes);
}
