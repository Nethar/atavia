<script lang="ts">
  // Okno Historie a zálohy: záložka Změny (jednotlivé úpravy) a Zálohy (celý rodokmen z dřívějška).
  // Bez otevřeného rodokmenu, u poškozeného souboru a z kontroly souboru jsou v něm jen zálohy.
  import type { Snippet } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import { isPortable } from "../portable/portable";
  import BackupsPane from "./BackupsPane.svelte";
  import type { BackupsTab } from "./backups";

  let {
    path,
    tab = $bindable("backups"),
    damaged = false,
    file,
    changes,
    onrestored,
    onopen,
    onclose,
  }: {
    /** Rodokmen, jehož zálohy se ukážou první; null = naposledy zálohovaný. */
    path: string | null;
    tab?: BackupsTab;
    damaged?: boolean;
    /** Soubor zálohy otevřený přímo ze složky záloh. */
    file?: string;
    /** Obsah záložky Změny; bez něj okno záložky nemá. */
    changes?: Snippet;
    onrestored: (path: string) => void;
    /** Otevřít místo zálohy `file` její současný rodokmen. */
    onopen?: (path: string) => void;
    onclose: () => void;
  } = $props();

  /** Složka záloh právě vybraného rodokmenu. */
  let dir = $state<string | null>(null);
  const shown = $derived(changes ? tab : "backups");
  const title = $derived(damaged ? t().dialogs.damagedTitle : changes ? t().dialogs.historyTitle : t().dialogs.backupsTitle);
  const TABS = ["changes", "backups"] as const;

  function key(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    tab = tab === "changes" ? "backups" : "changes";
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-tab=${tab}]`)?.focus();
  }
</script>

<Modal {title} {onclose} wide={!!changes} keepOnLeave>
  {#if changes}
    <div class="tabs" role="tablist" aria-label={title} tabindex="-1" onkeydown={key}>
      {#each TABS as id (id)}
        <button role="tab" data-tab={id} aria-selected={shown === id} tabindex={shown === id ? 0 : -1} onclick={() => (tab = id)}>
          {id === "changes" ? t().dialogs.historyTab : t().dialogs.backupsTab}
        </button>
      {/each}
    </div>
  {/if}
  {#if changes && shown === "changes"}
    {@render changes()}
  {:else}
    <BackupsPane {path} {damaged} {file} {onrestored} {onopen} {onclose} bind:dir />
  {/if}
  {#snippet footer()}
    {#if shown === "backups" && !isPortable}
      <button onclick={() => invoke("open_backups_folder", { dir })}>{t().dialogs.openBackupsFolder}</button>
    {/if}
    <span style="flex: 1"></span>
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .tabs { display: flex; gap: 0.25rem; margin: -1rem -1rem 1rem; padding: 0 1rem; border-bottom: 1px solid var(--border); }
  .tabs button { border: none; border-bottom: 3px solid transparent; border-radius: 0; background: none; padding: 0.6rem 0.9rem; color: var(--muted); }
  .tabs button:hover { background: var(--hover); }
  .tabs button[aria-selected="true"] { color: var(--accent); border-bottom-color: var(--accent); font-weight: 600; }
</style>
