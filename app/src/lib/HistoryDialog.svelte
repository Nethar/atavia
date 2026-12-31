<script lang="ts">
  import { locale, t } from "$lib/i18n";
  // Historie změn: všechny úpravy od otevření rodokmenu. Kliknutím na krok se
  // rodokmen vrátí do stavu po něm; vrácené kroky jdou zase znovu provést.
  // Pod nimi dřívější změny z deníku v souboru: nejdou vrátit, klik ukáže kartu osoby.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "./Modal.svelte";
  import { isPortable } from "$lib/features/portable/portable";
  import type { Edited, UiError } from "./types";
  import { errorText } from "$lib/util";

  interface Entry {
    label: string;
    at: string;
  }

  interface LogEntry extends Entry {
    id: number;
    person: number | null;
    /** Kdy byla úprava vrácena zpět. */
    undone?: string | null;
  }

  let {
    version = 0,
    onchanged,
    onperson,
    onclose,
  }: {
    version?: number;
    onchanged: (edited: Edited<unknown>, message: string | null) => void;
    /** Ukázat kartu osoby (z dřívějších změn). */
    onperson?: (id: number) => void;
    onclose: () => void;
  } = $props();

  let done = $state<Entry[]>([]);
  let undone = $state<Entry[]>([]);
  let earlier = $state<LogEntry[]>([]);
  let error = $state("");
  let busy = $state(false);

  $effect(() => {
    void version;
    invoke<{ done: Entry[]; undone: Entry[]; earlier?: LogEntry[] }>("history_list").then((h) => {
      done = h.done;
      undone = h.undone;
      earlier = h.earlier ?? [];
    });
  });

  function time(at: string) {
    const d = new Date(at.endsWith("Z") ? at : at + "Z");
    return isNaN(d.getTime()) ? "" : d.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" });
  }

  /** Datum a čas u dřívějších změn (mohou být i z jiného dne). */
  function dateTime(at: string) {
    const d = new Date(at.endsWith("Z") ? at : at + "Z");
    return isNaN(d.getTime())
      ? ""
      : d.toLocaleString(locale(), { day: "numeric", month: "numeric", year: "numeric", hour: "2-digit", minute: "2-digit" });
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
    {t().dialogs.historyHint}{#if !isPortable}{" "}{t().dialogs.historyOlder}{/if}
  </p>
  {#if busy}<p class="muted small" role="status">{t().dialogs.historyWorking}</p>{/if}
  {#if error}<p class="error-text">{error}</p>{/if}
  <div class="scroll">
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
  {#if earlier.length}
    <h3 class="earlier-title">{t().dialogs.historyEarlier}</h3>
    <p class="muted small">{t().dialogs.historyEarlierHint}</p>
    <ol class="list earlier">
      {#each earlier as e (e.id)}
        <li>
          <button
            onclick={() => {
              if (e.person !== null && onperson) {
                onperson(e.person);
                onclose();
              }
            }}
            disabled={e.person === null || !onperson}
          >
            <span class="time wide">{dateTime(e.at)}</span>
            <span class="label" class:back={e.undone}>{cap(e.label)}</span>
            {#if e.undone}<span class="muted small">{t().dialogs.historyUndone(dateTime(e.undone))}</span>{/if}
          </button>
        </li>
      {/each}
    </ol>
  {/if}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error-text { color: var(--danger); }
  .scroll { max-height: 30rem; overflow-y: auto; }
  .list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: 0.4rem; }
  .earlier-title { margin: 1rem 0 0.2rem; padding-top: 0.8rem; border-top: 2px solid var(--border); font-size: 0.95rem; }
  .earlier-title + p { margin-top: 0; }
  .list.earlier button:disabled { color: var(--muted); }
  .list li + li { border-top: 1px solid var(--border); }
  .list button { width: 100%; display: flex; gap: 0.75rem; align-items: baseline; text-align: left; border: none; border-radius: 0; background: transparent; padding: 0.4rem 0.7rem; }
  .list button:not(:disabled):hover { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .list button:disabled { opacity: 1; cursor: default; }
  .list button.current { background: color-mix(in srgb, var(--accent) 16%, transparent); font-weight: 600; }
  .list button.undone { color: var(--muted); }
  .list button.undone .label, .list .label.back { text-decoration: line-through; text-decoration-color: color-mix(in srgb, var(--muted) 50%, transparent); }
  .time { font-variant-numeric: tabular-nums; color: var(--muted); font-size: 0.85rem; min-width: 2.8rem; }
  .time.wide { min-width: 8.5rem; }
  .label { flex: 1; }
  .badge { font-size: 0.75rem; padding: 0 0.4rem; border-radius: 1rem; background: var(--accent); color: #fff; font-weight: 500; }
</style>
