// Úpravy přímo na kartě osoby (jako v Ancestry 1): oddíl v Nastavení.
// Samotný formulář na kartě je CardEditor.svelte, kartu skládá PersonCardView.
import type { SettingsSection } from "../types";
import CardSettings from "./CardSettings.svelte";
import { tx } from "./texts";

export const settings: SettingsSection[] = [
  {
    id: "card-edit",
    get label() {
      return tx().title;
    },
    order: 80,
    group: "cardTree",
    component: CardSettings,
  },
];
