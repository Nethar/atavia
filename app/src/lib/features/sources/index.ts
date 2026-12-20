// Prameny a citace: správa pramenů v nabídce Nástroje; na pozadí drží seznam
// pramenů aktuální pro formulář a kartu osoby.
import type { Feature } from "../types";
import SourcesSync from "./SourcesSync.svelte";
import { tx } from "./texts";

export const feature: Feature = {
  id: "sources",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 25,
  load: () => import("./SourcesDialog.svelte"),
};

export const background = SourcesSync;
