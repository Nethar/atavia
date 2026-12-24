// Nová kniha, která už v rodokmenu je: nabídka při vyplňování a dotaz při uložení.
import { invoke } from "@tauri-apps/api/core";
import { sourceById, type SourceData } from "./state.svelte";

/** Odpověď jádra (`source_known`). */
export interface KnownBook {
  id: number;
  /** Nová kniha k ní nic nepřidává, použije se bez ptaní. */
  same: boolean;
}

/** Kniha z rodokmenu odpovídající rozepsané nové. Při chybě nic nenabídne. */
export async function knownBook(data: SourceData): Promise<KnownBook | null> {
  const found = await invoke<KnownBook | null>("source_known", { data }).catch(() => null);
  return found && sourceById(found.id) ? found : null;
}

type Answer = "use" | "new" | "cancel";

/** Kontrola nové knihy před založením; dotaz ukazuje KnownBookAsk. */
export class BookCheck {
  open = $state.raw<{ data: SourceData; id: number; answer: (a: Answer) => void } | null>(null);

  /** Vrátí číslo existující knihy, „new“ = založit novou, „cancel“ = uživatel se vrací k úpravám.
   *  `declined`: kniha, kterou už uživatel odmítl. Bez `ask` se neptá a odlišnou knihu založí. */
  async settle(data: SourceData, declined: number | null, ask = true): Promise<number | "new" | "cancel"> {
    const found = await knownBook(data);
    if (!found || found.id === declined) return "new";
    if (found.same) return found.id;
    if (!ask) return "new";
    const answer = await new Promise<Answer>((answer) => (this.open = { data, id: found.id, answer }));
    this.open = null;
    return answer === "use" ? found.id : answer;
  }
}
