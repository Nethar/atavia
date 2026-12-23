<script lang="ts">
  // „Vybrat z rodokmenu“: zápis, který už je u jiného údaje (připojí se jako tentýž zápis),
  // nebo fotka z Fotek a souborů. Nahoře zápisy u příbuzných osoby (tentýž zápis o narození
  // vnuka uvádí i bydliště a povolání otce a děda), pod nimi ostatní od naposledy přidaných.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { eventLabel } from "$lib/labels";
  import { api, caption, imageUrl, isViewable, type MediaItem } from "$lib/features/media/api";
  import { hoverPreview } from "$lib/features/media/hoverPreview";
  import { errorText } from "$lib/util";
  import RecordThumb from "./RecordThumb.svelte";
  import { fold, realSource, type CitationEntry } from "./state.svelte";
  import { tx } from "./texts";

  let {
    person = null,
    records = true,
    onrecord,
    onphoto,
    onclose,
  }: {
    person?: number | null;
    /** Nabídnout i zápisy (jen u nového zápisu). */
    records?: boolean;
    onrecord: (entry: CitationEntry) => void;
    onphoto: (media: number) => void;
    onclose: () => void;
  } = $props();

  let entries = $state<CitationEntry[] | null>(null);
  let photos = $state<MediaItem[] | null>(null);
  let tab = $state<"records" | "photos">(untrack(() => (records ? "records" : "photos")));
  let error = $state("");
  let query = $state("");
  /** Víc fotek nebo zápisů najednou by se načítalo dlouho; hledáním (ve všech) se počet zmenší. */
  const LIMIT = 120;

  untrack(() => {
    const fail = (e: unknown) => (error = errorText(e));
    if (records)
      invoke<CitationEntry[]>("citation_entries", { person })
        .then((list) => {
          entries = list;
          if (!list.length) tab = "photos";
        })
        .catch(fail);
    // naposledy vložené první
    api.all().then((list) => (photos = list.filter(isViewable).sort((a, b) => b.id - a.id))).catch(fail);
  });

  const title = (e: CitationEntry) => [realSource(e.source)?.title, e.page.trim()].filter(Boolean).join(", ") || tx().noBook;
  const where = (e: CitationEntry) =>
    [e.event_kind ? eventLabel(e.event_kind) : tx().generalFact, e.people.map((p) => p.name).join(tx().and), e.date].filter(Boolean).join(" · ");
  const firstLine = (e: CitationEntry) => e.note.split("\n").find((l) => l.trim())?.trim() ?? "";

  const words = $derived(fold(query).split(/\s+/).filter(Boolean));
  const fits = (text: string) => words.every((w) => fold(text).includes(w));
  const shown = $derived((entries ?? []).filter((e) => fits([title(e), where(e), e.note, e.url].join(" "))));
  const near = $derived(shown.slice(0, LIMIT).filter((e) => e.distance !== null));
  const other = $derived(shown.slice(0, LIMIT).filter((e) => e.distance === null));
  const shownPhotos = $derived((photos ?? []).filter((m) => fits([m.title, m.year, m.comment].join(" "))));
</script>

{#snippet item(e: CitationEntry)}
  <li>
    <button type="button" class="entry" onclick={() => (onrecord(e), onclose())}>
      {#if e.images.length}<RecordThumb media={e.images[0]} frames={e.frames} width={9} height={3} />{/if}
      <span class="text">
        <span class="title">{title(e)}</span>
        <span class="where">{where(e)}</span>
        {#if firstLine(e)}<span class="quote">„{firstLine(e)}“</span>{/if}
      </span>
    </button>
  </li>
{/snippet}

<Modal title={tx().pickExisting} {onclose} wide>
  {#if records}
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={tab === "records"} class:on={tab === "records"} onclick={() => (tab = "records")}>{tx().tabRecords(entries?.length ?? 0)}</button>
      <button role="tab" aria-selected={tab === "photos"} class:on={tab === "photos"} onclick={() => (tab = "photos")}>{tx().tabPhotos(photos?.length ?? 0)}</button>
    </div>
  {/if}
  <!-- svelte-ignore a11y_autofocus -->
  <input type="search" class="search" bind:value={query} placeholder={tab === "records" ? tx().searchRecords : tx().searchPhotos} autofocus />
  {#if error}<p class="error">{error}</p>{/if}
  <div class="list">
    {#if tab === "records"}
      {#if near.length}
        <h3>{tx().useEntryNear}</h3>
        <ul>{#each near as e (e.citation)}{@render item(e)}{/each}</ul>
      {/if}
      {#if other.length}
        <h3>{near.length ? tx().useEntryOther : tx().useEntryRecent}</h3>
        <ul>{#each other as e (e.citation)}{@render item(e)}{/each}</ul>
      {/if}
      {#if shown.length > LIMIT}<p class="muted">{tx().moreItems(shown.length - LIMIT)}</p>{/if}
      {#if entries && !shown.length}<p class="muted">{entries.length ? tx().useEntryNothing : tx().useEntryEmpty}</p>{/if}
    {:else}
      <div class="photos">
        {#each shownPhotos.slice(0, LIMIT) as m (m.id)}
          <button type="button" class="photo" title={caption(m)} onclick={() => (onphoto(m.id), onclose())}>
            <img src={imageUrl(m.id)} alt="" loading="lazy" use:hoverPreview={imageUrl(m.id)} />
            <span>{caption(m)}</span>
          </button>
        {/each}
      </div>
      {#if photos && !shownPhotos.length}<p class="muted">{photos.length ? tx().useEntryNothing : tx().noPhotos}</p>{/if}
      {#if shownPhotos.length > LIMIT}<p class="muted">{tx().moreItems(shownPhotos.length - LIMIT)}</p>{/if}
    {/if}
  </div>
  {#if tab === "records" && shown.length}<p class="muted">{tx().useEntryHint}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
  {/snippet}
</Modal>

<style>
  .tabs { display: flex; gap: 0.3rem; margin-bottom: 0.6rem; }
  .tabs .on { background: var(--accent); color: var(--accent-fg, #fff); border-color: var(--accent); }
  .search { width: 100%; box-sizing: border-box; margin-bottom: 0.5rem; }
  .list { height: 52vh; overflow-y: auto; }
  h3 { font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 0.6rem 0 0.2rem; font-weight: 500; }
  ul { list-style: none; margin: 0; padding: 0; }
  .entry { display: flex; gap: 0.7rem; align-items: center; width: 100%; text-align: left; border: none; background: transparent; border-radius: 0.5rem; padding: 0.45rem 0.5rem; color: inherit; }
  .entry:hover, .photo:hover { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .text { display: flex; flex-direction: column; min-width: 0; }
  .title { font-weight: 600; }
  .where { font-size: 0.82rem; color: var(--muted); }
  .quote { font-size: 0.82rem; font-style: italic; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .photos { display: grid; grid-template-columns: repeat(auto-fill, minmax(9rem, 1fr)); gap: 0.5rem; }
  .photo { display: flex; flex-direction: column; gap: 0.25rem; border: none; background: transparent; color: inherit; padding: 0.3rem; min-width: 0; }
  .photo img { width: 100%; height: 6rem; object-fit: contain; background: var(--panel-2); border-radius: 0.3rem; }
  .photo span { font-size: 0.78rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .muted { color: var(--muted); font-size: 0.85rem; margin: 0.4rem 0 0; }
  .error { color: var(--danger); }
</style>
