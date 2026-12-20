<script lang="ts">
  import { locale, t } from "$lib/i18n";
  // Historie změn: všechny úpravy od otevření rodokmenu. Kliknutím na krok se
  // rodokmen vrátí do stavu po něm; vrácené kroky jdou zase znovu provést.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "./Modal.svelte";
  import type { Edited, UiError } from "./types";
  import { errorText } from "$lib/util";

  interface Entry {
    label: string;
    at: string;
  }

  let {
    version = 0,
    onchanged,
    onclose,
  }: {
    version?: number;
    onchanged: (edited: Edited<unknown>, message: string | null) => void;
    onclose: () => void;
  } = $props();

  let done = $state<Entry[]>([]);
  let undone = $state<Entry[]>([]);
  let error = $state("");
  let busy = $state(false);

  $effect(() => {
    void version;
    invoke<{ done: Entry[]; undone: Entry[] }>("history_list").then((h) => {
      done = h.done;
      undone = h.undone;
    });
  });

  function time(at: string) {
    const d = new Date(at.endsWith("Z") ? at : at + "Z");
    return isNaN(d.getTime()) ? "" : d.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" });
  }

  function cap(s: string) {
    return s.charAt(0).toUpperCase() + s.slice(1);
  }

  async function go(steps: number) {
    if (!steps || busy) return;
    busy = true;
    error = "";
    try {
      const edited = await invoke<Edited<string | null>>("history_go", { steps });
      onchanged(edited as Edited<unknown>, steps < 0 ? t().dialogs.historyBack(-steps) : t().dialogs.historyForward(steps));
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t().dialogs.historyTitle} {onclose}>
  <p class="muted small">
    {t().dialogs.historyHint}
  </p>
  {#if error}<p class="error-text">{error}</p>{/if}
  <ol class="list">
    <li>
      <button class:current={done.length === 0} onclick={() => go(-done.length)} disabled={busy || done.length === 0}>
        <span class="label">{t().dialogs.historyStart}</span>
      </button>
    </li>
    {#each done as e, i (i)}
      <li>
        <button class:current={i === done.length - 1} onclick={() => go(-(done.length - 1 - i))} disabled={busy || i === done.length - 1}>
          <span class="time">{time(e.at)}</span>
          <span class="label">{cap(e.label)}</span>
          {#if i === done.length - 1}<span class="badge">{t().dialogs.historyNow}</span>{/if}
        </button>
      </li>
    {/each}
    {#each undone as e, j (j)}
      <li>
        <button class="undone" onclick={() => go(j + 1)} disabled={busy}>
          <span class="time">{time(e.at)}</span>
          <span class="label">{cap(e.label)}</span>
        </button>
      </li>
    {/each}
  </ol>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error-text { color: var(--danger); }
  .list { list-style: none; margin: 0; padding: 0; max-height: 26rem; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  .list li + li { border-top: 1px solid var(--border); }
  .list button { width: 100%; display: flex; gap: 0.75rem; align-items: baseline; text-align: left; border: none; border-radius: 0; background: transparent; padding: 0.4rem 0.7rem; }
  .list button:not(:disabled):hover { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .list button:disabled { opacity: 1; cursor: default; }
  .list button.current { background: color-mix(in srgb, var(--accent) 16%, transparent); font-weight: 600; }
  .list button.undone { color: var(--muted); }
  .list button.undone .label { text-decoration: line-through; text-decoration-color: color-mix(in srgb, var(--muted) 50%, transparent); }
  .time { font-variant-numeric: tabular-nums; color: var(--muted); font-size: 0.85rem; min-width: 2.8rem; }
  .label { flex: 1; }
  .badge { font-size: 0.75rem; padding: 0 0.4rem; border-radius: 1rem; background: var(--accent); color: #fff; font-weight: 500; }
</style>
