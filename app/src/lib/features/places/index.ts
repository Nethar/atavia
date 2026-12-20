import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "places",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 25,
  load: () => import("./PlacesDialog.svelte"),
};
