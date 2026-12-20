import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "audit",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  panel: true,
  order: 30,
  load: () => import("./AuditDialog.svelte"),
};
