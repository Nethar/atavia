import type { Feature } from "../types";
import BulkDialog from "./BulkDialog.svelte";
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
  component: BulkDialog,
};
