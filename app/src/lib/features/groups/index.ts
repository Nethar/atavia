import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "groups",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 20,
  load: () => import("./GroupsDialog.svelte"),
};
