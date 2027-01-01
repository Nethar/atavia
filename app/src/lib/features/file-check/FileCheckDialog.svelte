<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import HistoryAndBackups from "../backups/HistoryAndBackups.svelte";
  import Modal from "$lib/Modal.svelte";
  import { locale, t } from "$lib/i18n";
  import { isPortable } from "../portable/portable";
  import type { AppApi } from "../types";
  import { brokenCount, checkFile, details, type FileReport } from "./state.svelte";
  import { tx } from "./texts";

  let { app, path, report, onclose }: { app: AppApi; path: string; report: FileReport; onclose: () => void } = $props();
  let backups = $state(false);
  let copied = $state(false);

  // složeno po částech, aby adresu nesbírali roboti
  const email = ["atavia", "nethar.cz"].join("@");
  const outside = $derived(report.outside.at(-1));
  const text = $derived(details(report));
  /** Vrátit se k záloze má smysl po zásahu zvenku a jen v rodokmenu, do kterého jde zapisovat. */
  const canRestore = $derived(!!outside && !isPortable && !app.tree?.read_only && !app.tree?.lock.locked);

  async function copy() {
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

{#if backups}
  <HistoryAndBackups
    {path}
    onclose={() => (backups = false)}
    onrestored={async (p) => {
      onclose();
      await app.openFile(p);
      void checkFile();
    }}
  />
{:else}
  <Modal title={tx().title} {onclose}>
    {#if outside}
      <p>{tx().outside(brokenCount(report), new Date(outside.at).toLocaleDateString(locale()))}</p>
      {#if canRestore}<p>{tx().restoreHint}</p>{/if}
    {:else}
      <p>{tx().ours(brokenCount(report))}</p>
      <p>{tx().send} <button type="button" class="link" onclick={() => openUrl(`mailto:${email}?subject=Atavia%202`)}>{email}</button></p>
    {/if}
    <p class="muted">{tx().calm}</p>
    <pre>{text}</pre>
    <p class="muted small">{tx().privacy}</p>
    {#snippet footer()}
      <button onclick={copy}>{copied ? t().dialogs.copied : tx().copy}</button>
      {#if canRestore}<button onclick={() => (backups = true)}>{tx().restore}</button>{/if}
      <span style="flex: 1"></span>
      <button class="primary" onclick={onclose}>{t().common.close}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  pre { margin: 0.5rem 0 0.3rem; padding: 0.5rem 0.7rem; max-height: 12rem; overflow: auto; font-size: 0.85rem; white-space: pre-wrap; border: 1px solid var(--border); border-radius: var(--radius); background: var(--hover); user-select: text; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; margin: 0; }
  .link { border: none; background: transparent; padding: 0; color: var(--accent); text-decoration: underline; }
</style>
