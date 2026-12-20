// Jiná nastavení programu: oddíl v Nastavení (poslední rodokmen po spuštění, řazení ID, výchozí způsob vkládání souborů).
import type { SettingsSection } from "../types";
import OtherSettings from "./OtherSettings.svelte";
import { tx } from "./texts";

export const settings: SettingsSection[] = [
  {
    id: "other-settings",
    get label() {
      return tx().title;
    },
    order: 90,
    group: "other",
    component: OtherSettings,
  },
];
