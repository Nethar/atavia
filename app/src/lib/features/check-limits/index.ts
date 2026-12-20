// Meze kontrol údajů: oddíl v Nastavení a předání mezí jádru po spuštění.
import type { SettingsSection } from "../types";
import ApplyLimits from "./ApplyLimits.svelte";
import CheckLimitsSettings from "./CheckLimitsSettings.svelte";
import { tx } from "./texts";

export const background = ApplyLimits;

export const settings: SettingsSection[] = [
  {
    id: "check-limits",
    get label() {
      return tx().title;
    },
    order: 20,
    group: "checks",
    component: CheckLimitsSettings,
  },
];
