// Video a obrázky (pro sociální sítě): položka v ⋯ Další na kartě osoby a v nabídce Tisk a export.
import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "video",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "person",
  order: 57,
  load: () => import("./VideoDialog.svelte"),
};

export const moreFeatures: Feature[] = [
  {
    id: "video-export",
    get label() {
      return tx().menu;
    },
    get title() {
      return tx().menuTitle;
    },
    menu: "export",
    order: 35,
    load: () => import("./VideoDialog.svelte"),
  },
];
