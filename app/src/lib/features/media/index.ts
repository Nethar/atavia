import type { Feature } from "../types";
import ShrinkAsk from "./ShrinkAsk.svelte";
import { tx } from "./texts";

export const feature: Feature = {
  id: "media",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 40,
  load: () => import("./MediaManager.svelte"),
};

/** Dotaz na převod velkého obrázku z disku; ptá se kterékoli okno, které soubory vkládá. */
export const background = ShrinkAsk;
