// Rozložení horní lišty: které funkce patří do které nabídky a v jakém pořadí.
//
// Funkce z registru (features/<funkce>/index.ts) se sem zapisují svým id. Funkce,
// která tu ještě uvedená není, se ukáže sama podle svého `menu`:
//   "file" → Soubor › Importovat, "export" → Tisk a export, "tools" → Přehledy.
// Nová funkce tedy v nabídce nikdy nechybí; zařazení na lepší místo je jen úprava tohoto souboru.
import { features } from "$lib/features/registry";
import type { Feature } from "$lib/features/types";
import { tx as evidenceTx } from "$lib/features/evidence/texts";
import { tx as coverageTx } from "$lib/features/coverage/texts";
import { font } from "$lib/features/theme/fontSize.svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isPortable } from "$lib/features/portable/portable";
import { t } from "$lib/i18n";
import { isMac, shortcut } from "$lib/keys";
import { fileName, folderHint } from "$lib/recent";
import { tidy, type MenuEntry, type TopMenu } from "./types";

/** Vestavěné příkazy hlavního okna (nejsou to funkce z registru). */
export interface MenuActions {
  newTree: () => void;
  open: () => void;
  saveAs: () => void;
  /** Uloží kopii do dalšího souboru a zůstane v původním. */
  saveCopy: () => void;
  undo: () => void;
  redo: () => void;
  close: () => void;
  openRecent: (path: string) => void;
  treeInfo: () => void;
  /** Okno Historie a zálohy, záložka Změny. */
  history: () => void;
  /** Totéž okno na záložce Zálohy; bez otevřeného rodokmenu zálohy všech. */
  restore: () => void;
  settings: () => void;
  feature: (f: Feature) => void;
  /** Rychlý skok: najít osobu nebo funkci (Ctrl+K, ⌘K). */
  jump: () => void;
  /** Přepne na strom a otevře jeho tisk a export. */
  printTree: () => void;
  /** Strom předků vybrané osoby se zapnutou volbou Co je doložené. */
  evidence: () => void;
  /** Vějíř vybrané osoby se zapnutou volbou Pokrytí. */
  coverage: () => void;
  /** Přepne na strom, druh Vějíř. */
  fanChart: () => void;
  /** Velikost písma (přiblížení okna): o stupeň větší, menší, normální. */
  zoom: (dir: "in" | "out" | "reset") => void;
}

export interface MenuState {
  hasTree: boolean;
  /** Je vybraná osoba, od které se dá ukázat strom. */
  hasPerson: boolean;
  busy: boolean;
  /** Lze se vrátit v historii změn (Zpět nebo Znovu). */
  hasHistory: boolean;
  /** Popis kroku, který vrátí Zpět (null = není co vracet). */
  undo: string | null;
  /** Popis kroku, který zopakuje Znovu. */
  redo: string | null;
  recent: { path: string; name: string }[];
  /** Počet upozornění z převodu rodokmenu (ukazuje se u Údajů o rodokmenu). */
  warnings: number;
}

/** Zvláštní místa v rozložení. */
type Slot = "-" | "#jump" | "#evidence" | "#coverage" | "#printTree" | "#fanChart" | "#textSize" | "#biography" | "#new" | "#open" | "#recent" | "#saveAs" | "#saveCopy" | "#close" | "#undo" | "#redo" | "#import" | "#export" | "#treeInfo" | "#history" | "#restore" | "#settings" | "#quit" | "#tools";

/** Nadpisy skupin; v rozložení se píšou s dvojtečkou, třeba ":save". */
type Heading = "save" | "manyPeople" | "parts" | "complete" | "correct" | "paper" | "relatives" | "otherPrograms";

/**
 * Pořadí položek; "-" je oddělovač, ":název" nadpis skupiny, ostatní řetězce jsou id funkcí.
 * Každá nabídka má jeden účel, podle něj se do ní zařazují i nové funkce:
 *   Soubor – otevřít, uložit a zálohovat, Úpravy – vrátit, najít a měnit víc osob najednou,
 *   Rodokmen – co v něm je, Kontrola – co doplnit a co opravit, Přehledy – jen se podívat,
 *   Tisk a export – co z rodokmenu vyrobí papír, web nebo soubor pro jiný program.
 */
const LAYOUT: Record<"file" | "edit" | "tree" | "check" | "views" | "create" | "help", (Slot | `:${Heading}` | string)[]> = {
  file: [
    "#new", "#open", "#recent", "#import",
    ":save", "#saveAs", "#saveCopy", "folder-export", "folder-export-now", "#restore", "-",
    "#settings", "#textSize", "-", "#close", "#quit",
  ],
  // na Macu doplní systémová lišta Vyjmout, Kopírovat, Vložit a Vybrat vše (nativeMenu.ts)
  edit: ["#undo", "#redo", "-", "#jump", "search", ":manyPeople", "bulk", "split"],
  tree: ["#treeInfo", "#history", "password", ":parts", "sources", "places", "media", "groups", "person-fields"],
  check: [":complete", "#evidence", "#coverage", "gaps", "unverified", ":correct", "audit", "duplicates"],
  views: ["map", "timeline", "stats", "anniversaries", "person-list", "relationship", "#tools", "-", "date-calculator"],
  create: [
    ":paper", "#printTree", "#fanChart", "#biography", "family-book", "person-forms",
    ":relatives", "web-export", "video-export", "questionnaire",
    ":otherPrograms", "#export",
  ],
  help: ["help-link", "help", "-", "update-check", "report-problem", "support", "-", "about"],
};

/** Zkratka s Ctrl, na Macu s ⌘ (sdílené zobrazení zkratek v $lib/keys). */
const mod = (key: string) => shortcut("Mod+" + ({ "+": "Plus", "−": "Minus" }[key] ?? key));

export function buildMenus(s: MenuState, a: MenuActions): TopMenu[] {
  const m = t().menu;
  const placed = new Set(Object.values(LAYOUT).flat());
  const byId = new Map(features.map((f) => [f.id, f]));

  const featureItem = (f: Feature): MenuEntry => ({
    label: f.label,
    title: f.title,
    feature: f.id,
    shortcut: f.keys && shortcut(f.keys.show),
    accel: f.keys?.accel,
    disabled: (!s.hasTree && f.needsTree !== false) || f.enabled?.() === false,
    action: () => a.feature(f),
  });
  const unplaced = (menu: Feature["menu"]) => features.filter((f) => f.menu === menu && !placed.has(f.id)).map(featureItem);
  const sub = (label: string, items: MenuEntry[]): MenuEntry => ({
    label,
    submenu: items,
    disabled: items.every((i) => i.separator || i.disabled),
  });

  const slot = (id: string): MenuEntry[] => {
    if (id.startsWith(":")) return [{ separator: true, heading: m.headings[id.slice(1) as Heading] }];
    switch (id) {
      case "-":
        return [{ separator: true }];
      case "#new":
        return [{ id: "new", label: m.newTree, shortcut: mod("N"), accel: "CmdOrCtrl+N", disabled: s.busy, action: a.newTree }];
      case "#open":
        return [{ id: "open", label: m.open, shortcut: mod("O"), accel: "CmdOrCtrl+O", disabled: s.busy, action: a.open }];
      case "#saveAs":
        return [{ id: "saveAs", label: m.saveAs, disabled: !s.hasTree || s.busy, action: a.saveAs }];
      case "#saveCopy":
        return [{ id: "saveCopy", label: m.saveCopy, disabled: !s.hasTree || s.busy, action: a.saveCopy }];
      case "#undo":
        return [
          {
            id: "undo",
            label: m.undo,
            title: s.undo ?? undefined,
            shortcut: mod("Z"),
            accel: "CmdOrCtrl+Z",
            disabled: !s.hasTree || !s.undo,
            action: a.undo,
          },
        ];
      case "#redo":
        return [
          {
            id: "redo",
            label: m.redo,
            title: s.redo ?? undefined,
            shortcut: shortcut("Redo"),
            accel: isMac ? "Shift+CmdOrCtrl+Z" : "Ctrl+Y",
            disabled: !s.hasTree || !s.redo,
            action: a.redo,
          },
        ];
      case "#recent":
        return [
          sub(
            m.recent,
            s.recent.map((r) => ({ label: r.name || fileName(r.path), detail: folderHint(r.path, s.recent), title: r.path, disabled: s.busy, action: () => a.openRecent(r.path) })),
          ),
        ];
      case "#close":
        return [{ id: "close", label: m.close, shortcut: shortcut("Ctrl+W"), accel: "Ctrl+W", disabled: !s.hasTree || s.busy, action: a.close }];
      case "#import":
        return [sub(m.import, unplaced("file"))];
      case "#export":
        // GEDCOM, tabulka a další exporty přímo v nabídce (bez podnabídky)
        return unplaced("export");
      case "#treeInfo":
        return [{ id: "treeInfo", label: m.treeInfo, disabled: !s.hasTree, badge: s.warnings || undefined, action: a.treeInfo }];
      case "#history":
        return [{ id: "history", label: m.history, disabled: !s.hasHistory, action: a.history }];
      case "#restore":
        // přenosná verze zálohy nedělá
        return isPortable ? [] : [{ id: "restore", label: m.restore, disabled: s.busy, action: a.restore }];
      case "#settings":
        return [{ id: "settings", label: m.settings, shortcut: mod(","), accel: "CmdOrCtrl+,", action: a.settings }];
      case "#quit":
        // zavřením okna se program zeptá na neuložené změny jako při zavření křížkem;
        // na Macu je Ukončit v nabídce programu (nativeMenu.ts)
        return [
          {
            id: "quit",
            label: m.quitShort,
            shortcut: mod("Q"),
            accel: "CmdOrCtrl+Q",
            action: () => void getCurrentWindow().close().catch((e) => console.error("Ukončit", e)),
          },
        ];
      case "#tools":
        return unplaced("tools");
      case "#jump":
        return [{ id: "jump", label: m.jump, title: m.jumpTitle, shortcut: mod("K"), action: a.jump }];
      case "#evidence":
        return [{ id: "evidence", label: evidenceTx().option, title: evidenceTx().optionTitle, disabled: !s.hasPerson, action: a.evidence }];
      case "#coverage":
        return [{ id: "coverage", label: coverageTx().menu, title: coverageTx().buttonTitle, disabled: !s.hasPerson, action: a.coverage }];
      case "#printTree":
        return [{ id: "printTree", label: m.printTree, title: m.printTreeTitle, shortcut: mod("P"), accel: "CmdOrCtrl+P", disabled: !s.hasTree, action: a.printTree }];
      case "#fanChart":
        return [{ id: "fanChart", label: m.fanChart, title: m.fanChartTitle, disabled: !s.hasTree, action: a.fanChart }];
      case "#textSize":
        return [
          sub(m.textSize, [
            { id: "zoomIn", label: m.zoomIn, shortcut: mod("+"), accel: "CmdOrCtrl+Plus", disabled: font.level >= 2, action: () => a.zoom("in") },
            { id: "zoomOut", label: m.zoomOut, shortcut: mod("−"), accel: "CmdOrCtrl+-", disabled: font.level <= 0, action: () => a.zoom("out") },
            { id: "zoomReset", label: m.zoomReset, shortcut: mod("0"), accel: "CmdOrCtrl+0", disabled: font.level === 0, action: () => a.zoom("reset") },
          ]),
        ];
      case "#biography": {
        const f = byId.get("biography");
        return f ? [{ label: m.biography, title: f.title, feature: f.id, disabled: !s.hasTree, action: () => a.feature(f) }] : [];
      }
      default: {
        const f = byId.get(id);
        return f ? [featureItem(f)] : [];
      }
    }
  };
  const menu = (id: keyof typeof LAYOUT, label: string, badge?: number): TopMenu => ({
    id,
    label,
    badge,
    items: tidy(LAYOUT[id].flatMap(slot)),
  });
  return [
    menu("file", m.file),
    menu("edit", m.edit),
    menu("tree", m.tree, s.warnings || undefined),
    menu("check", m.check),
    menu("views", m.views),
    menu("create", m.create),
    menu("help", m.help),
  ];
}
