<script lang="ts">
  import { switchTree } from "$lib/leave";
  import { locale, t } from "$lib/i18n";
  // Zálohy rodokmenu: seznam, obnovení a složka záloh. Při poškozeném souboru
  // se otevře samo a nabídne obnovení z poslední zálohy.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "./Modal.svelte";
  import { sizeLabel } from "./features/media/api";
  import { isPortable } from "./features/portable/portable";
  import { diffError, diffText, type BackupDiff } from "./features/backups/diff";
  import { tx as backupsTx } from "./features/backups/texts";
  import { tx as portableTx } from "./features/portable/texts";

  interface BackupInfo {
    path: string;
    created: string;
    size: number;
    before_restore: boolean;
    /** Proč byl stav odložený („před obnovením“). */
    label: string;
  }

  let {
    path,
    damaged = false,
    onrestored,
    onclose,
  }: {
    path: string;
    damaged?: boolean;
    onrestored: (path: string) => void;
    onclose: () => void;
  } = $props();

  let backups = $state<BackupInfo[]>([]);
  let loaded = $state(false);
  let error = $state("");
  let confirming = $state<BackupInfo | null>(null);
  /** Záloha chráněná heslem čeká na zadání hesla. */
  let askPassword = $state<BackupInfo | null>(null);
  let password = $state("");

  /** V čem se záloha liší od dnešního stavu, podle cesty zálohy. */
  let diffs = $state<Record<string, string>>({});
  /** U poškozeného rodokmenu není s čím porovnávat. */
  const compares = $derived(!damaged && !isPortable);

  $effect(() => {
    let open = true;
    invoke<BackupInfo[]>("list_backups", { path }).then(async (list) => {
      backups = list;
      loaded = true;
      if (!compares) return;
      // jedna po druhé od nejnovější; po zavření okna se další nečte
      for (const b of list) {
        if (!open) return;
        diffs[b.path] = await invoke<BackupDiff>("backup_diff", { backup: b.path }).then(diffText, diffError);
      }
    });
    return () => (open = false);
  });

  /** Čas zálohy (uložený v UTC) v místním čase. */
  function local(created: string) {
    return new Date(created.replace(" ", "T") + "Z").toLocaleString(locale());
  }

  async function restore(b: BackupInfo, pw: string | null = null) {
    error = "";
    try {
      await switchTree(() => invoke("restore_backup", { backup: b.path, path, password: pw }));
      onrestored(path);
    } catch (e) {
      const err = e as { code?: string; message?: string };
      if (err.code === "password_required" || err.code === "wrong_password") {
        confirming = null;
        askPassword = b;
        if (err.code === "wrong_password") error = t().dialogs.wrongBackupPassword;
      } else {
        error = err.message ?? String(e);
      }
    }
  }
</script>

<Modal title={damaged ? t().dialogs.damagedTitle : t().dialogs.backupsTitle} {onclose} keepOnLeave>
  {#if isPortable}
    {#if damaged}<p>{portableTx().damaged(path.split(/[\\/]/).pop() ?? path)}</p>{/if}
    <p>{portableTx().noBackups}</p>
  {:else if damaged}
    <p>{t().dialogs.damagedText(path.split(/[\\/]/).pop() ?? path)}</p>
  {:else}
    <p class="muted small">{t().dialogs.backupsHint} {backupsTx().hint}</p>
  {/if}
  {#if error}<p class="error-text">{error}</p>{/if}
  {#if isPortable}
    <!-- přenosná verze zálohy nemá -->
  {:else if loaded && backups.length === 0}
    <p class="muted">{t().dialogs.noBackups}</p>
  {:else}
    <ul class="list">
      {#each backups as b, i (b.path)}
        <li>
          <span class="what">{local(b.created)}{#if i === 0}{" "}<span class="muted small">{t().dialogs.newest}</span>{/if}{#if b.before_restore}{" "}<span class="muted small">({b.label})</span>{/if}
            {#if compares}<span class="diff">{diffs[b.path] ?? backupsTx().comparing}</span>{/if}</span>
          <span class="muted small">{sizeLabel(b.size)}</span>
          <button onclick={() => (damaged ? restore(b) : (confirming = b))}>{t().dialogs.restore}</button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if askPassword}
    <form
      class="confirm"
      onsubmit={(e) => {
        e.preventDefault();
        restore(askPassword!, password);
      }}
    >
      <p>{t().dialogs.backupPassword(local(askPassword.created))}</p>
      <!-- svelte-ignore a11y_autofocus -->
      <input type="password" name="backup-password" bind:value={password} placeholder={t().app.password} autofocus />
      <button type="button" onclick={() => (askPassword = null)}>{t().common.cancel}</button>
      <button type="submit" class="primary">{t().dialogs.restore}</button>
    </form>
  {/if}
  {#if confirming}
    <div class="confirm">
      <p>{t().dialogs.restoreQuestion(local(confirming.created))}</p>
      <button onclick={() => (confirming = null)}>{t().common.no}</button>
      <button class="primary" onclick={() => restore(confirming!)}>{t().dialogs.restore}</button>
    </div>
  {/if}
  {#snippet footer()}
    {#if !isPortable}<button onclick={() => invoke("open_backups_folder", { path })}>{t().dialogs.openBackupsFolder}</button>{/if}
    <span style="flex: 1"></span>
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .list { list-style: none; padding: 0; margin: 0.5rem 0; max-height: 20rem; overflow: auto; }
  .list li { display: flex; align-items: center; gap: 0.75rem; padding: 0.3rem 0; border-bottom: 1px solid var(--border); }
  .what { flex: 1; }
  .diff { display: block; font-size: 0.85rem; color: var(--muted); }
  .confirm { margin-top: 0.75rem; padding: 0.6rem; border: 1px solid var(--accent); border-radius: 0.4rem; }
  .confirm p { margin: 0 0 0.5rem; }
</style>
