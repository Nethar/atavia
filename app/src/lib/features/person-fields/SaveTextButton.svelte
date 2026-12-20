<script lang="ts">
  import { tx } from "./texts";
  // Uloží doplňující text (poznámky, matriky) do textového souboru, jako v Ancestry 1.
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import { errorText } from "$lib/util";

  let {
    text,
    name,
    onerror,
    onsaved,
  }: {
    text: string;
    /** Navržený název souboru bez přípony. */
    name: string;
    onerror?: (message: string) => void;
    onsaved?: (path: string) => void;
  } = $props();

  async function saveFile() {
    const safe = name.replace(/[\\/:*?"<>|]+/g, " ").trim() || tx().textFilter;
    // e2e testy podstrčí cestu místo dialogu
    const hook = (window as unknown as { __saveTextPick?: () => string | null }).__saveTextPick;
    const path = hook
      ? hook()
      : await save({ defaultPath: `${safe}.txt`, filters: [{ name: tx().textFilter, extensions: ["txt"] }] });
    if (!path) return;
    try {
      await invoke("save_text", { path, text: text.replace(/\r?\n/g, "\n") });
      onsaved?.(path);
    } catch (e) {
      onerror?.(errorText(e));
    }
  }
</script>

<button class="save-text" title={tx().saveTitle} disabled={!text.trim()} onclick={saveFile}>{tx().save}</button>

<style>
  .save-text { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.8rem; font-weight: normal; }
  .save-text:disabled { color: var(--muted); }
</style>
