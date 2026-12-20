// Kniha rodu: životopisy osoby a jejích potomků v jednom PDF (nabídka Export).
import type { Feature } from "../types";
import { tx } from "../biography/texts";

export const feature: Feature = {
  id: "family-book",
  get label() {
    return tx().bookMenu;
  },
  get title() {
    return tx().bookMenuTitle;
  },
  menu: "export",
  order: 62,
  load: () => import("./FamilyBookDialog.svelte"),
};
