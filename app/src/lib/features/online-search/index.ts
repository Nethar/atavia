// Hledat předka online: tlačítko na kartě osoby.
import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "online-search",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "person",
  order: 57,
  load: () => import("./OnlineSearchDialog.svelte"),
};
