// Zámek rodokmenu proti nechtěným změnám: akce společné pruhu nad rodokmenem (LockBar)
// a přepínači v Údajích o rodokmenu (LockToggle). Okno s heslem otevírá LockBar.
import { invoke } from "@tauri-apps/api/core";
import { flushEdits } from "$lib/leave";
import { confirmOpenElsewhere } from "$lib/openElsewhere";
import type { TreeOverview } from "$lib/types";

/** Akce zámku v jádře (features/lock.rs). */
export type LockAction = "lock" | "unlock" | "relock" | "remove";

/** Otevřené okno zámku: zamknout, odemknout do zavření, vypnout natrvalo. */
export const lockDialog = $state<{ mode: "lock" | "unlock" | "remove" | null }>({ mode: null });

/**
 * Provede akci a vrátí rodokmen znovu načtený z jádra; `null`, když si to uživatel rozmyslel
 * (rodokmen právě upravuje někdo na jiném počítači).
 */
export async function runLock(tree: TreeOverview, action: LockAction, password: string | null = null): Promise<TreeOverview | null> {
  if (action === "lock" || action === "relock") {
    // rozepsané políčko se ještě uloží
    await flushEdits();
  } else if (tree.lock.locked && tree.path && !(await confirmOpenElsewhere(tree.path, true))) return null;
  return invoke<TreeOverview>("tree_lock", { action, password });
}
