<script lang="ts">
  // „Použít zápis, který už máte“: zápisy z matrik (pramen, strana, výřezy, přepis), které
  // už jsou v rodokmenu u jiných událostí. Nahoře zápisy u příbuzných osoby (tentýž zápis
  // o narození vnuka uvádí i bydliště a zaměstnání otce a děda), pod nimi ostatní od
  // naposledy přidaných. Hledá se podle osoby, pramene, strany, data i textu přepisu.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { eventLabel } from "$lib/labels";
  import { imageUrl } from "$lib/features/media/api";
  import { hoverPreview } from "$lib/features/media/hoverPreview";
  import { errorText } from "$lib/util";
  import { fold, sourceById, type CitationEntry } from "./state.svelte";
  import { tx } from "./texts";

  let {
    person = null,
    onpick,
    onclose,
  }: {
    person?: number | null;
    onpick: (entry: CitationEntry) => void;
    onclose: () => void;
  } = $props();

  let entries: CitationEntry[] | null = $state(null);
  let error = $state("");
  let query = $state("");
  let chosen: CitationEntry | null = $state(null);

  untrack(() =>
    invoke<CitationEntry[]>("citation_entries", { person })
      .then((list) => {
        entries = list;
        chosen = list[0] ?? null;
      })
      .catch((e) => (error = errorText(e))),
  );

  function title(e: CitationEntry): string {
    return [sourceById(e.source)?.title, e.page.trim()].filter(Boolean).join(", ");
  }

  function where(e: CitationEntry): string {
    return [
      e.event_kind ? eventLabel(e.event_kind) : tx().personGeneral,
      e.people.map((p) => p.name).join(tx().and),
      e.date,
      e.images.length ? tx().imagesCount(e.images.length) : "",
    ]
      .filter(Boolean)
      .join(" · ");
  }

  const firstLine = (e: CitationEntry) => e.note.split("\n").find((l) => l.trim())?.trim() ?? "";

  const shown = $derived.by(() => {
    const words = fold(query).split(/\s+/).filter(Boolean);
    if (!entries) return [];
    if (!words.length) return entries;
    return entries.filter((e) => {
      const text = fold([title(e), where(e), e.note, e.url].join(" "));
      return words.every((w) => text.includes(w));
    });
  });
  const near = $derived(shown.filter((e) => e.distance !== null));
  const other = $derived(shown.filter((e) => e.distance === null));

  function use(e: CitationEntry | null) {
    if (!e) return;
    onpick(e);
    onclose();
  }
</script>

{#snippet item(e: CitationEntry)}
  <li>
    <button type="button" class="entry" class:on={chosen === e} aria-pressed={chosen === e} onclick={() => (chosen = e)} ondblclick={() => use(e)}>
      {#if e.images.length}
        <span class="thumbs">
          {#each e.images.slice(0, 3) as m (m)}<img src={imageUrl(m)} alt="" use:hoverPreview={imageUrl(m)} />{/each}
        </span>
      {/if}
      <span class="text">
        <span class="title">{title(e)}</span>
        <span class="where">{where(e)}</span>
        {#if firstLine(e)}<span class="quote">„{firstLine(e)}“</span>{/if}
      </span>
    </button>
  </li>
{/snippet}

<Modal title={tx().useEntryTitle} {onclose} wide>
  <!-- svelte-ignore a11y_autofocus -->
  <input type="search" class="search" bind:value={query} placeholder={tx().useEntrySearch} autofocus />
  {#if error}
    <p class="error">{error}</p>
  {:else if entries === null}
    <p class="muted">…</p>
  {:else if !shown.length}
    <p class="muted">{entries.length ? tx().useEntryNothing : tx().useEntryEmpty}</p>
  {:else}
    <div class="list">
      {#if near.length}
        <h3>{tx().useEntryNear}</h3>
        <ul>{#each near as e, i (i)}{@render item(e)}{/each}</ul>
      {/if}
      {#if other.length}
        <h3>{near.length ? tx().useEntryOther : tx().useEntryRecent}</h3>
        <ul>{#each other as e, i (i)}{@render item(e)}{/each}</ul>
      {/if}
    </div>
    <p class="muted">{tx().useEntryHint}</p>
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
    <button class="primary" disabled={!chosen || !shown.includes(chosen)} onclick={() => use(chosen)}>{tx().useEntryUse}</button>
  {/snippet}
</Modal>

<style>
  .search { width: 100%; box-sizing: border-box; margin-bottom: 0.5rem; }
  .list { max-height: 60vh; overflow-y: auto; min-width: min(40rem, 80vw); }
  h3 { font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 0.6rem 0 0.2rem; font-weight: 500; }
  ul { list-style: none; margin: 0; padding: 0; }
  .entry { display: flex; gap: 0.7rem; align-items: center; width: 100%; text-align: left; border: 1px solid transparent; background: transparent; border-radius: 0.5rem; padding: 0.45rem 0.5rem; color: inherit; }
  .entry:hover { background: var(--hover, #8881); }
  .entry.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .thumbs { display: flex; gap: 0.25rem; flex: none; }
  .thumbs img { width: 4.2rem; height: 2.8rem; object-fit: cover; border-radius: 0.25rem; border: 1px solid var(--border); }
  .text { display: flex; flex-direction: column; min-width: 0; }
  .title { font-weight: 600; }
  .where { font-size: 0.82rem; color: var(--muted); }
  .quote { font-size: 0.82rem; font-style: italic; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .muted { color: var(--muted); font-size: 0.85rem; margin: 0.4rem 0 0; }
  .error { color: var(--danger); }
</style>
