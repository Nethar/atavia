import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "merge-trees",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "file",
  order: 50,
  load: () => import("./MergeDialog.svelte"),
};
