// Pravidla předvyplnění příjmení u nově přidaných příbuzných (Ancestry 1: Nastavení → Jiné).
import type { Sex } from "$lib/types";
import { knownFemaleSurname, maleSurname } from "./forms";

export interface SurnameRules {
  /** Novému otci a matce předvyplnit příjmení podle rodiny dítěte. */
  parents: boolean;
  /** Novým dětem a sourozencům předvyplnit příjmení po otci. */
  children: boolean;
  /** Novému partnerovi předvyplnit příjmení osoby (manželka dostane příjmení po muži). */
  partner: boolean;
  /** Převádět příjmení na ženský a mužský tvar (Novák ↔ Nováková). */
  genderForms: boolean;
}

export const DEFAULT_RULES: SurnameRules = { parents: true, children: true, partner: false, genderForms: true };

const STORAGE_KEY = "surnameRules";

export function loadSurnameRules(): SurnameRules {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "null") as Partial<SurnameRules> | null;
    const out = { ...DEFAULT_RULES };
    for (const k of Object.keys(out) as (keyof SurnameRules)[]) {
      if (typeof raw?.[k] === "boolean") out[k] = raw[k];
    }
    return out;
  } catch {
    return { ...DEFAULT_RULES };
  }
}

export function saveSurnameRules(rules: SurnameRules): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(rules));
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/**
 * Příjmení, které se předvyplní nové osobě. `base` je příjmení rodiny (po otci),
 * `sex` pohlaví nové osoby (null = zatím neurčené, pak mužský tvar).
 */
export function surnamePrefill(
  base: string,
  sex: Sex | null,
  who: "parent" | "child" | "partner",
  rules: SurnameRules = loadSurnameRules(),
): string {
  const on = who === "parent" ? rules.parents : who === "child" ? rules.children : rules.partner;
  if (!on || !base.trim()) return "";
  if (!rules.genderForms) return base.trim();
  return sex === "Female" ? knownFemaleSurname(base) : maleSurname(base);
}
