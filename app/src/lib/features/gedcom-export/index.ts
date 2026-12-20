import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "gedcom-export",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "export",
  order: 10,
  load: () => import("./GedcomExport.svelte"),
};
