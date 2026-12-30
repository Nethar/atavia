// Jména žen (rodné příjmení, nebo příjmení po sňatku): oddíl v Nastavení. Volbu drží $lib/nameDisplay.svelte.
import type { SettingsSection } from "../types";
import NameModeSettings from "./NameModeSettings.svelte";
import { tx } from "./texts";

export const settings: SettingsSection[] = [
  {
    id: "name-mode",
    get label() {
      return tx().title;
    },
    order: 5,
    group: "names",
    component: NameModeSettings,
  },
];
