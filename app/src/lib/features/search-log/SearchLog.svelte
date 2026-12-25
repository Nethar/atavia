<script lang="ts">
  // „Kde už jsem hledal“ na kartě osoby u poznámek: knihy, které se kvůli osobě prošly bez
  // výsledku, a knihy, které ještě zbývá projít. Pramenem osoby se kniha tímhle nestane.
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { tick, untrack } from "svelte";
  import { eventLabel } from "$lib/labels";
  import { rowKeys } from "$lib/rowKeys";
  import type { EventData, SourceSearch } from "$lib/types";
  import SourcePicker from "../sources/SourcePicker.svelte";
  import { safeUrl, sourceById, sourceLabel, type ArchiveRecord, type CitationHeader, type EventQuery, type SourceData } from "../sources/state.svelte";
  import NewBookDialog from "./NewBookDialog.svelte";
  import { tx } from "./texts";

  let {
    searches = $bindable(),
    events,
    adding = false,
    onclose,
  }: {
    searches: SourceSearch[];
    events: EventData[];
    /** Seznam právě otevřel odkaz: rovnou se vybírá první kniha. */
    adding?: boolean;
    /** Prázdný seznam se má zase schovat. */
    onclose: () => void;
  } = $props();

  let picking = $state(untrack(() => adding));
  /** Nová kniha, kterou uživatel právě vyplňuje. */
  let book = $state.raw<{ known: Partial<SourceData> | null; page: string } | null>(null);
  let rows = $state<HTMLDivElement | null>(null);

  // rodiče se hledají v knize narozených, takže se nabízejí knihy k narození osoby
  const birth = $derived(events.find((e) => e.kind === "birth") ?? events.find((e) => e.kind === "baptism"));
  const query = $derived<EventQuery>({ kind: "birth", date: birth?.date ?? "", place: birth?.place ?? "" });
  const about = $derived([[eventLabel("birth"), birth?.date].filter(Boolean).join(" "), birth?.place].filter(Boolean).join(", "));

  function stop() {
    picking = false;
    if (!searches.length) onclose();
  }

  /** Přidá knihu a kurzor dá do prohledaných let. Kniha bez let se podruhé nepřidá. */
  async function add(source: number, extent = "") {
    book = null;
    picking = false;
    let at = searches.findIndex((s) => s.source === source && s.extent.trim() === extent.trim());
    if (at < 0) {
      searches = [...searches, { source, extent, state: "not_found" }];
      at = searches.length - 1;
    }
    await tick();
    rows?.querySelectorAll<HTMLInputElement>("input[data-extent]")[at]?.focus();
  }

  function remove(i: number) {
    searches = searches.filter((_, j) => j !== i);
    if (!searches.length && !picking) onclose();
  }

  /** Vložený popis knihy nebo stránka z webu archivu: známou knihu přidá, jinak nabídne založení. */
  async function takeLine(text: string): Promise<boolean> {
    if (text.includes("\n")) {
      const page = await invoke<ArchiveRecord | null>("source_from_archive", { text }).catch(() => null);
      if (page) {
        if (page.existing !== null) await add(page.existing);
        else book = { known: page.data, page: "" };
        return true;
      }
    }
    const line = await invoke<CitationHeader | null>("citation_header", { text }).catch(() => null);
    if (!line) return false;
    const { title, repository, call_number, note, page } = line;
    if (line.existing !== null) await add(line.existing, page);
    else book = { known: { title, repository, call_number, note }, page };
    return true;
  }

  const open = (url: string) => openUrl(url).catch(() => {});
</script>

<h3>{tx().title}</h3>
<div class="log" bind:this={rows} data-search-log>
  {#each searches as s, i}
    {@const source = sourceById(s.source)}
    {@const url = safeUrl(source?.url ?? "")}
    <div class="row" use:rowKeys>
      <span class="book" title={sourceLabel(source)}>{source?.title ?? "?"}{#if url}<button type="button" class="icon" tabindex="-1" title={tx().openLink} aria-label={tx().openLink} onclick={() => open(url)}>↗</button>{/if}</span>
      <input data-extent bind:value={s.extent} placeholder={tx().extentHint} title={tx().extent} aria-label={tx().extent} />
      <select class={s.state} bind:value={s.state} title={tx().result} aria-label={tx().result}>
        <option value="not_found">{tx().states.not_found}</option>
        <option value="todo">{tx().states.todo}</option>
      </select>
      <button type="button" class="icon" tabindex="-1" data-row-remove title={tx().remove} aria-label={tx().remove} onclick={() => remove(i)}>✕</button>
    </div>
  {/each}
  {#if picking}
    <div class="row pick" use:rowKeys>
      <SourcePicker label="" event={query} eventText={about} focused onpick={(id) => add(id)} onnew={(title) => (book = { known: title ? { title } : null, page: "" })} online={takeLine} onclear={stop} />
      <button type="button" class="icon" tabindex="-1" data-row-remove title={tx().cancel} aria-label={tx().cancel} onclick={stop}>✕</button>
    </div>
  {:else}
    <button type="button" class="link" title={tx().addTitle} onclick={() => (picking = true)}>{tx().add}</button>
  {/if}
</div>
{#if book}
  <NewBookDialog known={book.known} event={query} onsave={(id, page) => add(id, page || book?.page)} onclose={() => (book = null)} />
{/if}

<style>
  h3 { margin: 0.4rem 0 0.3rem; font-size: 1rem; font-weight: 400; color: var(--muted); }
  .log { display: flex; flex-direction: column; gap: 0.3rem; margin-bottom: 0.9rem; container-type: inline-size; }
  .row { display: grid; grid-template-columns: minmax(0, 1fr) 8rem auto auto; gap: 0.4rem; align-items: center; }
  .row.pick { grid-template-columns: minmax(0, 1fr) auto; }
  .book { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row input { min-width: 0; }
  select.not_found { color: var(--danger-ink); }
  select.todo { color: var(--warn-ink); }
  /* úzký sloupec karty: název knihy na vlastním řádku */
  @container (max-width: 32rem) {
    .row:not(.pick) { grid-template-columns: minmax(0, 1fr) auto auto; }
    .row:not(.pick) .book { grid-column: 1 / -1; }
  }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
  .link { align-self: flex-start; border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; }
</style>
