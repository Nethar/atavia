// Vztah dvou osob: okno Příbuzní a vztahy z nabídky Přehledy, rovnou na záložce se vztahem.
import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "relationship",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 38,
  load: () => import("./RelationshipDialog.svelte"),
};
