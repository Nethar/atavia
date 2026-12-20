// Místo pro nový soubor rodokmenu. Převedený, nový i oddělený rodokmen se hned uloží,
// aby se nic neztratilo při pádu programu a nemuselo se myslet na „Uložit jako“.
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { t } from "$lib/i18n";

/** Proč se okno pro uložení ukazuje (text přímo v okně). */
export type TreeFileReason = "import" | "new" | "split";

let automated: Promise<boolean> | null = null;

/**
 * Zeptá se, kam rodokmen uložit. Navrhne název vedle převáděného souboru `source`,
 * jinak `name` ve složce Dokumenty (existující soubor nepřepíše). Vrací cestu, nebo
 * null, když uživatel okno zavřel. Testy ovládání okno přeskočí a vezmou návrh.
 */
export async function chooseTreeFile(reason: TreeFileReason, name: string, source: string | null = null): Promise<string | null> {
  const suggested = await invoke<string>("suggest_tree_path", { source, name });
  automated ??= invoke<boolean>("automated_test").catch(() => false);
  if (await automated) return suggested;
  const title =
    reason === "import" ? t().app.saveImportTitle : reason === "new" ? t().app.saveNewTitle : t().app.saveSplitTitle;
  const path = await save({
    title,
    defaultPath: suggested,
    filters: [{ name: t().app.filterAtavia, extensions: ["atavia"] }],
  });
  return path ?? null;
}

/** Je soubor rodokmenem Atavia (jinak se převádí, např. z Ancestry 1)? */
export const isAtaviaFile = (path: string) => /\.(atavia|ancestry)$/i.test(path);
