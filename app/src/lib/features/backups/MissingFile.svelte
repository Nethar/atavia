<script lang="ts">
  // Rodokmen na svém místě není (smazaný, přesunutý, odpojený disk): kde ho najít a jak ho
  // vrátit ze zálohy.
  import { invoke } from "@tauri-apps/api/core";
  import { locale, t } from "$lib/i18n";
  import { fileName } from "$lib/recent";
  import { backupDate, type BackupInfo } from "./backups";
  import { tx } from "./texts";

  let { path, onrestore, onfind, onclose }: { path: string; onrestore: () => void; onfind: () => void; onclose: () => void } = $props();

  let newest = $state<BackupInfo | null>(null);
  $effect(() => {
    const asked = path;
    newest = null;
    invoke<BackupInfo[]>("list_backups", { path: asked })
      .then((list) => asked === path && (newest = list[0] ?? null))
      .catch(() => null);
  });
</script>

<div class="missing" role="alert">
  <button class="close" onclick={onclose} aria-label={t().common.close}>✕</button>
  <strong>{tx().missingTitle(fileName(path))}</strong>
  <p class="path">{path}</p>
  <p>
    {tx().missingText}
    {#if newest}{tx().missingBackup(backupDate(newest.created).toLocaleString(locale(), { dateStyle: "medium", timeStyle: "short" }))}{/if}
  </p>
  <div class="buttons">
    {#if newest}<button class="primary" onclick={onrestore}>{t().app.restoreFromBackup}</button>{/if}
    <button onclick={onfind}>{tx().find}</button>
  </div>
</div>

<style>
  .missing { position: relative; text-align: left; margin: 0.6rem 0.75rem; padding: 0.8rem 2.4rem 0.9rem 1rem; border: 1px solid var(--warn-border); border-radius: var(--radius-lg); background: var(--warn-bg); color: var(--warn-ink); }
  p { margin: 0.25rem 0; }
  .path { font-size: 0.85rem; overflow-wrap: anywhere; }
  .buttons { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.6rem; }
  .close { position: absolute; top: 0.4rem; right: 0.4rem; border: none; background: transparent; color: inherit; }
</style>
