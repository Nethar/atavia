import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "web-export",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "export",
  order: 30,
  load: () => import("./WebExportDialog.svelte"),
};
