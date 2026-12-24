// Motiv vzhledu: oddíl v Nastavení (Výchozí, Rodinná kronika, Čitelný).
import type { SettingsSection } from "../types";
import ThemeSettings from "./ThemeSettings.svelte";
import { tx } from "./texts";
import { applyTheme, savedTheme } from "./theme";
import { applyScheme, savedScheme } from "./scheme";
import { applyFontLevel, savedFontLevel } from "./fontSize.svelte";
import { applyCompact, savedCompact } from "./density.svelte";

// uložený motiv platí hned po spuštění
applyTheme(savedTheme());
// i světlá nebo tmavá podoba
applyScheme(savedScheme());
// i uložená velikost písma
applyFontLevel(savedFontLevel());
// i kompaktní vzhled
applyCompact(savedCompact());

export const settings: SettingsSection[] = [
  {
    id: "theme",
    get label() {
      return tx().title;
    },
    order: 5,
    group: "look",
    component: ThemeSettings,
  },
];
