export type Sex = "Male" | "Female" | "Unknown";

export interface PersonSummary {
  id: number;
  given: string;
  surname: string;
  birth_surname: string;
  /** Má aspoň jedno manželství. */
  wedded?: boolean;
  sex: Sex;
  living: boolean;
  birth: string | null;
  death: string | null;
  /** Identifikátor (ID), který jde změnit. */
  ident: string;
  /** Klíč pro řazení podle narození. */
  birth_sort: number | null;
  /** Procento vyplněných důležitých údajů. */
  filled: number;
}

export interface TreeStats {
  people: number;
  families: number;
  events: number;
  media: number;
  groups: number;
}

export interface ImportReport {
  format: string;
  saved_by: string;
  people: number;
  families: number;
  events: number;
  media: number;
  groups: number;
  warnings: string[];
}

export interface TreeOverview {
  name: string;
  path: string | null;
  stats: TreeStats;
  report: ImportReport | null;
  people: PersonSummary[];
  active_person: number | null;
  /** Domovská osoba (🏠), na kterou vrátí tlačítko v horní liště. */
  home_person: number | null;
  /** Připnuté osoby v pořadí připnutí (features/pins). */
  pinned: number[];
  history: HistoryState;
  custom_labels: string[];
  /** Aspoň jedna osoba má vyplněné Matriky, pole se pak ukazuje u všech. */
  uses_registry: boolean;
  places: string[];
  suggestions: Suggestions;
  /** Do souboru nejde zapisovat (jen pro čtení, složka bez práva zápisu). */
  read_only?: boolean;
  /** Zámek proti změnám: je nastavený, teď platí (jen prohlížení), odemyká se heslem. */
  lock: { on: boolean; locked: boolean; password: boolean };
}

export interface UiError {
  code: "password_required" | "wrong_password" | "damaged" | "not_found" | "backup_file" | "busy" | "error";
  message: string;
}

export interface AppInfo {
  app_version: string;
  core_version: string;
  file_extension: string;
}

export interface PersonRef {
  id: number;
  name: string;
  sex: Sex;
  living: boolean;
  birth: string | null;
  death: string | null;
  portrait: number | null;
  /** Části jména (pro rodné příjmení podle volby Jména žen); u starších dat chybí. */
  given?: string;
  surname?: string;
  birth_surname?: string;
  /** Má aspoň jedno manželství. */
  wedded?: boolean;
}

export interface EventDetail {
  kind: string;
  value: string;
  /** Propojená osoba rodokmenu (kmotr, svědek …). */
  person?: number | null;
}

/** Citace pramene u události nebo osoby. */
export interface Citation {
  id?: number | null;
  source: number;
  /** Strana, folio, číslo zápisu. */
  page: string;
  /** Odkaz přímo na snímek se zápisem. */
  url: string;
  note: string;
  /** Obrázky z fotek rodokmenu (výřezy z matriky, zápis přes víc stránek …). */
  images?: number[];
  /** Sdílený zápis: oprava se přenese do všech citací se stejným číslem; null = samostatná. */
  share?: number | null;
  /** U kolika dalších údajů je tentýž sdílený zápis (jen ke čtení). */
  shared?: number;
  /** Připojit ke sdílenému zápisu citace s tímto id (zápis vybraný z rodokmenu). */
  share_with?: number | null;
  /** Červené rámečky na fotkách; fotka bez rámečku tu není. */
  frames?: ImageFrame[];
  /** Údaje jiných osob, ke kterým se má zápis při uložení připojit nebo od nich odpojit. */
  link?: RecordTarget[];
  unlink?: RecordTarget[];
  /** Hlavní událost zápisu (o čem zápis je) je ta, u které je tato citace. */
  main?: boolean;
  /** Hlavní událost mimo formulář; volí se při uložení zápisu. */
  main_at?: number | null;
}

/** Označená část fotky v miliontinách její šířky a výšky (tak, jak je fotka vidět). */
export interface ImageFrame {
  media: number;
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Údaj, který zápis dokládá: událost, nebo osoba obecně. */
export interface RecordTarget {
  event?: number | null;
  person?: number | null;
}

/** Osoba zapsaná u cizí události v roli (kmotr, svědek …). */
export interface EventRole {
  role: string;
  event_kind: string;
  date: string;
  people: PersonRef[];
}

export interface CardEvent {
  id: number;
  kind: string;
  date: string;
  place: string;
  description: string;
  primary: boolean;
  /** Údaj čeká na ověření v prameni. */
  unverified: boolean;
  /** Co a proč ověřit. */
  verify_note: string;
  details: EventDetail[];
  citations: Citation[];
}

export interface Attribute {
  kind: string;
  label: string | null;
  value: string;
}

export interface CardNote {
  kind: "note" | "registry" | string;
  text: string;
}

export interface ParentFamily {
  family_id: number;
  relation: string;
  /** Vztah k otci a k matce zvlášť. */
  father_relation: string;
  mother_relation: string;
  /** Otec nebo matka, které zatím nepotvrzuje pramen. */
  father_unverified: boolean;
  mother_unverified: boolean;
  father: PersonRef | null;
  mother: PersonRef | null;
  /** Vlastní sourozenci, i z dalších svazků týchž rodičů (rozvod a nová svatba). */
  siblings: PersonRef[];
  /** Sourozenci z jiného svazku týchž rodičů a rodina, ve které jsou zapsaní. */
  sibling_families: Record<number, number>;
  /** Nevlastní sourozenci po otci a po matce (z jejich dalších svazků). */
  paternal_half_siblings: PersonRef[];
  maternal_half_siblings: PersonRef[];
}

export interface Union {
  family_id: number;
  kind: "partners" | "married" | "divorced" | string;
  partner: PersonRef | null;
  events: CardEvent[];
  children: PersonRef[];
  /** Vztah dětí (podle id), kterým osoba z karty není vlastním rodičem. */
  child_relations: Record<number, string>;
}

export interface MediaInfo {
  id: number;
  kind: "photo" | "document" | "file" | string;
  title: string;
  year: string;
  comment: string;
  file_type: string;
  linked_path: string | null;
  has_data: boolean;
}

export interface Name {
  given: string;
  surname: string;
  prefix_title: string;
  suffix_title: string;
  kind: "Primary" | "Birth" | "Married" | "Nickname";
}

/** Kniha, ve které se osoba hledala. Není to pramen osoby. */
export interface SourceSearch {
  source: number;
  /** Prohledané roky nebo strany. */
  extent: string;
  state: "not_found" | "todo";
}

export interface PersonCard {
  person: PersonRef;
  names: Name[];
  locked: boolean;
  /** Otec je neznámý (ne jen nevyplněný). */
  father_unknown: boolean;
  /** Prarodiče a vnoučata (čísla osob). */
  grandparents: number[];
  grandchildren: number[];
  events: CardEvent[];
  attributes: Attribute[];
  notes: CardNote[];
  parents: ParentFamily[];
  unions: Union[];
  media: MediaInfo[];
  groups: string[];
  group_ids: number[];
  /** Prameny k osobě obecně. */
  citations: Citation[];
  /** Kde už se osoba hledala a kde se ještě hledat má. */
  searches: SourceSearch[];
  /** Kde je osoba zapsaná u cizích událostí (kmotr, svědek …). */
  roles: EventRole[];
  created_at: string | null;
  changed_at: string | null;
}

export interface HistoryState {
  undo: string | null;
  redo: string | null;
}

export interface EventData {
  id: number | null;
  kind: string;
  date: string;
  place: string;
  description: string;
  details: EventDetail[];
  /** Hlavní položka svého druhu (hlavní bydliště …); jinak je hlavní první. */
  primary?: boolean;
  /** Údaj čeká na ověření v prameni. */
  unverified?: boolean;
  /** Co a proč ověřit („datum je jen podle tety“). */
  verify_note?: string;
  /** Prameny události; null nebo chybí = beze změny. */
  citations?: Citation[] | null;
}

export interface PersonData {
  sex: Sex | null;
  living: boolean;
  locked: boolean;
  names: Name[];
  events: EventData[];
  attributes: { kind: string; value: string }[];
  notes: CardNote[];
  /** Skupiny osoby; bez údaje se skupiny nemění. */
  groups?: number[] | null;
  /** Změna portrétu při uložení (null nebo chybí = beze změny). */
  portrait?: PortraitChange | null;
  /** Prameny k osobě obecně; null nebo chybí = beze změny. */
  citations?: Citation[] | null;
  /** Kde už se hledalo; null nebo chybí = beze změny. */
  searches?: SourceSearch[] | null;
  /** Jen pro formulář: upravovaná osoba a její současný portrét. */
  person?: { id: number; portrait: number | null };
}

/** Nový portrét: odebrat, už vložená fotka, soubor z disku, nebo výřez z fotky (JPG v base64). */
export type PortraitChange =
  | "remove"
  | { media: number }
  | { file: { path: string; link: boolean; shrink?: boolean } }
  | { image: { data: string; title: string } };

export type Relative =
  | "parent"
  | "partner"
  | "sibling"
  | { parent_in: { family: number } }
  | "other_parents"
  | { half_sibling: { parent: number } }
  | { child: { family: number | null } };

export type RelativeSource = { existing: number } | { new: PersonData };

export interface Edited<T> {
  value: T;
  /** Celý seznam osob, nebo null, když stačí změny v people_delta. */
  people: PersonSummary[] | null;
  /** Jen změněné a smazané osoby (viz applyPeopleDelta v edit.ts). */
  people_delta: { changed: PersonSummary[]; removed: number[] } | null;
  stats: TreeStats;
  history: HistoryState;
  /** null = seznam míst se nezměnil */
  places: string[] | null;
  /** null = nabídky hodnot se nezměnily */
  suggestions: Suggestions | null;
  custom_labels?: string[];
  uses_registry: boolean;
}

/** Nabídky hodnot při psaní (nejpoužívanější první). */
export interface Suggestions {
  given: string[];
  surnames: string[];
  /** Příjmení, která nosí muži (a ta s nositeli neznámého pohlaví). */
  surnames_male?: string[];
  /** Příjmení, která nosí ženy (a ta s nositeli neznámého pohlaví). */
  surnames_female?: string[];
  prefix_titles: string[];
  suffix_titles: string[];
  details: Record<string, string[]>;
  attributes: Record<string, string[]>;
  descriptions: Record<string, string[]>;
}

/** Kontrola připojení osoby z rodokmenu. */
export interface LinkCheck {
  warnings: string[];
  /** Připojit nejde, osoba by byla sama sobě předkem: dvojice, jejíž vztah tomu brání. */
  cycle: [number, number] | null;
}

export interface Warning {
  event: number | null;
  message: string;
}

export interface TreeFamily {
  id: number;
  /** Druh svazku pro čáru mezi partnery (jádro bere v úvahu i zapsaný sňatek a rozvod). */
  kind: "partners" | "married" | "divorced" | string;
  partner1: number | null;
  partner2: number | null;
  /** Pořadí svazku mezi svazky prvního a druhého partnera (jako na kartě osoby). */
  position1: number;
  position2: number;
  children: number[];
}

export interface TreeGraph {
  root: number;
  people: PersonRef[];
  families: TreeFamily[];
  more_ancestors: number[];
  more_descendants: number[];
  /** Osoby, které mají zapsáno „otec neznámý“. */
  father_unknown?: number[];
  /** Osoby, které mají zapsaného vlastního otce i matku, i když je strom nekreslí. */
  both_parents?: number[];
}

/** Uložené zobrazení v seznamu. */
export interface ViewInfo {
  id: number;
  name: string;
  changed_at: string | null;
  people: number;
}

export interface SavedView {
  id: number;
  name: string;
  data: unknown;
}
