// Typy hledání osoby online (jádro: atavia_core::research::online).

export interface Archive {
  id: string;
  name: string;
  /** Portál s matrikami; prázdný u slovenských archivů. */
  url: string;
}

export interface OnlineLink {
  /** familysearch, familysearch-sk, myheritage, geni, kdejsme, nazwiska, gedbas */
  id: string;
  url: string;
}

export type RegisterKind = "birth" | "marriage" | "death";

export interface RegisterEvent {
  kind: RegisterKind;
  /** Roky od–do, ve kterých zápis hledat. */
  years: [number, number] | null;
  /** Rejstřík s vyplněným hledáním (Geneteka u polských míst). */
  index_url: string | null;
}

export interface RegisterPlace {
  events: RegisterEvent[];
  place: string;
  municipality: string;
  district: string;
  region: string;
  country: string;
  archive: Archive | null;
  /** Portály u rakouských a německých míst (diecéze, u Německa i Archion). */
  portals: Archive[];
  /** Zábor, ke kterému patřilo polské místo; prázdný, když ho okres neurčí. */
  partition: "" | "russian" | "austrian" | "prussian";
}

export interface OnlineSearch {
  given: string;
  surname: string;
  birth_surname: string;
  birth_year: number | null;
  birth_approx: boolean;
  death_year: number | null;
  /** Místo narození (křtu), jak je v rodokmenu. */
  place: string;
  /** Různá místa narození, sňatků a úmrtí; události ze stejné obce v jedné položce. */
  registers: RegisterPlace[];
  links: OnlineLink[];
}

/** Rozmezí let narození, ve kterém se hledá (stejně jako v jádru). */
export function yearRange(s: OnlineSearch): [number, number] | null {
  if (s.birth_year === null) return null;
  const spread = s.birth_approx ? 5 : 2;
  return [s.birth_year - spread, s.birth_year + spread];
}
