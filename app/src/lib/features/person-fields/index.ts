import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "person-fields",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 70,
  load: () => import("./CustomLabelsFeature.svelte"),
};
