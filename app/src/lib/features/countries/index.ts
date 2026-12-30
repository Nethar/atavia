// Země, kde pátrám: oddíl v Nastavení.
import type { SettingsSection } from "../types";
import CountriesSettings from "./CountriesSettings.svelte";
import { tx } from "./texts";

export const settings: SettingsSection[] = [
  {
    id: "countries",
    get label() {
      return tx().title;
    },
    order: 80,
    group: "other",
    component: CountriesSettings,
  },
];
