import type { Feature } from "../types";
import HelpBackground from "./HelpBackground.svelte";
import { tx } from "./texts";

export const feature: Feature = {
  id: "help",
  get label() {
    return tx().tipMenu;
  },
  get title() {
    return tx().tipMenuTitle;
  },
  menu: "tools",
  order: 190,
  needsTree: false,
  load: () => import("./TipDialog.svelte"),
};

/** Druhá položka: nápověda na webu. */
const helpLink: Feature = {
  id: "help-link",
  get label() {
    return tx().helpMenu;
  },
  get title() {
    return tx().helpTitle;
  },
  menu: "tools",
  order: 195,
  needsTree: false,
  load: () => import("./HelpLink.svelte"),
};

export const moreFeatures = [helpLink];
export const background = HelpBackground;
