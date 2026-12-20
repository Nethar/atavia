import { invoke } from "@tauri-apps/api/core";
import type { Feature } from "../types";
import { loadSettings, today, type Anniversary } from "./calendar";
import { reminder } from "./state";
import { tx } from "./texts";

export const feature: Feature = {
  id: "anniversaries",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "tools",
  panel: true,
  order: 10,
  load: () => import("./AnniversariesDialog.svelte"),
  // Po otevření rodokmenu připomene dnešní a nejbližší výročí (dá se vypnout).
  async onTreeOpened() {
    const s = loadSettings();
    if (!s.remind) return false;
    const list = await invoke<Anniversary[]>("calendar_upcoming", {
      today: today(),
      days: s.remindDays,
      filter: s.remindFilter,
    });
    reminder.list = list.length ? list : null;
    return list.length > 0;
  },
};
