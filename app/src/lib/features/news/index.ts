// Co přibylo: přehled v nabídce Přehledy.
import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "news",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 28,
  load: () => import("./NewsDialog.svelte"),
};
