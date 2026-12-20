import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "gedcom-import",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "file",
  order: 10,
  needsTree: false,
  load: () => import("./GedcomImport.svelte"),
};
