import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "split",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "file",
  order: 90,
  load: () => import("./SplitDialog.svelte"),
};
