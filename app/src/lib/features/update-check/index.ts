import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "update-check",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 990,
  needsTree: false,
  load: () => import("./UpdateCheck.svelte"),
};
