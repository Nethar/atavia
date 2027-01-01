<script lang="ts">
  import { locale, t } from "$lib/i18n";
  // Historie změn po dnech, od nejnovější úpravy. Klik na úpravu ukáže, co se při ní změnilo.
  // Úpravy od otevření rodokmenu jdou z rozbaleného řádku vrátit (vrácené zase obnovit),
  // dřívější z deníku v souboru jen prohlížet.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "./Modal.svelte";
  import { isPortable } from "$lib/features/portable/portable";
  import ChangeItems from "$lib/features/history/ChangeItems.svelte";
  import { itemLabel, itemValues } from "$lib/features/history/describe";
  import { byDays, rowsOf, searchText, toDate, type Entry, type HistoryList } from "$lib/features/history/history";
  import { tx } from "$lib/features/history/texts";
  import { searchWords } from "$lib/peopleList";
  import type { Edited, PersonSummary } from "./types";
  import { errorText } from "$lib/util";

  let {
    version = 0,
    people = [],
    onchanged,
    onperson,
    onclose,
  }: {
    version?: number;
    /** Osoby rodokmenu: hledá se i podle dnešního jména osoby, které se úprava týkala. */
    people?: PersonSummary[];
    onchanged: (edited: Edited<unknown>, message: string | null) => void;
    /** Ukázat kartu osoby. */
    onperson?: (id: number) => void;
    onclose: () => void;
  } = $props();

  let list = $state.raw<HistoryList>({ done: [], undone: [], earlier: [] });
  let query = $state("");
  let open = $state<string | null>(null);
  let error = $state("");
  let busy = $state(false);

  $effect(() => {
    void version;
    invoke<HistoryList>("history_list").then((h) => (list = h));
  });

  const rows = $derived(rowsOf(list));
  const words = $derived(searchWords(query));
  const names = $derived(words.length ? new Map(people.map((p) => [p.id, `${p.given} ${p.surname} ${p.birth_surname}`])) : new Map<number, string>());
  const found = $derived(
    words.length
      ? rows.filter((r) => {
          if (!r.entry) return false;
          const text = searchText(r.entry, names.get(r.entry.person ?? -1));
          return words.every((w) => text.includes(w));
        })
      : rows,
  );
  const days = $derived(byDays(found, locale()));

  function time(at: string) {
    const d = toDate(at);
    return isNaN(d.getTime()) ? "" : d.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" });
  }

  function dateTime(at: string) {
    const d = toDate(at);
    return isNaN(d.getTime())
      ? ""
      : d.toLocaleString(locale(), { day: "numeric", month: "numeric", year: "numeric", hour: "2-digit", minute: "2-digit" });
  }

  function cap(s: string) {
    return s.charAt(0).toUpperCase() + s.slice(1);
  }

  /** První změna na nerozbaleném řádku: „Narození: 1850 → 12.3.1851 a 2 další“.
      Jméno a pohlaví nové nebo smazané osoby se nepočítají, jméno je už v popisu. */
  function preview(e: Entry): string {
    const items = (e.detail?.items ?? []).filter((i) => !((i.what === "name" || i.what === "person") && (i.old === undefined || i.new === undefined)));
    if (!items.length) return "";
    const v = itemValues(items[0]);
    const value = v.note ?? (v.old !== null && v.new !== null ? `${v.old} → ${v.new}` : (v.new ?? `${v.old} → –`));
    const more = items.length - 1 + (e.detail?.more ?? 0);
    return `${itemLabel(items[0])}: ${value}${more ? ` ${tx().preview(more)}` : ""}`;
  }

  async function go(steps: number) {
    if (!steps || busy) return;
    busy = true;
    error = "";
    try {
      const edited = await invoke<Edited<string | null>>("history_go", { steps });
      onchanged(edited as Edited<unknown>, steps < 0 ? t().dialogs.historyBack(-steps) : t().dialogs.historyForward(steps));
      open = null;
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t().dialogs.historyTitle} {onclose} wide>
  <p class="muted small hint">
    {t().dialogs.historyHint}{#if !isPortable}{" "}{t().dialogs.historyOlder}{/if}
  </p>
  <input type="search" bind:value={query} placeholder={tx().search} aria-label={tx().search} />
  {#if busy}<p class="muted small" role="status">{t().dialogs.historyWorking}</p>{/if}
  {#if error}<p class="error-text">{error}</p>{/if}
  <div class="scroll">
    {#if words.length && !found.length}<p class="muted">{tx().empty}</p>{/if}
    {#each days as day (day.key)}
      {#if day.title}<h3>{day.title}</h3>{/if}
      <ol class="list">
        {#each day.rows as row (row.key)}
          {@const e = row.entry}
          <li class:open={open === row.key}>
            {#if !e}
              <div class="row start" class:current={!row.steps}>
                <span class="label">{t().dialogs.historyStart}</span>
                {#if row.steps}
                  <button onclick={() => go(row.steps ?? 0)} disabled={busy}>{tx().toStart}</button>
                {:else}<span class="badge">{t().dialogs.historyNow}</span>{/if}
              </div>
            {:else}
              {@const current = row.state === "done" && row.steps === 0}
              {@const back = row.state === "undone" || !!e.undone}
              <button class="row" class:undone={row.state === "undone"} class:current aria-expanded={open === row.key} onclick={() => (open = open === row.key ? null : row.key)}>
                <span class="arrow" aria-hidden="true">›</span>
                <span class="time">{time(e.at)}</span>
                <span class="text">
                  <span class="label" class:back>{cap(e.label)}</span>
                  {#if open !== row.key && preview(e)}<span class="preview">{preview(e)}</span>{/if}
                </span>
                {#if e.undone}<span class="muted small">{t().dialogs.historyUndone(dateTime(e.undone))}</span>{/if}
                {#if current}<span class="badge">{t().dialogs.historyNow}</span>{/if}
              </button>
              {#if open === row.key}
                <div class="detail">
                  <ChangeItems detail={e.detail} title={e.label} undone={row.state === "undone" || !!e.undone} />
                  {#if row.steps || (e.person !== null && onperson)}
                    <div class="actions">
                      {#if row.steps}
                        <button onclick={() => go(row.steps ?? 0)} disabled={busy}>{row.steps < 0 ? tx().goBack : tx().goForward}</button>
                      {/if}
                      {#if e.person !== null && onperson}
                        <button
                          onclick={() => {
                            onperson(e.person!);
                            onclose();
                          }}>{tx().showCard}</button
                        >
                      {/if}
                    </div>
                  {/if}
                </div>
              {/if}
            {/if}
          </li>
        {/each}
      </ol>
    {/each}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .hint { margin-top: 0; }
  .error-text { color: var(--danger); }
  input[type="search"] { width: 100%; box-sizing: border-box; margin-bottom: 0.6rem; }
  .scroll { height: 30rem; max-height: 55vh; overflow-y: auto; }
  h3 { position: sticky; top: 0; z-index: 1; margin: 0; padding: 0.5rem 0 0.3rem; background: var(--panel); font-size: 0.95rem; }
  .list { list-style: none; margin: 0 0 0.6rem; padding: 0; border: 1px solid var(--border); border-radius: 0.4rem; overflow: hidden; }
  .list li + li { border-top: 1px solid var(--border); }
  .list li.open { background: color-mix(in srgb, var(--accent) 5%, transparent); }
  .row { width: 100%; box-sizing: border-box; display: flex; gap: 0.6rem; align-items: baseline; text-align: left; border: none; border-radius: 0; background: transparent; padding: 0.4rem 0.7rem; }
  button.row:hover { background: var(--hover); }
  .row.current { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .row.undone { color: var(--muted); }
  .row.start { padding-left: 1.9rem; color: var(--muted); }
  .row.start button { font-size: 0.85rem; }
  .arrow { flex: none; width: 0.6rem; color: var(--muted); }
  .open .arrow { transform: rotate(90deg); }
  .time { flex: none; font-variant-numeric: tabular-nums; color: var(--muted); font-size: 0.85rem; min-width: 2.8rem; }
  .text { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .start .label { flex: 1; }
  .label.back { text-decoration: line-through; text-decoration-color: color-mix(in srgb, var(--muted) 50%, transparent); }
  .preview { color: var(--muted); font-size: 0.85rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .detail { padding: 0.2rem 0.9rem 0.7rem 5.5rem; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.6rem; }
  .badge { flex: none; font-size: 0.75rem; padding: 0 0.4rem; border-radius: 1rem; background: var(--accent); color: var(--accent-ink); font-weight: 500; }
</style>
