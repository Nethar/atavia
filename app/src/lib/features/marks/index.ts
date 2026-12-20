// Zvýraznění přímých předků domovské osoby a dětí zemřelých v útlém věku:
// oddíl v Nastavení a načítání údajů na pozadí.
import type { SettingsSection } from "../types";
import LoadMarks from "./LoadMarks.svelte";
import MarksSettings from "./MarksSettings.svelte";
import { tx } from "./texts";

export const background = LoadMarks;

export const settings: SettingsSection[] = [
  {
    id: "marks",
    get label() {
      return tx().title;
    },
    order: 90,
    group: "cardTree",
    component: MarksSettings,
  },
];
