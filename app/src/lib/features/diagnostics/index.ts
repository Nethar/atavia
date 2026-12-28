// Hláška o chybě programu a popis chyby ke zkopírování.
import type { Feature } from "../types";
import { showPanel } from "./panel";
import { tx } from "./texts";

export const feature: Feature = {
  id: "report-problem",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  needsTree: false,
  run: () => void showPanel({ kind: "manual" }),
};
