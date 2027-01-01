<script lang="ts">
  import { tx } from "./texts";
  import { t } from "$lib/i18n";
  // Fotky, dokumenty a další soubory na kartě osoby: náhledy, řazení, vložení
  // (i přetažením souborů do okna), přiřazení už vložených a detail s úpravami.
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount } from "svelte";
  import { readOnlyNote, treeFile } from "$lib/readOnly.svelte";
  import type { Edited, PersonCard, PersonSummary } from "$lib/types";
  import AssignMedia from "./AssignMedia.svelte";
  import InsertMedia from "./InsertMedia.svelte";
  import MediaDetail from "./MediaDetail.svelte";
  import MediaThumb from "./MediaThumb.svelte";
  import { gx } from "./galleryTexts";
  import { droppedOriginals, type Dropped } from "./photosDrop";
  import {
    api,
    isAudio,
    isVideo,
    caption,
    errorText,
    kindPlural,
    pickFiles,
    prefs,
    savePrefs,
    SORT_ORDERS,
    sorted,
    type MediaItem,
    type NewMedia,
    type SortOrder,
  } from "./api";

  let {
    card,
    people,
    onchanged,
    onerror,
    onselect,
    ongallery,
  }: {
    card: PersonCard;
    people: PersonSummary[];
    onchanged: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
    onselect: (id: number) => void;
    /** Otevře okno Fotky a soubory s fotkami této osoby. */
    ongallery?: () => void;
  } = $props();

  let items = $state<MediaItem[]>([]);
  let version = $state(0);
  let sort = $state<SortOrder>(prefs().sort);
  let inserting = $state<Dropped | null>(null);
  /** Čeká se na originály z aplikace Fotky. */
  let fetching = $state(false);
  let assigning = $state(false);
  let detail = $state<number | null>(null);
  let dropping = $state(false);

  const person = $derived({ id: card.person.id, name: card.person.name || t().common.noName });

  // Karta se po každé úpravě načte znovu; s ní i seznam médií.
  $effect(() => {
    const id = card.person.id;
    void card;
    api.ofPerson(id).then(
      (list) => {
        if (id === card.person.id) {
          items = list;
          version++;
        }
      },
      (e) => onerror(errorText(e)),
    );
  });

  const groups = $derived(
    (["photo", "document", "file"] as const)
      .map((kind) => ({
        kind,
        items: sorted(
          items.filter((m) => (kind === "photo" ? m.kind === "photo" || m.kind === "portrait" : m.kind === kind)),
          sort,
        ),
      }))
      .filter((g) => g.items.length),
  );
  const order = $derived(groups.flatMap((g) => g.items.map((m) => m.id)));

  async function run<T>(action: () => Promise<Edited<T>>): Promise<boolean> {
    try {
      onchanged((await action()) as Edited<unknown>);
      return true;
    } catch (e) {
      onerror(errorText(e));
      return false;
    }
  }

  /** Rodokmen jen pro čtení: místo okna, které by nic neuložilo, vysvětlí proč. */
  function refused(): boolean {
    if (treeFile.readOnly) onerror(readOnlyNote());
    return treeFile.readOnly;
  }

  async function startInsert() {
    if (refused()) return;
    const paths = await pickFiles();
    if (paths.length) inserting = { paths, photos: false };
  }

  function insert(files: NewMedia[]) {
    return run(() => api.add(person.id, files));
  }

  /** Fotky z aplikace Fotky chvíli trvají; kdo mezitím přejde na jinou osobu, nevloží je k ní. */
  async function drop(paths: string[]) {
    const id = card.person.id;
    const files = await droppedOriginals(paths, (on) => (fetching = on));
    if (id === card.person.id && !inserting && detail === null) inserting = files;
  }

  /** Posun v osobním pořadí (jen při řazení „vlastní pořadí“). */
  function move(id: number, delta: number) {
    const ids = items.map((m) => m.id);
    const i = ids.indexOf(id);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= ids.length) return;
    [ids[i], ids[j]] = [ids[j], ids[i]];
    run(() => api.reorder(person.id, ids));
  }

  onMount(() => {
    // Soubory přetažené do okna se vloží k zobrazené osobě.
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const type = e.payload.type;
        // nad místem pro obrázek u pramene si soubor převezme pramen
        if (type !== "leave") {
          const ratio = window.devicePixelRatio || 1;
          const at = document.elementFromPoint(e.payload.position.x / ratio, e.payload.position.y / ratio);
          if (at?.closest("[data-drop-target]")) {
            dropping = false;
            return;
          }
        }
        if (type === "enter" || type === "over") dropping = true;
        else if (type === "leave") dropping = false;
        else if (type === "drop") {
          dropping = false;
          if (e.payload.paths.length && !inserting && !fetching && detail === null && !refused()) drop(e.payload.paths);
        }
      })
      .then((u) => (unlisten = u))
      .catch(() => {});
    return () => unlisten?.();
  });
</script>

<section class="media" class:dropping>
  <div class="head">
    <h2>{tx().personHeading}{items.length ? ` (${items.length})` : ""}</h2>
    <span class="spacer"></span>
    {#if items.length && ongallery}
      <button class="link" data-person-gallery onclick={ongallery} title={gx().openPerson}>{gx().gallery}</button>
    {/if}
    <button class="link" onclick={startInsert}>{tx().insertMore}</button>
    <button class="link" onclick={() => refused() || (assigning = true)} title={tx().fromTreeTitle}>{tx().fromTree}</button>
  </div>

  {#if fetching}
    <div class="drop" role="status">{tx().fetchingPhotos}</div>
  {:else if dropping}
    <div class="drop">{tx().dropHere(person.name)}</div>
  {/if}

  {#each groups as g, i (g.kind)}
    {#if groups.length > 1 || items.length > 1}
      <div class="label">
        <span>{kindPlural(g.kind)}</span>
        {#if i === 0 && items.length > 1}
          <select
            bind:value={sort}
            onchange={() => savePrefs({ sort })}
            aria-label={tx().sortLabel}
            title={tx().sortTitle}
          >
            {#each SORT_ORDERS as value}<option {value}>{tx().sorts[value]}</option>{/each}
          </select>
        {/if}
      </div>
    {/if}
    {#if g.kind === "file"}
      <ul class="files">
        {#each g.items as m (m.id)}
          <li>
            <button class="file" onclick={() => (detail = m.id)} class:missing={m.missing}>
              <span class="ext">{isAudio(m) ? "🔊 " : isVideo(m) ? "🎬 " : ""}{m.file_type.toUpperCase() || "?"}</span>
              <span>{caption(m)}</span>
              {#if m.missing}<span class="warn">{tx().missingShort}</span>{/if}
              {#if m.persons > 1}<span class="count" title={tx().personsWithFile}>👥 {m.persons}</span>{/if}
            </button>
            {#if sort === "own" && items.length > 1}
              <span class="order">
                <button onclick={() => move(m.id, -1)} title={tx().moveForward}>↑</button>
                <button onclick={() => move(m.id, 1)} title={tx().moveBack}>↓</button>
              </span>
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <div class="gallery">
        {#each g.items as m (m.id)}
          <div class="tile">
            <button class="thumb" onclick={() => (detail = m.id)} title={m.comment || caption(m)}>
              <span class="img"><MediaThumb item={m} {version} preview /></span>
              <span class="caption">{caption(m)}</span>
              {#if m.persons > 1}<span class="count" title={tx().personsWithPhoto}>👥 {m.persons}</span>{/if}
            </button>
            {#if sort === "own" && items.length > 1}
              <span class="order">
                <button onclick={() => move(m.id, -1)} title={tx().moveForward}>‹</button>
                <button onclick={() => move(m.id, 1)} title={tx().moveBack}>›</button>
              </span>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {:else}
    <p class="muted small">{tx().personEmpty}</p>
  {/each}
</section>

{#if inserting}
  <InsertMedia paths={inserting.paths} photos={inserting.photos} person={person.id} personName={person.name} oninsert={insert} onclose={() => (inserting = null)} />
{/if}

{#if assigning}
  <AssignMedia
    personName={person.name}
    exclude={items.map((m) => m.id)}
    onassign={(ids) => run(() => api.assign(ids, [person.id]))}
    onclose={() => (assigning = false)}
  />
{/if}

{#if detail !== null}
  <MediaDetail
    id={detail}
    ids={order}
    {person}
    {people}
    {onchanged}
    {onerror}
    {onselect}
    onclose={() => (detail = null)}
  />
{/if}

<style>
  .media { position: relative; }
  .media.dropping { outline: 2px dashed var(--accent); outline-offset: 0.4rem; border-radius: 0.3rem; }
  .head { display: flex; flex-wrap: wrap; align-items: center; gap: 0.25rem 0.75rem; margin-bottom: 0.5rem; }
  .head h2 { white-space: nowrap; }
  .head :global(button) { white-space: nowrap; }
  .head h2 { margin: 0; font-size: 0.95rem; font-weight: 600; }
  .spacer { flex: 1; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; }
  .label { display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; font-size: 0.8rem; color: var(--muted); margin: 0.6rem 0 0.3rem; }
  .label select { font-size: 0.8rem; padding: 0.1rem 0.3rem; }
  .drop { padding: 0.75rem; text-align: center; color: var(--accent); }
  .gallery { display: grid; grid-template-columns: repeat(auto-fill, minmax(8rem, 1fr)); gap: 0.6rem; }
  .tile { position: relative; }
  .thumb {
    width: 100%; display: flex; flex-direction: column; gap: 0.25rem; padding: 0.3rem; border-radius: 0.4rem;
    font-size: 0.8rem; text-align: left; cursor: zoom-in;
  }
  .img { display: block; aspect-ratio: 4 / 3; overflow: hidden; border-radius: 0.25rem; }
  .caption { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count {
    position: absolute; top: 0.5rem; right: 0.5rem; font-size: 0.7rem; padding: 0.05rem 0.35rem;
    border-radius: 1rem; background: rgb(0 0 0 / 0.6); color: #fff;
  }
  .order { position: absolute; top: 0.5rem; left: 0.5rem; display: none; gap: 0.2rem; }
  .tile:hover .order, li:hover .order { display: flex; }
  .order button { padding: 0 0.35rem; font-size: 0.8rem; }
  .files { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.3rem; }
  .files li { position: relative; display: flex; align-items: center; gap: 0.4rem; }
  .files li .order { position: static; }
  .file { flex: 1; display: flex; align-items: center; gap: 0.5rem; text-align: left; }
  .file .count { position: static; margin-left: auto; }
  .ext {
    font-size: 0.7rem; padding: 0.1rem 0.3rem; border-radius: 0.2rem; min-width: 2.2rem; text-align: center;
    background: color-mix(in srgb, var(--muted) 18%, transparent);
  }
  .file.missing { border-color: color-mix(in srgb, var(--danger) 33%, transparent); }
  .warn { color: var(--danger); font-size: 0.8rem; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
</style>
