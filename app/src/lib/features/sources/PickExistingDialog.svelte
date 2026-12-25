<script lang="ts">
  // „Vybrat z rodokmenu“: zápis, který už je u jiného údaje (připojí se jako tentýž zápis),
  // nebo fotka z Fotek a souborů. Obojí je seskupené po lidech: nahoře osoba, u které zápis
  // vzniká (tentýž snímek bývá u jejího křtu i narození), pak příbuzní a ostatní (viz pickGroups.ts).
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { eventLabel, headYears } from "$lib/labels";
  import { api, caption, imageUrl, isViewable, type MediaItem } from "$lib/features/media/api";
  import { hoverPreview } from "$lib/features/media/hoverPreview";
  import ImageViewer from "$lib/features/media/ImageViewer.svelte";
  import type { ImageFrame } from "$lib/types";
  import { errorText } from "$lib/util";
  import RecordThumb from "./RecordThumb.svelte";
  import { firstItems, pickGroups, type PickGroup, type Pickable } from "./pickGroups";
  import { fold, personName, realSource, sourcesState, type CitationEntry, type PickContext } from "./state.svelte";
  import { tx } from "./texts";

  let {
    people = [],
    family = null,
    book = null,
    records = true,
    onrecord,
    onphoto,
    onclose,
  }: {
    /** Osoby, u kterých zápis vzniká. */
    people?: number[];
    /** Svazek, u kterého zápis vzniká (svatba, rozvod); osobami jsou pak oba partneři. */
    family?: number | null;
    /** Kniha už vybraná v zápisu. */
    book?: number | null;
    /** Nabídnout i zápisy (jen u nového zápisu). */
    records?: boolean;
    onrecord: (entry: CitationEntry) => void;
    onphoto: (media: number) => void;
    onclose: () => void;
  } = $props();

  type Use = CitationEntry["uses"][number];
  interface Item extends Pickable {
    key: number;
    title: string;
    page: string;
    uses: Use[];
    /** Kde se hledá. */
    text: string;
    entry?: CitationEntry;
  }

  let entries = $state.raw<CitationEntry[] | null>(null);
  let photos = $state.raw<MediaItem[] | null>(null);
  let context = $state.raw<PickContext | null>(null);
  let tab = $state<"records" | "photos">(untrack(() => (records ? "records" : "photos")));
  let error = $state("");
  let query = $state("");
  /** Víc náhledů najednou by se načítalo dlouho; další přidá tlačítko. */
  const STEP = 120;
  let limit = $state(STEP);
  /** Jen celé stránky: které fotky jsou výřezy, se zjistí až při zaškrtnutí. */
  let wholeOnly = $state(false);
  let clippings = $state.raw<Set<number> | null>(null);
  let viewing = $state<{ id: number; ids: number[]; frames: ImageFrame[] } | null>(null);

  const fail = (e: unknown) => (error = errorText(e));
  untrack(() => {
    const person = people[0] ?? null;
    invoke<CitationEntry[]>("citation_entries", { person })
      .then((list) => {
        entries = list;
        if (!list.length) tab = "photos";
      })
      .catch(fail);
    invoke<PickContext>("pick_context", { people: $state.snapshot(people), family }).then((c) => (context = c)).catch(fail);
    // naposledy vložené první
    api.all().then((list) => (photos = list.filter(isViewable).sort((a, b) => b.id - a.id))).catch(fail);
  });

  const firstLine = (e: CitationEntry) => e.note.split("\n").find((l) => l.trim())?.trim() ?? "";
  const kindOf = (u: Use) => (u.event_kind ? eventLabel(u.event_kind) : tx().generalFact);
  const unique = <T,>(list: T[]) => [...new Set(list)];
  /** Jméno se hledá v celém seznamu osob, u stovek fotek proto jen jednou. */
  const names = new Map<number, string>();
  function nameOf(id: number): string {
    let name = names.get(id);
    if (name === undefined) names.set(id, (name = personName(id)));
    return name;
  }
  /** Text k hledání; druhy událostí a jména se berou i z údajů, které na řádku nejsou vidět. */
  const searchText = (parts: string[], who: number[], uses: Use[]) =>
    fold([...parts, ...who.map(nameOf), ...uses.flatMap((u) => [kindOf(u), u.date])].join(" "));

  const recordItems = $derived(
    (entries ?? []).map((e): Item => {
      const who = e.people.map((p) => p.id);
      const title = realSource(e.source)?.title || tx().noBook;
      return { key: e.citation, people: who, sources: [e.source], title, page: e.page.trim(), uses: e.uses, entry: e, text: searchText([title, e.page, e.note, e.url], who, e.uses) };
    }),
  );

  const photoItems = $derived.by(() => {
    if (!photos || !entries || !context) return [];
    const cited = new Map<number, CitationEntry[]>();
    for (const e of entries)
      for (const id of e.images) {
        const list = cited.get(id);
        if (list) list.push(e);
        else cited.set(id, [e]);
      }
    const owners = new Map<number, number[]>();
    for (const [id, person] of context.owners) {
      const list = owners.get(id);
      if (list) list.push(person);
      else owners.set(id, [person]);
    }
    // naposledy vložené první, ať jsou snímkem zápisu, nebo fotkou z karty osoby
    return photos.map((m): Item => {
      const from = cited.get(m.id) ?? [];
      const uses = from.flatMap((e) => e.uses);
      const who = unique([...from.flatMap((e) => e.people.map((p) => p.id)), ...(owners.get(m.id) ?? [])]);
      // u snímku zápisu řekne kniha a strana víc než název souboru
      const known = from.find((e) => realSource(e.source));
      const title = (known && realSource(known.source)?.title) || caption(m);
      const page = (known ?? from[0])?.page.trim() ?? "";
      return { key: m.id, people: who, sources: from.map((e) => e.source), title, page, uses, text: searchText([title, m.title, m.year, m.comment, ...from.map((e) => e.page)], who, uses) };
    });
  });

  $effect(() => {
    if (wholeOnly && !clippings && photos)
      invoke<number[]>("clipping_images", { media: photos.map((m) => m.id) })
        .then((ids) => (clippings = new Set(ids)))
        .catch(fail);
  });

  const loaded = $derived(!!entries && !!context && (tab === "records" || !!photos));
  const current = $derived(context?.current ?? []);
  /** Příbuzenství do nadpisu; u svatby i čí: „Jan: otec“. */
  const relation = $derived(
    new Map((context?.near ?? []).map((k) => [k.id, k.name && k.of !== null ? `${sourcesState.people.find((p) => p.id === k.of)?.given || nameOf(k.of)}: ${k.name}` : k.name])),
  );
  const words = $derived(fold(query).split(/\s+/).filter(Boolean));
  const fitting = $derived(
    (tab === "records" ? recordItems : photoItems).filter(
      (i) => words.every((w) => i.text.includes(w)) && !(tab === "photos" && wholeOnly && clippings?.has(i.key)),
    ),
  );
  const groups = $derived(loaded ? firstItems(pickGroups(fitting, { current, near: (context?.near ?? []).map((k) => k.id), book }), limit) : []);

  function years(id: number): string {
    const p = sourcesState.people.find((x) => x.id === id);
    return p ? headYears(p) : "";
  }

  /** Čí je to a u jaké události: v kapitole osoby její údaj, jména jen když patří i někomu dalšímu. */
  function where(i: Item, g: PickGroup<Item>): string {
    const own = i.uses.filter((u) => g.person !== null && u.people.includes(g.person));
    const uses = own.length ? own : i.uses;
    const kinds = unique(uses.map(kindOf)).slice(0, 3).join(", ");
    const who = i.people.length === 1 && i.people[0] === g.person ? [] : i.people.map(nameOf).filter(Boolean);
    const whose = who.length > 3 ? `${who.slice(0, 3).join(", ")} …` : who.join(who.length === 2 ? tx().and : ", ");
    return [kinds, uses.find((u) => u.date)?.date, whose].filter(Boolean).join(" · ");
  }

  const zoomPhoto = (id: number) => (viewing = { id, ids: groups.flatMap((g) => g.items.map((i) => i.key)), frames: [] });
  const zoomRecord = (e: CitationEntry) => (viewing = { id: e.images[0], ids: e.images, frames: e.frames });
</script>

{#snippet lens(onclick: () => void)}
  <button type="button" class="lens" title={tx().zoomPhoto} aria-label={tx().zoomPhoto} {onclick}>
    <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><circle cx="6.8" cy="6.8" r="4.3" /><path d="M10.1 10.1 14 14M6.8 5v3.6M5 6.8h3.6" /></svg>
  </button>
{/snippet}

{#snippet record(i: Item, e: CitationEntry, g: PickGroup<Item>)}
  <li class="row">
    <button type="button" class="entry" onclick={() => (onrecord(e), onclose())}>
      {#if e.images.length}<RecordThumb media={e.images[0]} frames={e.frames} width={9} height={3} />{/if}
      <span class="text">
        <span class="title">{[i.title, i.page].filter(Boolean).join(", ")}</span>
        <span class="where">{where(i, g)}</span>
        {#if firstLine(e)}<span class="quote">„{firstLine(e)}“</span>{/if}
      </span>
    </button>
    {#if e.images.length}{@render lens(() => zoomRecord(e))}{/if}
  </li>
{/snippet}

{#snippet photo(i: Item, g: PickGroup<Item>)}
  <div class="cell">
    <button type="button" class="photo" title={[i.title, i.page].filter(Boolean).join(", ")} onclick={() => (onphoto(i.key), onclose())}>
      <img src={imageUrl(i.key)} alt="" loading="lazy" use:hoverPreview={imageUrl(i.key)} />
      <span class="name">{i.title}</span>
      {#if i.page}<span class="page">{i.page}</span>{/if}
      <span class="where">{where(i, g)}</span>
    </button>
    {@render lens(() => zoomPhoto(i.key))}
  </div>
{/snippet}

<Modal title={tx().pickExisting} {onclose} wide>
  {#if records}
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={tab === "records"} class:on={tab === "records"} onclick={() => (tab = "records")}>{tx().tabRecords(entries?.length ?? 0)}</button>
      <button role="tab" aria-selected={tab === "photos"} class:on={tab === "photos"} onclick={() => (tab = "photos")}>{tx().tabPhotos(photos?.length ?? 0)}</button>
    </div>
  {/if}
  <div class="find">
    <!-- svelte-ignore a11y_autofocus -->
    <input type="search" class="search" bind:value={query} placeholder={tab === "records" ? tx().searchRecords : tx().searchPhotos} autofocus />
    {#if tab === "photos"}<label title={tx().wholePagesHint}><input type="checkbox" bind:checked={wholeOnly} /> {tx().wholePages}</label>{/if}
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="list" class:tiles={tab === "photos"}>
    {#each groups as g (`${g.kind}${g.person}`)}
      <section class:whole={g.kind !== "person" || current.includes(g.person ?? 0)}>
        {#if g.kind === "person" && g.person !== null}
          <h3 class:current={current.includes(g.person)}>
            {nameOf(g.person)}
            <small>{[years(g.person), current.includes(g.person) ? "" : relation.get(g.person)].filter(Boolean).join(" · ")}</small>
          </h3>
        {:else}
          <h3>{g.kind === "book" ? tx().pickFromBook : g.kind === "nobody" ? tx().pickNobody : tx().useEntryRecent}</h3>
        {/if}
        {#if tab === "records"}
          <ul>{#each g.items as i (i.key)}{#if i.entry}{@render record(i, i.entry, g)}{/if}{/each}</ul>
        {:else}
          <div class="photos">{#each g.items as i (i.key)}{@render photo(i, g)}{/each}</div>
        {/if}
      </section>
    {/each}
    {#if fitting.length > limit}<p class="more"><button type="button" onclick={() => (limit += STEP)}>{tx().moreItems(fitting.length - limit)}</button></p>{/if}
    {#if loaded && !fitting.length}
      <p class="muted">{(tab === "records" ? recordItems : photoItems).length ? tx().useEntryNothing : tab === "records" ? tx().useEntryEmpty : tx().noPhotos}</p>
    {/if}
  </div>
  {#if tab === "records" && fitting.length}<p class="muted">{tx().useEntryHint}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
  {/snippet}
</Modal>

{#if viewing}
  <ImageViewer id={viewing.id} ids={viewing.ids} frames={viewing.frames} onerror={(m) => (error = m)} onclose={() => (viewing = null)} />
{/if}

<style>
  .tabs { display: flex; gap: 0.3rem; margin-bottom: 0.6rem; }
  .tabs .on { background: var(--accent); color: var(--accent-fg, #fff); border-color: var(--accent); }
  .find { display: flex; align-items: center; gap: 0.8rem; margin-bottom: 0.5rem; }
  .find label { display: flex; align-items: center; gap: 0.35rem; white-space: nowrap; font-size: 0.88rem; }
  .search { flex: 1; min-width: 0; box-sizing: border-box; }
  .list { height: 56vh; overflow-y: auto; }
  section { margin-bottom: 1rem; }
  /* lidé s jednou dvěma fotkami vedle sebe, aby se nemuselo daleko posouvat */
  .tiles { display: flex; flex-wrap: wrap; align-content: flex-start; gap: 0 1rem; }
  .tiles section { max-width: 100%; }
  .tiles .whole, .tiles > p { flex: 0 0 100%; }
  .tiles section:not(.whole) small { display: block; margin-left: 0; }
  h3 { font-size: 0.95rem; font-weight: 600; margin: 0 0 0.35rem; padding: 0.25rem 0.5rem; border-bottom: 1px solid var(--border); }
  h3 small { font-size: 0.8rem; font-weight: 400; color: var(--muted); margin-left: 0.3rem; }
  h3.current { background: color-mix(in srgb, var(--accent) 14%, transparent); border-bottom-color: var(--accent); border-radius: 0.3rem 0.3rem 0 0; }
  ul { list-style: none; margin: 0; padding: 0; }
  .row { display: flex; align-items: center; gap: 0.3rem; }
  .entry { display: flex; gap: 0.7rem; align-items: center; flex: 1; min-width: 0; text-align: left; border: none; background: transparent; border-radius: 0.5rem; padding: 0.45rem 0.5rem; color: inherit; }
  .entry:hover, .photo:hover { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .text { display: flex; flex-direction: column; min-width: 0; }
  .title { font-weight: 600; }
  .where { font-size: 0.82rem; color: var(--muted); }
  .quote { font-size: 0.82rem; font-style: italic; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .photos { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .cell { position: relative; width: 11.5rem; }
  .photo { display: flex; flex-direction: column; align-items: stretch; justify-content: flex-start; gap: 0.1rem; width: 100%; height: 100%; text-align: left; border: none; background: transparent; color: inherit; padding: 0.3rem; min-width: 0; font-weight: 400; }
  .photo img { width: 100%; height: 7rem; object-fit: contain; background: var(--panel-2); border-radius: 0.3rem; margin-bottom: 0.2rem; }
  .photo .name { font-size: 0.82rem; font-weight: 600; line-height: 1.25; overflow: hidden; overflow-wrap: anywhere; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  .photo .page { font-size: 0.82rem; }
  .photo .where { font-size: 0.78rem; }
  .lens { display: flex; align-items: center; justify-content: center; flex: none; width: 1.8rem; height: 1.8rem; padding: 0; border-radius: 0.35rem; }
  .cell .lens { position: absolute; top: 0.5rem; right: 0.5rem; background: var(--panel); }
  .more { text-align: center; margin: 0 0 0.6rem; }
  .muted { color: var(--muted); font-size: 0.85rem; margin: 0.4rem 0 0; }
  .error { color: var(--danger); }
</style>
