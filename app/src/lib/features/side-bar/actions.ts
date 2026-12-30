// Akce, ze kterých si člověk vybírá vlastní tlačítka do levého pruhu. Všechny jsou i v nabídkách:
// odtud se bere, co udělají a jestli jsou zrovna k dispozici. Patří sem jen to, co má smysl
// spouštět často (heslo nebo rozdělení rodokmenu ne).
import type { IconName } from "$lib/Icon.svelte";
import type { MenuEntry, MenuItem, TopMenu } from "$lib/menu/types";

export const MAX_ACTIONS = 10;

/** `entries` jsou id položek nabídky (vestavěných i funkcí); použije se první, která jde spustit. */
export const ACTIONS = [
  { id: "evidence", group: "check", icon: "proven", entries: ["evidence"] },
  { id: "gaps", group: "check", icon: "missing", entries: ["gaps"] },
  { id: "audit", group: "check", icon: "checks", entries: ["audit"] },
  { id: "sources", group: "check", icon: "source", entries: ["sources"] },
  { id: "media", group: "check", icon: "photo", entries: ["media"] },
  { id: "fan", group: "look", icon: "fan", entries: ["fanChart"] },
  { id: "map", group: "look", icon: "map", entries: ["map"] },
  { id: "stats", group: "look", icon: "stats", entries: ["stats"] },
  { id: "anniversaries", group: "look", icon: "calendar", entries: ["anniversaries"] },
  { id: "print", group: "make", icon: "print", entries: ["printTree"] },
  { id: "web", group: "make", icon: "web", entries: ["web-export"] },
  { id: "video", group: "make", icon: "video", entries: ["video-export"] },
  { id: "book", group: "make", icon: "book", entries: ["family-book"] },
  { id: "merge", group: "files", icon: "fileAdd", entries: ["merge-trees"] },
  { id: "import", group: "files", icon: "fileIn", entries: ["gedcom-import"] },
  { id: "export", group: "files", icon: "fileOut", entries: ["gedcom-export"] },
  { id: "backupFolder", group: "files", icon: "folderIn", entries: ["folder-export"] },
  // rovnou do stejné složky jako minule; dokud žádná není, otevře okno
  { id: "backup", group: "files", icon: "backup", entries: ["folder-export-now", "folder-export"] },
] as const satisfies readonly { id: string; group: string; icon: IconName; entries: readonly string[] }[];

export type ActionId = (typeof ACTIONS)[number]["id"];
export type ActionGroup = (typeof ACTIONS)[number]["group"];
export const GROUPS: ActionGroup[] = ["check", "look", "make", "files"];

/** Položky nabídek, které akci provedou, v pořadí `entries`. */
export function menuItem(menus: TopMenu[], id: ActionId): MenuItem | undefined {
  const all: MenuItem[] = [];
  const walk = (list: MenuEntry[]) => {
    for (const e of list) {
      if (e.separator) continue;
      all.push(e);
      if (e.submenu) walk(e.submenu);
    }
  };
  for (const m of menus) walk(m.items);
  const found = ACTIONS.find((a) => a.id === id)!.entries.flatMap((entry) => all.filter((e) => e.id === entry || e.feature === entry));
  return found.find((e) => !e.disabled) ?? found[0];
}
