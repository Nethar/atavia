import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "small-copy",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "export",
  hidden: true,
  order: 4,
  load: () => import("./SmallCopyDialog.svelte"),
};
