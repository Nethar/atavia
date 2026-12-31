// Výchozí historické události pro časovou osu (podle zemí, kde uživatel pátrá) a vlastní události
// uživatele. Názvy výchozích jsou v texts.ts (events.<id>).
import { invoke } from "@tauri-apps/api/core";
import type { Edited } from "$lib/types";
import type { Country } from "../countries/choice";
import type { HistoryEvent } from "./types";

/** Výchozí události: id, od, do (prázdné = jeden den), barva; bez země jsou společné, s více zeměmi patří každé z nich. */
export const DEFAULT_EVENTS: (Omit<HistoryEvent, "name"> & { country?: Country | Country[] })[] = [
  { id: "peasants_war_1524", from: "1524", to: "1525", color: "#991b1b", country: "DE" },
  { id: "thirty_years_war", from: "1618-05-23", to: "1648-10-24", color: "#9a3412" },
  { id: "deluge_1655", from: "1655", to: "1660", color: "#9a3412", country: "PL" },
  { id: "plague_1679", from: "1679", to: "1680", color: "#475569", country: ["CZ", "AT"] },
  { id: "siege_vienna_1683", from: "1683-07-14", to: "1683-09-12", color: "#9a3412", country: "AT" },
  { id: "palatine_war_1688", from: "1688-09", to: "1697", color: "#9a3412", country: "DE" },
  { id: "rakoczi_1703", from: "1703", to: "1711", color: "#9a3412", country: "SK" },
  { id: "plague_1708_pl", from: "1708", to: "1712", color: "#475569", country: "PL" },
  { id: "plague_1709_sk", from: "1709", to: "1710", color: "#475569", country: "SK" },
  { id: "plague_1713", from: "1713", to: "1715", color: "#475569", country: "CZ" },
  { id: "austrian_succession", from: "1740-12-16", to: "1748-10-18", color: "#9a3412" },
  { id: "seven_years_war", from: "1756-08-29", to: "1763-02-15", color: "#9a3412" },
  { id: "urbarium_1767", from: "1767", to: "", color: "#15803d", country: "SK" },
  { id: "famine_1771", from: "1770", to: "1772", color: "#a16207", country: ["CZ", "DE"] },
  { id: "partition_1772", from: "1772-08-05", to: "", color: "#7c3aed", country: "PL" },
  { id: "tolerance_1781", from: "1781-10-13", to: "", color: "#15803d", country: "AT" },
  { id: "serfdom", from: "1781-11-01", to: "", color: "#15803d", country: "CZ" },
  { id: "registers_1784", from: "1784-02-20", to: "", color: "#15803d", country: "AT" },
  { id: "serfdom_1785_sk", from: "1785-08-22", to: "", color: "#15803d", country: "SK" },
  { id: "partition_1793", from: "1793-01-23", to: "", color: "#7c3aed", country: "PL" },
  { id: "partition_1795", from: "1795-10-24", to: "", color: "#7c3aed", country: "PL" },
  { id: "french_registers_1798", from: "1798", to: "1814", color: "#7c3aed", country: "DE" },
  { id: "secularisation_1803", from: "1803-02-25", to: "", color: "#7c3aed", country: "DE" },
  { id: "napoleonic_wars", from: "1803-05-18", to: "1815-11-20", color: "#9a3412" },
  { id: "end_of_empire_1806", from: "1806-08-06", to: "", color: "#7c3aed", country: ["AT", "DE"] },
  { id: "duchy_warsaw_1807", from: "1807-07-22", to: "1815", color: "#7c3aed", country: "PL" },
  { id: "serfdom_1807_de", from: "1807-10-09", to: "", color: "#15803d", country: "DE" },
  { id: "tyrol_1809", from: "1809-04-09", to: "1809-11-01", color: "#991b1b", country: "AT" },
  { id: "kingdom_poland_1815", from: "1815", to: "", color: "#7c3aed", country: "PL" },
  { id: "famine_1816", from: "1816", to: "1817", color: "#a16207", country: ["AT", "DE"] },
  { id: "uprising_1830", from: "1830-11-29", to: "1831-10-21", color: "#991b1b", country: "PL" },
  { id: "cholera_1831", from: "1831", to: "1832", color: "#0369a1" },
  { id: "famine_1846_de", from: "1846", to: "1847", color: "#a16207", country: "DE" },
  { id: "galicia_1846", from: "1846-02", to: "1846-03", color: "#991b1b", country: "PL" },
  { id: "revolution_1848", from: "1848-03-11", to: "1849-08-13", color: "#7c3aed" },
  { id: "peasants_1848_pl", from: "1848-04", to: "", color: "#15803d", country: "PL" },
  { id: "serfdom_1848_sk", from: "1848-04-11", to: "", color: "#15803d", country: "SK" },
  { id: "corvee", from: "1848-09-07", to: "", color: "#15803d", country: ["CZ", "AT"] },
  { id: "uprising_1863", from: "1863-01-22", to: "1864", color: "#991b1b", country: "PL" },
  { id: "peasants_1864_pl", from: "1864-03-02", to: "", color: "#15803d", country: "PL" },
  { id: "cholera_1866", from: "1866", to: "1867", color: "#0369a1", country: ["CZ", "AT", "DE"] },
  { id: "war_1866", from: "1866-06-14", to: "1866-08-23", color: "#9a3412" },
  { id: "compromise_1867", from: "1867", to: "", color: "#7c3aed", country: ["SK", "AT"] },
  { id: "russian_registers_1868", from: "1868-01-01", to: "", color: "#15803d", country: "PL" },
  { id: "war_1870", from: "1870-07-19", to: "1871-05-10", color: "#9a3412", country: "DE" },
  { id: "empire_1871", from: "1871-01-18", to: "", color: "#1d4ed8", country: "DE" },
  { id: "cholera_1872_sk", from: "1872", to: "1873", color: "#0369a1", country: "SK" },
  { id: "civil_registers_1874", from: "1874-10-01", to: "", color: "#15803d", country: "PL" },
  { id: "civil_registers_1874_de", from: "1874-10-01", to: "", color: "#15803d", country: "DE" },
  { id: "civil_registers_1876", from: "1876-01-01", to: "", color: "#15803d", country: "DE" },
  { id: "civil_registers_1895", from: "1895-10-01", to: "", color: "#15803d", country: "SK" },
  { id: "ww1", from: "1914-07-28", to: "1918-11-11", color: "#991b1b" },
  { id: "spanish_flu", from: "1918", to: "1920", color: "#0369a1" },
  { id: "czechoslovakia", from: "1918-10-28", to: "", color: "#1d4ed8", country: ["CZ", "SK"] },
  { id: "republic_1918_de", from: "1918-11-09", to: "", color: "#1d4ed8", country: "DE" },
  { id: "independence_1918_pl", from: "1918-11-11", to: "", color: "#1d4ed8", country: "PL" },
  { id: "republic_1918_at", from: "1918-11-12", to: "", color: "#1d4ed8", country: "AT" },
  { id: "polish_soviet_war", from: "1919-02", to: "1921-03-18", color: "#991b1b", country: "PL" },
  { id: "burgenland_1921", from: "1921", to: "", color: "#7c3aed", country: "AT" },
  { id: "inflation_1923", from: "1922", to: "1923", color: "#a16207", country: "DE" },
  { id: "depression", from: "1929-10", to: "1933", color: "#a16207" },
  { id: "nazi_1933", from: "1933-01-30", to: "", color: "#7c3aed", country: "DE" },
  { id: "civil_war_1934", from: "1934-02-12", to: "1934-02-15", color: "#991b1b", country: "AT" },
  { id: "anschluss_1938", from: "1938-03-12", to: "1945-04-27", color: "#7c3aed", country: "AT" },
  { id: "vienna_award_1938", from: "1938-11-02", to: "", color: "#7c3aed", country: "SK" },
  { id: "civil_registers_1939", from: "1939-01-01", to: "", color: "#15803d", country: "AT" },
  { id: "slovak_state_1939", from: "1939-03-14", to: "1945-04-04", color: "#7c3aed", country: "SK" },
  { id: "ww2", from: "1939-09-01", to: "1945-05-08", color: "#991b1b" },
  { id: "resettlement_1944", from: "1944", to: "1947", color: "#7c3aed", country: "PL" },
  { id: "warsaw_uprising", from: "1944-08-01", to: "1944-10-02", color: "#991b1b", country: "PL" },
  { id: "uprising_1944", from: "1944-08-29", to: "1944-10-28", color: "#991b1b", country: "SK" },
  { id: "expulsion_1945", from: "1945", to: "1950", color: "#7c3aed", country: ["AT", "DE"] },
  { id: "coup_1948", from: "1948-02-25", to: "", color: "#7c3aed", country: ["CZ", "SK"] },
  { id: "division_1949", from: "1949-05-23", to: "1990-10-03", color: "#7c3aed", country: "DE" },
  { id: "state_treaty_1955", from: "1955-05-15", to: "", color: "#1d4ed8", country: "AT" },
  { id: "wall_1961", from: "1961-08-13", to: "1989-11-09", color: "#7c3aed", country: "DE" },
  { id: "occupation_1968", from: "1968-08-21", to: "", color: "#7c3aed", country: ["CZ", "SK"] },
  { id: "martial_law_1981", from: "1981-12-13", to: "1983-07-22", color: "#7c3aed", country: "PL" },
  { id: "elections_1989", from: "1989-06-04", to: "", color: "#1d4ed8", country: "PL" },
  { id: "revolution_1989", from: "1989-11-17", to: "", color: "#1d4ed8", country: ["CZ", "SK"] },
  { id: "unity_1990", from: "1990-10-03", to: "", color: "#1d4ed8", country: "DE" },
  { id: "split_1993", from: "1993-01-01", to: "", color: "#1d4ed8", country: ["CZ", "SK"] },
];

/** Rok s desetinnou částí z textu „RRRR“, „RRRR-MM“, „RRRR-MM-DD“ nebo „D. M. RRRR“. */
export function parseYear(raw: string, end = false): number | null {
  const s = raw.trim();
  let y: number, m: number | null = null, d: number | null = null;
  let r = s.match(/^(\d{3,4})(?:-(\d{1,2})(?:-(\d{1,2}))?)?$/);
  if (r) {
    y = +r[1];
    m = r[2] ? +r[2] : null;
    d = r[3] ? +r[3] : null;
  } else if ((r = s.match(/^(?:(\d{1,2})\.\s*)?(\d{1,2})\.\s*(\d{3,4})$/))) {
    d = r[1] ? +r[1] : null;
    m = +r[2];
    y = +r[3];
  } else return null;
  if ((m !== null && (m < 1 || m > 12)) || (d !== null && (d < 1 || d > 31))) return null;
  // bez měsíce celý rok, bez dne celý měsíc
  if (m === null) return end ? y + 1 : y;
  if (d === null) return y + (end ? m : m - 1) / 12;
  return y + (m - 1) / 12 + (d - (end ? 0 : 1)) / 365;
}

interface Stored {
  /** Vypnuté výchozí události. */
  off: string[];
  custom: HistoryEvent[];
}

const KEY = "timelineEvents";

export function loadStored(): Stored {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      off: Array.isArray(v.off) ? v.off.filter((x: unknown) => typeof x === "string") : [],
      custom: valid(v.custom),
    };
  } catch {
    return { off: [], custom: [] };
  }
}

/** Platná vlastní událost (ze souboru nebo z úložiště počítače). */
function valid(list: unknown): HistoryEvent[] {
  return Array.isArray(list)
    ? list
        .filter((e): e is HistoryEvent => !!e && typeof e.name === "string" && typeof e.from === "string")
        .map((e) => ({ id: String(e.id ?? `c${Math.random()}`), from: e.from, to: typeof e.to === "string" ? e.to : "", name: e.name, color: typeof e.color === "string" ? e.color : "#0f766e" }))
    : [];
}

/** Vlastní události „jen pro tento rodokmen“, uložené v souboru rodokmenu. */
export async function loadTreeEvents(): Promise<HistoryEvent[]> {
  try {
    const json = await invoke<string>("timeline_events");
    return json ? valid(JSON.parse(json)) : [];
  } catch {
    return [];
  }
}

/** Uloží události rodokmenu jako krok historie (jde vrátit); vrátí výsledek úpravy pro hlavní okno. */
export function saveTreeEvents(list: HistoryEvent[]): Promise<Edited<null>> {
  const plain = list.map(({ id, from, to, name, color }) => ({ id, from, to, name, color }));
  return invoke<Edited<null>>("set_timeline_events", { json: plain.length ? JSON.stringify(plain) : "" });
}

export function saveStored(s: Stored) {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    // bez úložiště jen do zavření okna
  }
}

/** Výchozí události vybraných zemí. */
export function defaultEvents(countries: readonly Country[]) {
  // bez vybrané země zůstanou k obecným událostem i československé
  return DEFAULT_EVENTS.filter((e) => {
    if (Array.isArray(e.country)) {
      return countries.length ? e.country.some((c) => countries.includes(c)) : e.country.includes("CZ") && e.country.includes("SK");
    }
    return !e.country || countries.includes(e.country);
  });
}
