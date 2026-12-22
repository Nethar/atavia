// K ověření: seznam údajů, které čekají na ověření v prameni (nabídka Přehledy, v levém sloupci).
import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "unverified",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  order: 30,
  panel: true,
  load: () => import("./UnverifiedPanel.svelte"),
};
