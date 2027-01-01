// Na Macu patří nabídky do systémové lišty nahoře na obrazovce, ne do okna programu.
// Systémová lišta se staví ze stejného rozložení (layout.ts) jako lišta v okně, takže se
// nic neudržuje dvakrát. Na Windows a Linuxu zůstává lišta v okně (MenuBar.svelte).
import { Menu, type MenuItemOptions, type PredefinedMenuItemOptions, type SubmenuOptions } from "@tauri-apps/api/menu";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { t } from "$lib/i18n";
import { plainText, tidy, type MenuEntry, type MenuItem, type TopMenu } from "./types";

type Item = MenuItemOptions | SubmenuOptions | PredefinedMenuItemOptions;

/** Program běží na Macu (tam má nabídky v systémové liště). */
export const nativeMenus = typeof navigator !== "undefined" && /Mac/.test(navigator.platform) && "__TAURI_INTERNALS__" in window;

/** Zkratky, které na Macu obsluhuje systémová lišta (hlavní okno je pak samo neobsluhuje). */
export const nativeShortcut = (e: KeyboardEvent) =>
  nativeMenus &&
  !e.altKey &&
  ((e.metaKey && !e.ctrlKey && ["n", "o", "p", ",", "z", "+", "=", "-", "0"].includes(e.key.toLowerCase())) ||
    // Zálohovat znovu
    (e.metaKey && !e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "s") ||
    (e.ctrlKey && !e.metaKey && !e.shiftKey && e.key.toLowerCase() === "w"));

/** Kurzor je v textovém poli: Zpět a Znovu pak patří psanému textu, ne rodokmenu. */
function typing(): boolean {
  const el = document.activeElement as HTMLElement | null;
  return !!el?.closest("input, textarea, select, [contenteditable]");
}

const sep: PredefinedMenuItemOptions = { item: "Separator" };

/**
 * Jak systémová lišta ukáže každý údaj položky z MenuEntry. Obě lišty (v okně a na Macu)
 * se staví ze stejných dat; když v MenuEntry přibude údaj, kontrola typů (npm run check)
 * tu selže, dokud se nedoplní, jak se má ukázat i tady. Nic se tak nedá zapomenout.
 */
const FIELDS: { [K in keyof MenuItem]-?: string } = {
  separator: "oddělovač (Separator)",
  label: "text položky (plainText)",
  detail: "za pomlčkou v textu (plainText), systémová nabídka neumí šedý text",
  badge: "v závorce za textem (plainText)",
  title: "systémová nabídka bublinu nemá; Zpět a Znovu mají krok i v liště v okně jen v bublině",
  shortcut: "jen popis pro lištu v okně; na Macu ji vypíše systém podle accel",
  accel: "accelerator",
  id: "podle něj se položka přesune (Nastavení, O programu a Ukončit do nabídky programu) a za Znovu přijdou systémové položky schránky",
  disabled: "enabled",
  feature: "podle něj se přesune O programu",
  action: "action",
  submenu: "items",
};
void FIELDS;

/** Položky jedné nabídky. Nadpis skupiny je zašedlá položka pod čarou (na začátku bez čáry). */
function convertAll(entries: MenuEntry[]): Item[] {
  return entries.flatMap((e, i) => (e.separator && e.heading ? [...(i ? [sep] : []), { text: e.heading, enabled: false }] : [convert(e)]));
}

function convert(entry: MenuEntry): Item {
  if (entry.separator) return sep;
  // systémová nabídka neumí šedý text, doplněk (např. složka rodokmenu) jde za pomlčku
  const text = plainText(entry);
  if (entry.submenu) return { text, enabled: !entry.disabled, items: convertAll(entry.submenu) };
  let action = entry.action;
  let enabled = !entry.disabled;
  // ⌘Z v textovém poli vrací psaní, jinak krok v rodokmenu
  if (entry.id === "undo" || entry.id === "redo") {
    const own = entry.action;
    const cmd = entry.id;
    enabled = true;
    action = () => (typing() ? document.execCommand(cmd) : !entry.disabled && own?.());
  }
  return { text, enabled, accelerator: entry.accel, action: action ? () => action() : undefined };
}

/** Sestaví systémovou lištu z nabídek okna. */
function build(menus: TopMenu[]): Item[] {
  const m = t().menu;
  const all = menus.flatMap((x) => x.items);
  const pick = (pred: (e: MenuEntry) => boolean) => all.find((e) => !e.separator && pred(e));
  const settings = pick((e) => !e.separator && e.id === "settings");
  const about = pick((e) => !e.separator && e.feature === "about");
  const quit = pick((e) => !e.separator && e.id === "quit");
  // Nastavení a O programu patří na Macu do nabídky programu,
  // Ukončit (Soubor › Ukončit v okně) je na Macu poslední v nabídce programu
  const moved = new Set([settings, about, quit]);
  const strip = (items: MenuEntry[]): MenuEntry[] => tidy(items.filter((i) => !moved.has(i)));
  const appMenu: SubmenuOptions = {
    text: "Atavia 2",
    items: [
      ...(about ? [convert(about), sep] : []),
      ...(settings ? [convert(settings), sep] : []),
      { item: "Services", text: m.services },
      sep,
      { item: "Hide", text: m.hide },
      { item: "HideOthers", text: m.hideOthers },
      { item: "ShowAll", text: m.showAll },
      sep,
      // zavřením okna se program zeptá na neuložené změny jako při zavření křížkem
      // (potřebuje oprávnění core:window:allow-close; bez něj ⌘Q tiše nic neudělalo)
      quit ? { ...convert(quit), text: m.quit } : { text: m.quit, accelerator: "CmdOrCtrl+Q", action: () => void getCurrentWindow().close().catch((e) => console.error("Ukončit", e)) },
    ],
  };
  // Úpravy z rozložení (Zpět, Znovu, Rychlý skok, Hledat) doplní systémové Vyjmout, Kopírovat,
  // Vložit a Vybrat vše hned za Znovu
  const clipboard: Item[] = [
    sep,
    { item: "Cut", text: m.cut },
    { item: "Copy", text: m.copy },
    { item: "Paste", text: m.paste },
    { item: "SelectAll", text: m.selectAll },
  ];
  const withClipboard = (items: MenuEntry[]): Item[] => {
    const at = items.findIndex((e) => !e.separator && e.id === "redo") + 1;
    return [...convertAll(items.slice(0, at)), ...clipboard, ...convertAll(items.slice(at))];
  };
  const windowMenu: SubmenuOptions = {
    text: m.window,
    items: [
      { item: "Minimize", text: m.minimize },
      { item: "Maximize", text: m.zoom },
      { item: "Fullscreen", text: m.fullscreen },
      sep,
      // ⌘W zavře okno (a tím program) se stejným dotazem na neuložené změny jako křížek
      { item: "CloseWindow", text: m.closeWindow },
    ],
  };
  const top = menus.map((x): SubmenuOptions => ({
    text: x.badge ? `${x.label} (${x.badge})` : x.label,
    items: x.id === "edit" ? withClipboard(strip(x.items)) : convertAll(strip(x.items)),
  }));
  // pořadí jako v mac programech: program, Soubor, Úpravy, ostatní, Okno, Nápověda
  const help = top.pop()!;
  return [appMenu, ...top, windowMenu, help];
}

/** Položka systémové lišty pro test shody s lištou v okně. */
export interface OutlineItem {
  /** Cesta podnabídek pod horní nabídkou a text položky. */
  path: string;
  enabled: boolean;
}

/**
 * Obsah systémové lišty bez položek systému (Služby, Skrýt, Kopírovat …), jak by vypadala
 * pro dané nabídky. Test ovládání ji porovnává s lištou v okně (menu-sync.test.mjs).
 */
export function nativeOutline(menus: TopMenu[]): OutlineItem[] {
  const out: OutlineItem[] = [];
  const walk = (items: Item[], prefix: string) => {
    for (const i of items) {
      if ("item" in i) continue;
      if ("items" in i && i.items) walk(i.items as Item[], `${prefix}${i.text} › `);
      else out.push({ path: prefix + i.text, enabled: i.enabled !== false });
    }
  };
  // horní nabídky se nepočítají: na Macu jsou některé položky jinde (Úpravy, nabídka programu)
  for (const top of build(menus)) if ("items" in top && top.items) walk(top.items as Item[], "");
  return out;
}

let current: Menu | null = null;
let pending: TopMenu[] | null = null;
let running = false;

/** Nastaví systémovou lištu podle nabídek okna (volá se po každé změně, staví se jen poslední stav). */
export async function setNativeMenus(menus: TopMenu[]) {
  pending = menus;
  if (running) return;
  running = true;
  try {
    while (pending) {
      const next = pending;
      pending = null;
      const menu = await Menu.new({ items: build(next) });
      await menu.setAsAppMenu();
      const old = current;
      current = menu;
      await old?.close();
    }
  } catch (e) {
    console.error("systémová lišta", e);
  } finally {
    running = false;
  }
}
