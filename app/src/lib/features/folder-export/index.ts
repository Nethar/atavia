import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "folder-export",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "export",
  order: 5,
  load: () => import("./FolderExport.svelte"),
};
