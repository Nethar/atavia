// Životopis osoby: tlačítko na kartě osoby.
import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "biography",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "person",
  order: 55,
  load: () => import("./BiographyDialog.svelte"),
};
