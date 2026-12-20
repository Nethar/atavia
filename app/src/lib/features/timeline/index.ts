import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "timeline",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 27,
  load: () => import("./TimelineDialog.svelte"),
};
