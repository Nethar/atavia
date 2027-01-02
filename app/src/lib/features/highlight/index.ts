// Barvy příbuzných v seznamu osob: oddíl v Nastavení. Zapnout a vypnout jdou i v nabídce nad seznamem.
import type { SettingsSection } from "../types";
import KinSettings from "./KinSettings.svelte";
import { tx } from "./texts";

export const settings: SettingsSection[] = [
  {
    id: "highlight",
    get label() {
      return tx().title;
    },
    order: 60,
    group: "look",
    component: KinSettings,
  },
];
