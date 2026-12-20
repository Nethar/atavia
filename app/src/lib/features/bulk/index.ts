import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "bulk",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 40,
  load: () => import("./BulkDialog.svelte"),
};
