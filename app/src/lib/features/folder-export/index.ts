import type { Feature } from "../types";
import QuickBackup from "./QuickBackup.svelte";
import { backup, backupNow } from "./backup.svelte";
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

/** Druhá položka: záloha rovnou do zapamatované složky, bez okna. */
const now: Feature = {
  id: "folder-export-now",
  get label() {
    return tx().nowMenu;
  },
  get title() {
    return tx().nowTitle;
  },
  menu: "export",
  order: 6,
  run: backupNow,
  enabled: () => backup.repeatable,
  keys: { show: "Mod+Shift+S", accel: "Shift+CmdOrCtrl+S" },
};

export const moreFeatures = [now];
export const background = QuickBackup;
