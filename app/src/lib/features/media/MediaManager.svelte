<script lang="ts">
  import { announceDeleted } from "$lib/deleted.svelte";
  import { tx } from "./texts";
  import { locale, t } from "$lib/i18n";
  // Všechny fotky, dokumenty a soubory rodokmenu: galerie podle let nebo tabulka,
  // hledání (i podle osoby), filtry (nepoužité, chybějící soubory …), hromadná záměna části cest a uložení odkazovaných
  // souborů do rodokmenu.
  import { untrack } from "svelte";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import { displayName, eventLabel } from "$lib/labels";
  import Modal from "$lib/Modal.svelte";
  import { fold, searchWords } from "$lib/peopleList";
  import type { Edited } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { entryOf, findMedia, ofPerson, parseQuery, yearGroups, type Entry, type MediaPerson } from "./gallery";
  import { takeGalleryRequest } from "./galleryRequest";
  import { gx } from "./galleryTexts";
  import InsertMedia from "./InsertMedia.svelte";
  import MediaDetail from "./MediaDetail.svelte";
  import MediaGallery from "./MediaGallery.svelte";
  import Marked from "./Marked.svelte";
  import MediaPlace from "./MediaPlace.svelte";
  import MediaThumb from "./MediaThumb.svelte";
  import MediaWho from "./MediaWho.svelte";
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
    type MediaOwners,
    type NewMedia,
  } from "./api";
  import { MEDIA_COLUMNS, nextSort, parseSort, sortMedia } from "./mediaSort";

  let { app, onclose }: FeatureProps = $props();

  let all = $state<MediaItem[] | null>(null);
  /** Osoby a rok události podle média (co v seznamu není, nemá ani jedno). */
  let owners = $state.raw(new Map<number, MediaOwners>());
  let query = $state("");
  /** Jen soubory této osoby (okno otevřené z její karty). */
  let person = $state(takeGalleryRequest());
  let filter = $state("all");
  const SORT_KEY = "atavia.media.sort";
  let sort = $state(parseSort(localStorage.getItem(SORT_KEY)));
  $effect(() => localStorage.setItem(SORT_KEY, sort.desc ? `${sort.by} desc` : sort.by));
  const VIEW_KEY = "atavia.media.view";
  // odkaz Galerie na kartě osoby otevře vždy galerii a zapamatovanou volbu nemění
  let view = $state<"gallery" | "table">(untrack(() => person) === null && localStorage.getItem(VIEW_KEY) === "table" ? "table" : "gallery");
  function setView(v: "gallery" | "table") {
    view = v;
    localStorage.setItem(VIEW_KEY, v);
  }
  let more = $state<{ x: number; y: number } | null>(null);
  let detail = $state<number | null>(null);
  /** Naposledy otevřený soubor a kam byl seznam posunutý, aby se z detailu vrátil na stejné místo. */
  let last = $state<number | null>(null);
  let scrolled = 0;
  let scroller = $state<HTMLElement | null>(null);
  $effect(() => {
    if (!scroller) return;
    scroller.scrollTop = scrolled;
    // v detailu se dalo přejít šipkami dál, než kam je vidět
    const id = untrack(() => last);
    if (id !== null) scroller.querySelector(`[data-media="${id}"]`)?.scrollIntoView({ block: "nearest" });
  });
  // jiný výběr začíná odshora
  $effect(() => {
    void [query, filter, view, person];
    untrack(() => {
      if (scroller) scroller.scrollTop = 0;
    });
  });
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
      const [items, people] = await Promise.all([api.all(), api.persons()]);
      missingFolder = items.some((m) => m.missing) ? (await api.places()).missing_folder : null;
      owners = new Map(people.map((p) => [p.id, p]));
      all = items;
    } catch (e) {
      app.error(errorText(e));
    }
  }
  $effect(() => {
    void app.version;
    load();
  });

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

  const search = $derived(parseQuery(query));
  const words = $derived(searchWords(search.text));
  const people = $derived.by(() => {
    const used = new Set([...owners.values()].flatMap((o) => o.persons));
    const map = new Map<number, MediaPerson>();
    for (const p of app.people) {
      if (!used.has(p.id)) continue;
      map.set(p.id, { id: p.id, name: displayName({ ...p, name: "", portrait: null }), search: fold(`${p.given} ${p.surname} ${p.birth_surname}`) });
    }
    return map;
  });
  const entries = $derived(
    (all ?? []).map((m): Entry => {
      const o = owners.get(m.id);
      return entryOf(
        m,
        (o?.persons ?? []).flatMap((id) => people.get(id) ?? []),
        o?.event_year ?? null,
        (o?.events ?? []).map((e) => ({ ...e, label: `${eventLabel(e.kind)} ${gx().alsoEvent[e.kind] ?? ""}` })),
      );
    }),
  );
  const personName = $derived.by(() => {
    const p = person === null ? undefined : app.people.find((x) => x.id === person);
    return p ? displayName({ ...p, name: "", portrait: null }) : "";
  });
  const found = $derived(findMedia(person === null ? entries : ofPerson(entries, person), words, search.ranges));
  const chosen = $derived(found.filter((e) => FILTERS[filter](e.m)));
  const groups = $derived(view === "gallery" ? yearGroups(chosen, entries.length, locale()) : []);
  const rows = $derived.by(() => {
    if (view === "gallery") return [];
    const byId = new Map(chosen.map((e) => [e.m.id, e]));
    return sortMedia(chosen.map((e) => e.m), sort, locale(), kindLabel).map((m) => byId.get(m.id)!);
  });
  /** Pořadí, ve kterém se v detailu listuje šipkami: stejné jako na obrazovce. */
  const order = $derived((view === "gallery" ? groups.flatMap((g) => g.items) : rows).map((e) => e.m.id));
  /** Počty u tlačítek výběru jsou z nalezených, ostatní (chybějící, nepoužité) z celého rodokmenu. */
  const counts = $derived(
    Object.fromEntries(Object.entries(FILTERS).map(([k, f]) => [k, found.filter((e) => f(e.m)).length])),
  );
  const missing = $derived((all ?? []).filter(FILTERS.missing).length);
  const cited = $derived((all ?? []).some(FILTERS.cited));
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

  const moreItems = $derived<MenuItem[]>([
    { label: placeTx().change, action: () => (placing = "places") },
    { label: shrinkTx().button, note: shrinkTx().buttonTitle, separator: true, action: () => (shrinking = true) },
    ...(cited ? [{ label: cx().button, note: cx().buttonTitle, action: () => (cropping = true) }] : []),
  ]);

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
    ids={order}
    people={app.people}
    onchanged={(e) => app.applyEdited(e)}
    onerror={(m) => app.error(m)}
    onselect={(id) => {
      app.go(id);
      onclose();
    }}
    onclose={(id) => {
      last = id;
      detail = null;
    }}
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
  <Modal title={tx().managerTitle} {onclose} huge>
    <div class="window">
    <div class="toolbar">
      <!-- svelte-ignore a11y_autofocus -->
      <input type="search" bind:value={query} placeholder={gx().search} autofocus />
      <div class="seg" role="group" aria-label={gx().view}>
        <button class:on={view === "gallery"} aria-pressed={view === "gallery"} onclick={() => setView("gallery")}>{gx().gallery}</button>
        <button class:on={view === "table"} aria-pressed={view === "table"} onclick={() => setView("table")}>{gx().table}</button>
      </div>
      {#if all?.length && !treeFile.readOnly}
        <button
          aria-haspopup="menu"
          onclick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            more = { x: r.left, y: r.bottom + 4 };
          }}>⋯ {t().card.more}</button
        >
      {/if}
      <button class="primary" onclick={startInsert}>{tx().insertFiles}</button>
    </div>
    {#if missing && !treeFile.readOnly}
      <div class="lost">
        <span>{missingFolder ? placeTx().missingFrom(missing, fileName(missingFolder)) : placeTx().missing(missing)}</span>
        <button onclick={() => locateMissing(app)}>{placeTx().find}</button>
      </div>
    {/if}
    {#if person !== null}
      <div class="person">
        <span>{gx().onlyPerson} <strong>{personName || t().common.noName}</strong></span>
        <button onclick={() => (person = null)}>{gx().showAll}</button>
      </div>
    {/if}
    <div class="filters" role="tablist">
      {#each Object.keys(FILTERS) as key}
        {#if key === "all" || counts[key] || (key === filter && query.trim())}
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

    <div class="list" bind:this={scroller} onscroll={(e) => (scrolled = e.currentTarget.scrollTop)}>
    {#if all === null}
      <p class="muted">{tx().loading}</p>
    {:else if !chosen.length}
      <p class="muted">{all.length ? tx().nothingMatches : tx().managerEmpty}</p>
    {:else if view === "gallery"}
      <MediaGallery {groups} {words} {last} {scroller} onopen={(id) => (detail = id)} />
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
          {#each rows as e (e.m.id)}
            {@const m = e.m}
            <tr onclick={() => (detail = m.id)} class:missing={m.missing} class:last={last === m.id} data-media={m.id}>
              <td class="thumb"><MediaThumb item={m} /></td>
              <td>
                <div><Marked text={m.title || tx().untitled} {words} /></div>
                {#if m.linked_path}<div class="muted small path" title={m.linked_path}>{m.linked_path}</div>{/if}
              </td>
              <td class="small">{m.year}</td>
              <td class="muted small">{kindLabel(m.kind)}</td>
              <td class="muted small size">{m.file_type.toUpperCase()} {sizeLabel(m.size)}</td>
              <td class="small">
                <div>{usage(m)}</div>
                {#if e.persons.length}<div class="muted who"><MediaWho entry={e} {words} /></div>{/if}
              </td>
              <td class="small">{m.missing ? tx().missingTag : m.embedded ? "" : tx().linkTag}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    </div>
    </div>
    {#if more}<ContextMenu x={more.x} y={more.y} items={moreItems} onclose={() => (more = null)} />{/if}
    {#snippet footer()}
      {#if all?.length}
        <span class="muted small summary">
          {chosen.length < all.length
            ? gx().shown(chosen.length, all.length)
            : embedded.length === all.length
              ? placeTx().inTree(embedded.length, sizeLabel(embedded.reduce((n, m) => n + (m.size ?? 0), 0)))
              : placeTx().mixed(embedded.length, all.length - embedded.length)}
        </span>
      {/if}
      <span style="flex: 1"></span>
      <button onclick={onclose}>{t().common.close}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  /* stálá výška: okno při psaní do hledání neposkakuje a nahoře zůstane hledání i výběr */
  .window { display: flex; flex-direction: column; height: calc(90vh - 9.5rem); min-height: 15rem; }
  .window > :not(.list) { flex: none; }
  .list { flex: 1; min-height: 0; overflow-y: auto; }
  .seg { display: inline-flex; padding: 2px; gap: 2px; border-radius: calc(var(--radius) + 2px); background: var(--panel-2); border: 1px solid var(--border); }
  .seg button { border-color: transparent; background: transparent; padding: 0.25rem 0.7rem; }
  .seg button.on { background: var(--panel); border-color: var(--border-strong); color: var(--accent); font-weight: 600; box-shadow: var(--shadow-sm); }
  .toolbar { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-bottom: 0.6rem; }
  .toolbar input { flex: 1 1 14rem; }
  .person { display: flex; flex-wrap: wrap; gap: 0.3rem 0.75rem; align-items: center; margin-bottom: 0.6rem; }
  .person button { padding: 0; border: none; background: none; box-shadow: none; color: var(--accent); }
  .filters { display: flex; flex-wrap: wrap; gap: 0.3rem; margin-bottom: 0.6rem; }
  .filters button { font-size: 0.8rem; padding: 0.2rem 0.55rem; border-radius: 1rem; }
  .filters button.on { border-color: var(--accent); color: var(--accent); }
  .tools { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin-bottom: 0.6rem; }
  .tools label { display: flex; gap: 0.3rem; align-items: center; font-size: 0.85rem; }
  .tools input { width: 16rem; }
  table { width: 100%; border-collapse: collapse; }
  tr { border-bottom: 1px solid var(--border); }
  th { position: sticky; top: 0; z-index: 1; padding: 0.2rem 0.4rem; text-align: left; background: var(--panel); box-shadow: 1px 0 var(--panel), inset 0 -1px var(--border); }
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
  tbody tr { scroll-margin-top: 2.5rem; }
  .summary { align-self: center; }
  tr.last { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .who { max-width: 18rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .path { max-width: 22rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .muted { color: var(--muted); }
  .small { font-size: 0.8rem; }
  .danger { color: var(--danger); }
  .lost { display: flex; gap: 0.75rem; align-items: center; margin-bottom: 0.6rem; padding: 0.5rem 0.75rem; border-radius: var(--radius); background: var(--warn-bg); color: var(--warn-ink); }
  .lost span { flex: 1; overflow-wrap: anywhere; }
  .lost button { flex: none; color: var(--ink); }
</style>
