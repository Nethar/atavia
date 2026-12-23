// Klávesové zkratky v textech podle platformy: na Macu symboly ⌃ ⌥ ⇧ ⌘ (např. ⇧⌘Z),
// ve Windows a Linuxu slova (Ctrl+Shift+Z, v němčině Strg). Texty píšou zkratku
// jako {{Mod+Z}}: Mod je ⌘ na Macu a Ctrl jinde, Ctrl je vždy klávesa Control.
import { language } from "$lib/i18n";

export const isMac = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);
export const isWindows = typeof navigator !== "undefined" && /Win/.test(navigator.platform);

const MAC: Record<string, string> = { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Mod: "⌘" };
/** Pořadí modifikátorů v nabídkách macOS. */
const MAC_ORDER = ["Ctrl", "Alt", "Shift", "Mod"];
const KEY_NAMES: Record<string, string> = { Plus: "+", Minus: "−" };

/** Zkratka pro zobrazení, např. shortcut("Mod+Shift+Z") → „⇧⌘Z“ / „Ctrl+Shift+Z“.
 *  „Redo“ je Znovu: ⇧⌘Z na Macu, Ctrl+Y jinde; „Screenshot“ výřez obrazovky do schránky.
 *  Bez klávesy („Mod“) jen modifikátor. */
export function shortcut(spec: string, mac = isMac): string {
  if (spec === "Redo") return mac ? "⇧⌘Z" : shortcut("Mod+Y", false);
  // výřez obrazovky do schránky
  if (spec === "Screenshot") return mac ? "⌃⇧⌘4" : isWindows ? "Win+Shift+S" : "Shift+PrtSc";
  const parts = spec.split("+");
  const mods = parts.filter((p) => p in MAC);
  const rest = parts.filter((p) => !(p in MAC));
  const key = rest.map((k) => KEY_NAMES[k] ?? k).join("+");
  if (mac) {
    const ordered = MAC_ORDER.filter((m) => mods.includes(m)).map((m) => MAC[m]);
    return ordered.join("") + key;
  }
  const ctrl = language() === "de" ? "Strg" : "Ctrl";
  const words = mods.map((m) => (m === "Mod" || m === "Ctrl" ? ctrl : m));
  if (!key) return words.join("+");
  // „Ctrl +“ a „Ctrl −“ s mezerou, ať se znaménko neplete se spojovníkem
  return words.length ? words.join("+") + (key === "+" || key === "−" ? " " : "+") + key : key;
}

/** Nahradí v textu zkratky {{…}} jejich podobou pro tuto platformu. */
export function withKeys(text: string, mac = isMac): string {
  return text.replace(/\{\{([^}]+)\}\}/g, (_, spec: string) => shortcut(spec, mac));
}
