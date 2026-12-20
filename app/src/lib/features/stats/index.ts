import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "stats",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 20,
  load: () => import("./StatsDialog.svelte"),
};
