// Meze kontrol údajů (nejnižší a nejvyšší rok, věk …), uložené v nastavení programu.
// Kontroly běží v jádře, proto se meze po startu a po uložení předají jádru.
import { invoke } from "@tauri-apps/api/core";

/** Stejná podoba jako `CheckLimits` v jádře (check.rs). */
export interface CheckLimits {
  min_year: number;
  /** null = upozornit jen na datum v budoucnosti */
  max_year: number | null;
  max_age: number;
  min_parent_age: number;
  max_mother_age: number;
  max_father_age: number;
  father_death: boolean;
}

export const DEFAULT_LIMITS: CheckLimits = {
  min_year: 1000,
  max_year: null,
  max_age: 120,
  min_parent_age: 12,
  max_mother_age: 55,
  max_father_age: 80,
  father_death: true,
};

/** Událost okna: jádro už kontroluje podle nových mezí. */
export const LIMITS_CHANGED = "check-limits-changed";

const STORAGE_KEY = "checkLimits";

function whole(v: unknown, fallback: number, min: number, max: number): number {
  const n = typeof v === "number" ? Math.round(v) : NaN;
  return Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : fallback;
}

/** Opraví nesmyslné hodnoty (prázdné pole, záporný věk …) na výchozí nebo nejbližší platné. */
export function normalizeLimits(raw: Partial<CheckLimits> | null | undefined): CheckLimits {
  const d = DEFAULT_LIMITS;
  const r = raw ?? {};
  const minYear = whole(r.min_year, d.min_year, 1, 9999);
  const maxYear = r.max_year == null ? null : whole(r.max_year, NaN, minYear, 9999);
  const minParent = whole(r.min_parent_age, d.min_parent_age, 1, 100);
  return {
    min_year: minYear,
    max_year: Number.isFinite(maxYear) ? maxYear : null,
    max_age: whole(r.max_age, d.max_age, 20, 200),
    min_parent_age: minParent,
    max_mother_age: whole(r.max_mother_age, d.max_mother_age, minParent, 150),
    max_father_age: whole(r.max_father_age, d.max_father_age, minParent, 150),
    father_death: typeof r.father_death === "boolean" ? r.father_death : d.father_death,
  };
}

export function loadLimits(): CheckLimits {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return normalizeLimits(raw ? JSON.parse(raw) : null);
  } catch {
    return { ...DEFAULT_LIMITS };
  }
}

/** Předá meze jádru (kontroly formuláře osoby, svazku a celého rodokmenu). */
export async function applyLimits(limits: CheckLimits): Promise<void> {
  await invoke("set_check_limits", { limits }).catch(() => {});
  window.dispatchEvent(new Event(LIMITS_CHANGED));
}

export async function saveLimits(limits: CheckLimits): Promise<void> {
  const clean = normalizeLimits(limits);
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(clean));
  } catch {
    // bez úložiště platí meze jen do ukončení programu
  }
  await applyLimits(clean);
}
