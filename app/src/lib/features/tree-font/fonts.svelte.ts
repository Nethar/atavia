// Písmo stromu (Vzhled boxů → Písmo). Soubory jsou tytéž, kterými jádro kreslí tisk, PDF a PNG,
// takže boxy změřené v okně sedí i na papíře. Načtou se, až když je některý strom potřebuje.
import garamondBold from "../../../../../crates/atavia-core/fonts/AtaviaGaramond-Bold.ttf?url";
import garamond from "../../../../../crates/atavia-core/fonts/AtaviaGaramond-Regular.ttf?url";
import narrowBold from "../../../../../crates/atavia-core/fonts/AtaviaNarrow-Bold.ttf?url";
import narrow from "../../../../../crates/atavia-core/fonts/AtaviaNarrow-Regular.ttf?url";
import scriptBold from "../../../../../crates/atavia-core/fonts/AtaviaScript-Bold.ttf?url";
import script from "../../../../../crates/atavia-core/fonts/AtaviaScript-Regular.ttf?url";
import serifBold from "../../../../../crates/atavia-core/fonts/AtaviaSerif-Bold.ttf?url";
import serif from "../../../../../crates/atavia-core/fonts/AtaviaSerif-Regular.ttf?url";
import typewriterBold from "../../../../../crates/atavia-core/fonts/AtaviaTypewriter-Bold.ttf?url";
import typewriter from "../../../../../crates/atavia-core/fonts/AtaviaTypewriter-Regular.ttf?url";

/** Písmo jiné než běžné (běžné = písmo programu, v tisku Noto Sans). */
export const TREE_FONTS = ["narrow", "serif", "classic", "typewriter", "script"] as const;
export type TreeFont = (typeof TREE_FONTS)[number];

/** `family` je název písma v jádru (render.rs), `generic` náhrada v prohlížeči SVG, který vložené písmo neumí. */
const FONTS: Record<TreeFont, { family: string; generic: string; regular: string; bold: string }> = {
  narrow: { family: "Atavia Narrow", generic: "sans-serif", regular: narrow, bold: narrowBold },
  serif: { family: "Atavia Serif", generic: "serif", regular: serif, bold: serifBold },
  classic: { family: "Atavia Garamond", generic: "serif", regular: garamond, bold: garamondBold },
  typewriter: { family: "Atavia Typewriter", generic: "monospace", regular: typewriter, bold: typewriterBold },
  script: { family: "Atavia Script", generic: "cursive", regular: script, bold: scriptBold },
};

export function treeFont(v: unknown): TreeFont | undefined {
  return TREE_FONTS.find((f) => f === v);
}

/** Načtená písma: po načtení se šířky boxů samy spočítají znovu. */
const loaded = $state<Partial<Record<TreeFont, boolean>>>({});
const started = new Set<TreeFont>();

function load(font: TreeFont) {
  if (started.has(font) || typeof FontFace === "undefined") return;
  started.add(font);
  const { family, regular, bold } = FONTS[font];
  const faces = [new FontFace(family, `url("${regular}")`, { weight: "400" }), new FontFace(family, `url("${bold}")`, { weight: "700" })];
  Promise.all(faces.map((f) => f.load()))
    .then(() => {
      for (const f of faces) document.fonts.add(f);
      loaded[font] = true;
    })
    // bez písma zůstane strom v běžném; příště se zkusí znovu
    .catch(() => started.delete(font));
}

/** Rodina písma pro měření textu, dokud není načtené, undefined (měří se běžným). */
export function measuredFamily(font: TreeFont | undefined): string | undefined {
  if (!font) return undefined;
  load(font);
  return loaded[font] ? `"${FONTS[font].family}"` : undefined;
}

/** Styl plochy stromu: písmo zdědí všechny texty v ní. Běžné písmo nic nemění. */
export function treeFontStyle(font: TreeFont | undefined): string | undefined {
  if (!font) return undefined;
  load(font);
  const family = `"${FONTS[font].family}", var(--font)`;
  return `font-family: ${family}; --font-name: ${family}; --tree-bold: 700`;
}

/** Písmo v SVG pro tisk a export. */
export function printFamily(font: TreeFont | undefined): string {
  return font ? `${FONTS[font].family}, Noto Sans, ${FONTS[font].generic}` : "Noto Sans";
}
