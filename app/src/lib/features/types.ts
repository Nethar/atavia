// Rozhraní mezi hlavním oknem a samostatnými funkcemi (GEDCOM, export HTML, výročí …).
// Každá funkce žije ve vlastní složce `features/<název>/` a hlavní okno ji najde samo
// (viz registry.ts), takže při práci na funkci není třeba měnit +page.svelte.
import type { Component } from "svelte";
import type { Edited, PersonSummary, TreeOverview } from "$lib/types";
import type { ViewData } from "$lib/viewLayout";

/** Co hlavní okno nabízí funkcím. */
export interface AppApi {
  /** Otevřený rodokmen (null, když není žádný). */
  readonly tree: TreeOverview | null;
  /** Vybraná osoba v seznamu. */
  readonly selected: number | null;
  /** Zvyšuje se po každé úpravě rodokmenu; podle něj se dají znovu načíst data. */
  readonly version: number;
  /** Osoby rodokmenu (zkratka pro tree.people). */
  readonly people: PersonSummary[];
  /** Přejde na osobu (karta osoby). */
  go(id: number): void;
  /** Promítne úpravu z jádra (příkaz vracející Edited) do okna; volitelně přejde na osobu. */
  applyEdited(edited: Edited<unknown>, goTo?: number): void;
  /** Zobrazí nový rodokmen vrácený jádrem (např. po importu), jako by byl otevřen. */
  showTree(tree: TreeOverview): void;
  /** Uloží rozvržení jako zobrazení (Moje stromy) a přejde na něj. */
  saveView(data: ViewData, name: string): void;
  /** Krátké oznámení dole v okně; `ms` = jak dlouho zůstane (0 = do dalšího oznámení). */
  notify(text: string, ms?: number): void;
  /** Chybová hláška nahoře v okně. */
  error(message: string): void;
  /** Otevře jinou funkci programu podle jejího názvu (id). */
  openFeature(id: string): void;
  /** Otevře rodokmen ze souboru (zeptá se na neuložené změny a případně na heslo). */
  openFile(path: string): Promise<void>;
}

/** Kde se funkce nabízí. */
export type FeatureMenu =
  /** nabídka Soubor › Importovat (pořadí a zařazení v nabídkách viz $lib/menu/layout.ts) */
  | "file"
  /** nabídka Tisk a export */
  | "export"
  /** nabídky Rodokmen, Přehledy nebo Nápověda podle $lib/menu/layout.ts (nezařazené do Přehledů) */
  | "tools"
  /** tlačítko na kartě osoby (dostane vybranou osobu v app.selected) */
  | "person";

export interface FeatureProps {
  app: AppApi;
  onclose: () => void;
}

export interface Feature {
  /** Jednoznačný název (shodný se složkou). */
  id: string;
  /** Text položky nabídky. */
  label: string;
  /** Delší popis do bublinové nápovědy. */
  title?: string;
  menu: FeatureMenu;
  /** Pořadí v nabídce (menší dřív), výchozí 100. */
  order?: number;
  /** Zatím se nikde nenabízí: není v nabídkách ani v poli Najít. */
  hidden?: boolean;
  /** Nabízet jen s otevřeným rodokmenem (výchozí true). */
  needsTree?: boolean;
  /**
   * Přehled se otevírá v levém sloupci místo seznamu osob (obalený v <Panel>), aby karta
   * vybrané osoby zůstala vidět. Pro přehledy, které jsou seznamem osob.
   */
  panel?: boolean;
  /** Okno funkce; obvykle obalené v <Modal>. Zavírá se voláním onclose. */
  component?: Component<FeatureProps>;
  /**
   * Totéž okno načtené až při prvním otevření (`() => import("./Okno.svelte")`), aby se
   * kód všech oken nenačítal při startu programu. Funkce má `component`, nebo `load`.
   */
  load?: () => Promise<{ default: Component<FeatureProps> }>;
  /** Místo otevření okna příkaz provede rovnou. */
  run?: (app: AppApi) => void;
  /** Je příkaz právě k dispozici? Když ne, je položka zašedlá. */
  enabled?: () => boolean;
  /**
   * Klávesová zkratka u položky nabídky. Na Macu ji obsluhuje systémová lišta (patří i do
   * `nativeShortcut` v menu/nativeMenu.ts), jinde součást `background` funkce.
   */
  keys?: {
    /** Pro zobrazení, zápis jako v $lib/keys („Mod+Shift+S“). */
    show: string;
    /** Pro systémovou lištu, zápis Tauri („Shift+CmdOrCtrl+S“). */
    accel: string;
  };
  /**
   * Zavolá se po otevření rodokmenu ze souboru (např. připomenutí výročí).
   * Vrátí-li true, hlavní okno hned otevře okno funkce.
   */
  onTreeOpened?: (app: AppApi) => boolean | Promise<boolean>;
}

/** Vlastnosti součásti funkce běžící na pozadí (export `background` v index.ts). */
export interface BackgroundProps {
  app: AppApi;
}

/** Vlastnosti oddílu v okně Nastavení (export `settings` v index.ts). */
export interface SettingsProps {
  /**
   * Oddíl zaregistruje, co se má stát po stisku Uložit (zápis nastavení).
   * Zrušit nic neukládá, takže oddíl má do té doby měnit jen svůj vlastní stav.
   */
  onsave: (save: () => void | Promise<void>) => void;
}

/** Záložky okna Nastavení. */
export type SettingsGroup = "look" | "names" | "cardTree" | "checks" | "other";

/** Oddíl okna Nastavení, který přidává funkce. */
export interface SettingsSection {
  /** Jednoznačný název (shodný se složkou). */
  id: string;
  /** Nadpis oddílu (jako getter, aby se přeložil podle jazyka). */
  readonly label: string;
  /** Pořadí v okně (menší dřív), výchozí 100. */
  order?: number;
  /** Záložka okna Nastavení, výchozí „Ostatní“. */
  group?: SettingsGroup;
  component: Component<SettingsProps>;
}
