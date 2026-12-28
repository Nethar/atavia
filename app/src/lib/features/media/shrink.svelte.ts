// Velký obrázek jde do rodokmenu uložit úsporněji: PNG, BMP a TIFF jako JPG, velká fotka v JPG
// zmenšená. Podle nastavení se program zeptá (ShrinkAsk.svelte), zmenší ho rovnou, nebo ho nechá být.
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

/** Které ze souborů uložit úsporněji. Na víc souborů najednou se zeptá jednou. `photos` jsou rodinné
 * fotky; snímky pramenů sem nepatří, velké JPG se u nich zmenšit nenabízí. */
export async function chooseShrink(paths: string[], photos: string[] = []): Promise<string[]> {
  if (!paths.length || prefs().large === "never") return [];
  // když se úspora nezjistí, vloží se soubor, jak je
  const savings = await api.fileSavings(paths, photos).catch(() => []);
  const worth = paths.flatMap((path, i) => (savings[i] ? [{ path, name: fileName(path), ...savings[i] }] : []));
  return (await agreed(worth)) ? worth.map((w) => w.path) : [];
}

/** Totéž pro obrázky ze souboru GEDCOM: jedna otázka na celý soubor. Zjišťuje je `find`;
 * `null` = podle nastavení se nezjišťovaly. */
export async function shrinkLoaded(find: () => Promise<ImageSaving[]>): Promise<boolean | null> {
  if (prefs().large === "never") return null;
  return agreed(await find());
}

/** Podle nastavení převést rovnou, nebo se zeptat (jednou na všechny). */
async function agreed(images: ImageSaving[]): Promise<boolean> {
  if (!images.length) return false;
  if (prefs().large === "always") return true;
  const sum = (key: "before" | "after") => images.reduce((n, s) => n + s[key], 0);
  return new Promise<boolean>((answer) => {
    shrinkQuestion.open = { names: images.map((i) => i.name), before: sum("before"), after: sum("after"), answer };
  });
}

/** Odpověď na dotaz; `remember` ji použije i příště bez ptaní (změní se v Nastavení). */
export function answerShrink(yes: boolean, remember: boolean) {
  if (remember) savePrefs({ large: yes ? "always" : "never" });
  const question = shrinkQuestion.open;
  shrinkQuestion.open = null;
  question?.answer(yes);
}
