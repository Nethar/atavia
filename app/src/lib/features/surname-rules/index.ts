// Předvyplnění příjmení u nových příbuzných: oddíl v Nastavení.
// Pravidla používá karta osoby (rules.ts → surnamePrefill).
import type { SettingsSection } from "../types";
import SurnameRulesSettings from "./SurnameRulesSettings.svelte";
import { tx } from "./texts";

export const settings: SettingsSection[] = [
  {
    id: "surname-rules",
    get label() {
      return tx().title;
    },
    order: 10,
    group: "names",
    component: SurnameRulesSettings,
  },
];
