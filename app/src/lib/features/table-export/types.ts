// Typy exportu tabulky (odpovídají atavia_core::web::table).
import type { Selection } from "../web-export/types";

export interface ColumnInfo {
  column: string;
  label: string;
  default: boolean;
}

export interface TableOptions {
  columns: string[];
  selection: Selection;
  /** Jen tyto osoby (nález z podrobného hledání). */
  people: number[] | null;
  header: boolean;
  /** Data ve tvaru 1885-03-12 (řazení v Excelu). */
  iso_dates: boolean;
}

export interface TablePreview {
  table: { header: string[]; rows: string[][] };
  total: number;
}

/** Formát souboru; „txt“ je text oddělený tabulátory jako v Ancestry 1 (jádro ho zapisuje jako CSV). */
export type TableFormat = "xlsx" | "csv" | "txt";
export type Delimiter = "semicolon" | "comma" | "tab" | "space";

/** Nastavení, které si okno pamatuje. */
export interface TableSettings {
  columns: string[] | null;
  selection: Selection;
  header: boolean;
  format: TableFormat;
  delimiter: Delimiter;
  /** „plain“ 12.3.1885, „iso“ 1885-03-12; ve starším nastavení chybí. */
  dateFormat?: "plain" | "iso";
}
