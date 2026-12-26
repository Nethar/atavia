<script lang="ts">
  import { announceDeleted } from "$lib/deleted.svelte";
  import { tx } from "./texts";
  import { locale, t } from "$lib/i18n";
  // Všechny fotky, dokumenty a soubory rodokmenu: hledání, filtry (nepoužité,
  // chybějící soubory …), hromadná záměna části cest a uložení odkazovaných
  // souborů do rodokmenu.
  import Modal from "$lib/Modal.svelte";
  import type { Edited } from "$lib/types";
  import type { FeatureProps } from "../types";
  import InsertMedia from "./InsertMedia.svelte";
  import MediaDetail from "./MediaDetail.svelte";
  import MediaPlace from "./MediaPlace.svelte";
  import MediaThumb from "./MediaThumb.svelte";
  import ShrinkDialog from "./ShrinkDialog.svelte";
  import { tx as placeTx } from "./placeTexts";
  import { tx as shrinkTx } from "./shrinkTexts";
  import CropOnlyDialog from "./CropOnlyDialog.svelte";
  import { cx } from "./cropOnlyTexts";
  import { treeFile } from "$lib/readOnly.svelte";
  import {
    api,
    errorText,
    fileName,
    kindLabel,
    locateMissing,
    pickFiles,
    personsLabel,
    sizeLabel,
    type MediaItem,
    type NewMedia,
  } from "./api";
  import { MEDIA_COLUMNS, nextSort, parseSort, sortMedia } from "./mediaSort";

  let { app, onclose }: FeatureProps = $props();

  let all = $state<MediaItem[] | null>(null);
  let query = $state("");
  let filter = $state("all");
  const SORT_KEY = "atavia.media.sort";
  let sort = $state(parseSort(localStorage.getItem(SORT_KEY)));
  $effect(() => localStorage.setItem(SORT_KEY, sort.desc ? `${sort.by} desc` : sort.by));
  let detail = $state<number | null>(null);
  let inserting = $state<string[] | null>(null);
  let shrinking = $state(false);
  let cropping = $state(false);
  /** Okno, kde jsou soubory uložené, nebo rovnou návrat do rodokmenu. */
  let placing = $state<"places" | "in" | null>(null);
  /** Složka, ve které byly soubory, které teď chybí. */
  let missingFolder = $state<string | null>(null);
  let replacing = $state<{ from: string; to: string } | null>(null);

  async function load() {
    try {
      const items = await api.all();
      missingFolder = items.some((m) => m.missing) ? (await api.places()).missing_folder : null;
      all = items;
    } catch (e) {
      app.error(errorText(e));
    }
  }
  $effect(() => {
    void app.version;
    load();
  });

  function fold(s: string): string {
    return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  }

  const FILTERS: Record<string, (m: MediaItem) => boolean> = {
    all: () => true,
    photo: (m) => m.kind === "photo",
    document: (m) => m.kind === "document",
    file: (m) => m.kind === "file",
    portrait: (m) => m.kind === "portrait" || m.portraits > 0,
    cited: (m) => m.citations > 0,
    unused: (m) => m.persons === 0 && m.portraits === 0 && m.citations === 0,
    linked: (m) => !m.embedded,
    missing: (m) => m.missing,
  };

  const sorted = $derived(sortMedia(all ?? [], sort, locale(), kindLabel));
  const list = $derived(
    sorted.filter(
      (m) =>
        FILTERS[filter](m) &&
        (!query.trim() ||
          fold(`${m.title} ${m.year} ${m.comment} ${m.linked_path ?? ""}`).includes(fold(query.trim()))),
    ),
  );
  const counts = $derived(
    Object.fromEntries(Object.entries(FILTERS).map(([k, f]) => [k, (all ?? []).filter(f).length])),
  );
  const unused = $derived((all ?? []).filter(FILTERS.unused));
  const embedded = $derived((all ?? []).filter((m) => m.embedded));
  const linkedOk = $derived((all ?? []).filter((m) => !m.embedded && !m.missing));

  /** Kde se soubor používá: „2 osoby, portrét, snímek u 1 zápisu“. */
  function usage(m: MediaItem): string {
    const parts = [
      m.persons ? personsLabel(m.persons) : "",
      m.portraits ? tx().portraitTag : "",
      m.citations ? tx().citationTag(m.citations) : "",
    ].filter(Boolean);
    return parts.join(", ") || tx().notUsed;
  }

  async function run<T>(action: () => Promise<Edited<T>>): Promise<T | undefined> {
    try {
      const edited = await action();
      app.applyEdited(edited as Edited<unknown>);
      return edited.value;
    } catch (e) {
      app.error(errorText(e));
      return undefined;
    }
  }

  async function startInsert() {
    const paths = await pickFiles();
    if (paths.length) inserting = paths;
  }

  async function insert(files: NewMedia[]) {
    return (await run(() => api.add(null, files))) !== undefined;
  }

  async function replacePaths() {
    if (!replacing) return;
    const { from, to } = replacing;
    const n = await run(() => api.replacePaths(from, to));
    if (n === undefined) return;
    app.notify(n ? tx().pathsChanged(n) : tx().noPathMatches);
    if (n) replacing = null;
  }

  async function deleteUnused() {
    const what = tx().filesN(unused.length);
    await run(async () => {
      const edited = await api.remove(unused.map((m) => m.id));
      announceDeleted(what, edited);
      return edited;
    });
  }

  /** Nabídne společný začátek cest chybějících souborů jako text k nahrazení. */
  function startReplace() {
    const missing = (all ?? []).filter((m) => m.missing && m.linked_path).map((m) => m.linked_path!);
    let prefix = missing[0] ?? "";
    for (const p of missing) while (prefix && !p.startsWith(prefix)) prefix = prefix.slice(0, -1);
    prefix = prefix.replace(/[^\\/]*$/, "").replace(/[\\/]$/, "");
    replacing = { from: prefix, to: "" };
  }
</script>

{#if detail !== null}
  <MediaDetail
    id={detail}
    ids={list.map((m) => m.id)}
    people={app.people}
    onchanged={(e) => app.applyEdited(e)}
    onerror={(m) => app.error(m)}
    onselect={(id) => {
      app.go(id);
      onclose();
    }}
    onclose={() => (detail = null)}
  />
{:else if inserting}
  <InsertMedia paths={inserting} oninsert={insert} onclose={() => (inserting = null)} />
{:else if shrinking}
  <ShrinkDialog {app} onclose={() => (shrinking = false)} />
{:else if cropping}
  <CropOnlyDialog {app} onclose={() => (cropping = false)} />
{:else if placing}
  <MediaPlace {app} start={placing} onclose={() => (placing = null)} />
{:else}
  <Modal title={tx().managerTitle} {onclose} wide>
    <div class="toolbar">
      <!-- svelte-ignore a11y_autofocus -->
      <input type="search" bind:value={query} placeholder={tx().managerSearch} autofocus />
      {#if all?.length && !treeFile.readOnly}<button onclick={() => (shrinking = true)} title={shrinkTx().buttonTitle}>{shrinkTx().button}</button>{/if}
      {#if counts.cited && !treeFile.readOnly}<button onclick={() => (cropping = true)} title={cx().buttonTitle}>{cx().button}</button>{/if}
      <button onclick={startInsert}>{tx().insertFiles}</button>
    </div>
    {#if counts.missing && !treeFile.readOnly}
      <div class="lost">
        <span>{missingFolder ? placeTx().missingFrom(counts.missing, fileName(missingFolder)) : placeTx().missing(counts.missing)}</span>
        <button onclick={() => locateMissing(app)}>{placeTx().find}</button>
      </div>
    {/if}
    <div class="filters" role="tablist">
      {#each Object.keys(FILTERS) as key}
        {#if key === "all" || counts[key]}
          <button role="tab" class:on={filter === key} aria-selected={filter === key} onclick={() => (filter = key)}>
            {tx().filters[key]} <span class="muted">{counts[key]}</span>
          </button>
        {/if}
      {/each}
    </div>

    {#if filter === "missing" || filter === "linked"}
      <div class="tools">
        {#if replacing}
          <label>{tx().replaceFrom} <input bind:value={replacing.from} /></label>
          <label>{tx().replaceTo} <input bind:value={replacing.to} placeholder={tx().replaceExample} /></label>
          <button class="primary" onclick={replacePaths} disabled={!replacing.from}>{tx().replace}</button>
          <button onclick={() => (replacing = null)}>{t().common.cancel}</button>
        {:else}
          <button onclick={startReplace}>{tx().replaceAll}</button>
          {#if linkedOk.length}<button onclick={() => (placing = "in")}>{tx().embedLinked(linkedOk.length)}</button>{/if}
        {/if}
      </div>
    {:else if filter === "unused" && unused.length}
      <div class="tools"><button class="danger" onclick={deleteUnused}>{tx().deleteUnused(unused.length)}</button></div>
    {/if}

    {#if all === null}
      <p class="muted">{tx().loading}</p>
    {:else if !list.length}
      <p class="muted">{all.length ? tx().nothingMatches : tx().managerEmpty}</p>
    {:else}
      <table>
        <thead>
          <tr>
            <th></th>
            {#each MEDIA_COLUMNS as column (column)}
              <th aria-sort={sort.by !== column ? undefined : sort.desc ? "descending" : "ascending"}>
                <button class:on={sort.by === column} onclick={() => (sort = nextSort(sort, column))}>
                  {tx().managerColumns[column]}<span class="arrow" aria-hidden="true">{sort.by !== column ? "" : sort.desc ? "▼" : "▲"}</span>
                </button>
              </th>
            {/each}
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each list as m (m.id)}
            <tr onclick={() => (detail = m.id)} class:missing={m.missing}>
              <td class="thumb"><MediaThumb item={m} /></td>
              <td>
                <div>{m.title || tx().untitled}</div>
                {#if m.linked_path}<div class="muted small path" title={m.linked_path}>{m.linked_path}</div>{/if}
              </td>
              <td class="small">{m.year}</td>
              <td class="muted small">{kindLabel(m.kind)}</td>
              <td class="muted small size">{m.file_type.toUpperCase()} {sizeLabel(m.size)}</td>
              <td class="small">{usage(m)}</td>
              <td class="small">{m.missing ? tx().missingTag : m.embedded ? "" : tx().linkTag}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    {#snippet footer()}
      {#if all?.length}
        <span class="muted small">
          {embedded.length === all.length
            ? placeTx().inTree(embedded.length, sizeLabel(embedded.reduce((n, m) => n + (m.size ?? 0), 0)))
            : placeTx().mixed(embedded.length, all.length - embedded.length)}
          {#if !treeFile.readOnly}<button class="link" onclick={() => (placing = "places")}>{placeTx().change}</button>{/if}
        </span>
      {/if}
      <span style="flex: 1"></span>
      <button onclick={onclose}>{t().common.close}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .toolbar { display: flex; gap: 0.5rem; margin-bottom: 0.6rem; }
  .toolbar input { flex: 1; }
  .filters { display: flex; flex-wrap: wrap; gap: 0.3rem; margin-bottom: 0.6rem; }
  .filters button { font-size: 0.8rem; padding: 0.2rem 0.55rem; border-radius: 1rem; }
  .filters button.on { border-color: var(--accent); color: var(--accent); }
  .tools { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin-bottom: 0.6rem; }
  .tools label { display: flex; gap: 0.3rem; align-items: center; font-size: 0.85rem; }
  .tools input { width: 16rem; }
  table { width: 100%; border-collapse: collapse; }
  tr { border-bottom: 1px solid var(--border); }
  th { position: sticky; top: -1rem; z-index: 1; padding: 0.2rem 0.4rem; text-align: left; background: var(--panel); box-shadow: 1px 0 var(--panel), inset 0 -1px var(--border); }
  thead tr { border-bottom: none; }
  th button { padding: 0; border: none; background: none; color: var(--muted); font-size: 0.8rem; font-weight: 600; white-space: nowrap; }
  th button:hover, th button.on { color: var(--accent); }
  .arrow { display: inline-block; width: 1em; margin-left: 0.25em; font-size: 0.7em; }
  tbody tr { cursor: pointer; }
  tbody tr:hover { background: color-mix(in srgb, var(--accent) 6%, transparent); }
  tr.missing td:last-child { color: var(--danger); }
  td { padding: 0.3rem 0.4rem; vertical-align: middle; }
  td.size { white-space: nowrap; }
  td.thumb { width: 3.5rem; height: 2.6rem; padding: 0.2rem; }
  td.thumb :global(img), td.thumb :global(.icon) { border-radius: 0.2rem; height: 2.6rem; }
  .path { max-width: 22rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .muted { color: var(--muted); }
  .small { font-size: 0.8rem; }
  .danger { color: var(--danger); }
  .lost { display: flex; gap: 0.75rem; align-items: center; margin-bottom: 0.6rem; padding: 0.5rem 0.75rem; border-radius: var(--radius); background: var(--warn-bg); color: var(--warn-ink); }
  .lost span { flex: 1; overflow-wrap: anywhere; }
  .lost button { flex: none; color: var(--ink); }
  .link { padding: 0; border: none; background: none; color: var(--accent); }
</style>
