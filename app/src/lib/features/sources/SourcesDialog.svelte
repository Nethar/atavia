<script lang="ts">
  // Prameny: vlevo knihy a dokumenty s hledáním (i podle osoby) a zápisy, u kterých kniha ještě
  // chybí, vpravo zápisy z vybraného pramene. Klepnutí na zápis otevře stejné okno jako na kartě.
  import { invoke } from "@tauri-apps/api/core";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import { tick } from "svelte";
  import { locale, t } from "$lib/i18n";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import Modal from "$lib/Modal.svelte";
  import { eventLabel } from "$lib/labels";
  import type { Citation, Edited } from "$lib/types";
  import { announceDeleted } from "$lib/deleted.svelte";
  import ConfirmButton from "../groups/ConfirmButton.svelte";
  import type { FeatureProps } from "../types";
  import { BookCheck } from "./knownBook.svelte";
  import KnownBookAsk from "./KnownBookAsk.svelte";
  import SourceForm from "./SourceForm.svelte";
  import RecordThumb from "./RecordThumb.svelte";
  import {
    emptyRecord,
    emptySource,
    fold,
    isEmptyScope,
    openRecord,
    realSource,
    reloadSources,
    scopeText,
    safeUrl,
    sourceData,
    SCOPE_KINDS,
    sourceLabel,
    sourcesState,
    type CitationEntry,
    type SourceData,
    type SourceInfo,
    type SearchUse,
    type SourceUse,
  } from "./state.svelte";
  import { tx as searchTx } from "../search-log/texts";
  import { anythingFilled, fallbackTitle } from "./titleSync";
  import { SOURCE_SORTS, archivesOf, followArchive, isFiltered, noFilter, passes, sortSources, type SourceSort } from "./sourceFilter";
  import { tx } from "./texts";
  import RegistryDialog from "./RegistryDialog.svelte";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  let query = $state("");
  /** Kolik osob má poznámku Matriky z Ancestry 1 (nabídka převodu). */
  let registryNotes = $state(0);
  let converting = $state(false);
  $effect(() => {
    void app.version;
    invoke<number>("registry_note_count").then((n) => (registryNotes = n)).catch(() => {});
  });
  let selectedId: number | null = $state(null);
  /** Rozpracovaný formulář: nový pramen (id null) nebo úprava vybraného. */
  let form: { id: number | null; data: SourceData } | null = $state(null);
  let mergeInto: number | null = $state(null);
  /** Prameny, které jsou nejspíš tatáž kniha jako vybraný. */
  let twins = $state.raw<number[]>([]);
  const check = new BookCheck();
  let uses: SourceUse[] = $state([]);
  /** Osoby, kvůli kterým se kniha procházela („Kde už jsem hledal“). */
  let searches = $state.raw<SearchUse[]>([]);
  let error = $state("");
  /** Po přejmenování archivu u jedné knihy: nabídka přejmenovat ho i u ostatních. */
  let offer = $state<{ from: string; to: string; books: number } | null>(null);

  const selected = $derived(sourcesState.list.find((s) => s.id === selectedId) ?? null);

  const books = $derived(sourcesState.list.filter((s) => !s.unsorted));
  /** Zápisy bez knihy: ukážou se, jen když nějaké jsou. */
  const loose = $derived(sourcesState.list.find((s) => s.unsorted && s.citations > 0));

  /** Osoby a texty zápisů u jednotlivých pramenů, aby šlo hledat i podle nich. */
  let texts = $state.raw(new Map<number, string>());
  let filter = $state(noFilter());
  /** Řazení si okno pamatuje na tomto počítači. */
  const SORT_KEY = "atavia.sources.sort";
  const saved = localStorage.getItem(SORT_KEY) as SourceSort | null;
  let sort = $state<SourceSort>(saved && SOURCE_SORTS.includes(saved) ? saved : "title");
  $effect(() => localStorage.setItem(SORT_KEY, sort));
  const archives = $derived(archivesOf(books, locale()));
  /** Archiv, který se právě přejmenovává úpravou pramene. */
  let renamed: { from: string; to: string } | null = null;
  $effect(() => {
    const next = followArchive(filter.archive, archives, renamed);
    if (next !== filter.archive) filter.archive = next;
  });
  /** Právě přidaný nebo upravený pramen zůstane v seznamu, dokud se nezmění filtr nebo hledání. */
  let kept = $state<{ id: number; view: string } | null>(null);
  const view = $derived(JSON.stringify([filter, query]));
  async function keep(id: number) {
    await tick();
    renamed = null;
    kept = { id, view };
  }
  /** Zápisy chodí od naposledy přidaných, první výskyt pramene je tedy jeho poslední použití. */
  const recent = $derived(new Map([...texts.keys()].map((id, i) => [id, i])));

  function toggleKind(k: string) {
    filter.kinds = filter.kinds.includes(k) ? filter.kinds.filter((x) => x !== k) : [...filter.kinds, k];
  }
  function setYear(value: string) {
    filter.year = /^\d{4}$/.test(value.trim()) ? Number(value) : null;
  }
  let yearText = $state("");
  function clearFilter() {
    filter = noFilter();
    yearText = "";
    query = "";
  }
  $effect(() => {
    void app.version;
    invoke<CitationEntry[]>("citation_entries", { person: null })
      .then((list) => {
        const map = new Map<number, string>();
        for (const e of list) map.set(e.source, `${map.get(e.source) ?? ""} ${fold([...e.people.map((p) => p.name), e.page, e.note].join(" "))}`);
        texts = map;
      })
      .catch(() => {});
  });

  const shown = $derived.by(() => {
    const words = fold(query).split(/\s+/).filter(Boolean);
    const list = books.filter((s) => {
      if (kept?.id === s.id && kept.view === view) return true;
      if (!passes(s, filter)) return false;
      const text = `${fold([s.title, s.author, s.repository, s.call_number, s.note, ...s.scope.places].join(" "))} ${texts.get(s.id) ?? ""}`;
      return words.every((w) => text.includes(w));
    });
    return sortSources(list, sort, locale(), recent);
  });

  $effect(() => {
    const id = selectedId;
    void app.version;
    uses = [];
    searches = [];
    if (id !== null) invoke<SearchUse[]>("source_searches", { id }).then((s) => (searches = selectedId === id ? s : searches)).catch(() => {});
    if (id !== null) invoke<SourceUse[]>("source_uses", { id }).then((u) => (uses = u)).catch(() => {});
  });

  /** Zápisy pramene: sdílený zápis u více údajů je jedna položka se seznamem údajů. */
  const records = $derived.by(() => {
    const groups = new Map<string, SourceUse[]>();
    for (const u of uses) {
      const key = u.share !== null ? `s${u.share}` : `c${u.citation}`;
      const g = groups.get(key);
      if (g) g.push(u);
      else groups.set(key, [u]);
    }
    return [...groups.values()];
  });

  /** Údaje zápisu po osobách: „Jindřich Dvořák narození, křest“. */
  function byPerson(rec: SourceUse[]) {
    const out: { people: SourceUse["people"]; facts: string[] }[] = [];
    for (const u of rec) {
      const fact = u.event_kind ? eventLabel(u.event_kind).toLocaleLowerCase() : tx().generalFact;
      const same = out.find((x) => x.people.map((p) => p.id).join() === u.people.map((p) => p.id).join());
      if (same) same.facts.push(fact);
      else out.push({ people: u.people, facts: [fact] });
    }
    return out;
  }

  /** Tatáž fotka u jiného zápisu: na jedné straně matriky jsou zápisy víc osob. */
  const samePhoto = (rec: SourceUse[]) => !!rec[0].images.length && records.some((x) => x !== rec && x[0].images[0] === rec[0].images[0]);

  function openUse(rec: SourceUse[]) {
    const u = rec[0];
    const main = rec.find((x) => ["birth", "baptism", "marriage", "death", "burial"].includes(x.event_kind ?? "")) ?? u;
    const record: Citation = { id: u.citation, source: selectedId ?? 0, page: u.page, url: u.url, note: u.note, images: [...u.images], frames: [...u.frames], share: u.share };
    openRecord({ record, isNew: false, people: main.people.map((p) => p.id) });
  }

  let menu = $state<{ x: number; y: number } | null>(null);
  let merging = $state(false);
  function menuItems(s: SourceInfo): MenuItem[] {
    return [
      { label: tx().merge, action: () => startMerge(s), disabled: books.length < 2 },
      { label: tx().deleteSource, action: () => remove(s), separator: true },
    ];
  }

  /** `deleted`: co se mazáním ztratí (ukáže se v oznámení s tlačítkem Zpět). */
  async function run<T>(cmd: string, args: Record<string, unknown>, deleted?: string): Promise<T | undefined> {
    error = "";
    try {
      const edited = await trackSave(
        () => ({ title: tx().title, lines: form?.data.title ? [form.data.title] : [] }),
        () => invoke<Edited<T>>(cmd, args),
      );
      app.applyEdited(edited);
      if (deleted) announceDeleted(deleted, edited);
      await reloadSources();
      return edited.value;
    } catch (e) {
      error = errorText(e);
      return undefined;
    }
  }

  /** Úprava pramene se uloží sama, když uživatel formulář opustí (Hotovo, jiný pramen,
   *  zavření okna). Nový pramen se zakládá tlačítkem Přidat. Vrací false při chybě. */
  async function save(): Promise<boolean> {
    if (!form) return true;
    const data = $state.snapshot(form.data) as SourceData;
    // bez názvu ho Atavia složí z rozsahu nebo signatury
    if (anythingFilled(data)) data.title = fallbackTitle(data, tx().kindShort, tx().registerWord, tx().volumeOf, tx().signShort, tx().untitled);
    if (form.id !== null) {
      const old = sourcesState.list.find((s) => s.id === form!.id);
      if (old && JSON.stringify(sourceData(old)) === JSON.stringify({ ...sourceData(old), ...data })) {
        form = null;
        return true;
      }
      if (!anythingFilled(data)) {
        error = tx().titleRequired;
        return false;
      }
    }
    if (form.id === null) {
      const known = await check.settle(data, null);
      if (known === "cancel" || !form) return false;
      if (known !== "new") {
        selectedId = known;
        form = null;
        await keep(known);
        return true;
      }
      const id = await run<number>("source_create", { data });
      if (id !== undefined) {
        selectedId = id;
        form = null;
        await keep(id);
      }
    } else {
      const id = form.id;
      const change = { from: sourcesState.list.find((s) => s.id === id)?.repository.trim() ?? "", to: data.repository.trim() };
      renamed = change;
      await run("source_update", { id, data });
      if (!error) {
        form = null;
        const same = books.filter((s) => s.repository.trim() === change.from).length;
        offer = change.from && change.to && change.from !== change.to && same ? { ...change, books: same } : null;
      }
      await keep(id);
    }
    return !error;
  }

  async function renameEverywhere() {
    if (!offer) return;
    const { from, to } = offer;
    offer = null;
    renamed = { from, to };
    await run("source_rename_repository", { from, to });
    await tick();
    renamed = null;
  }

  /** Opuštění rozepsané úpravy: uloží ji; nový rozepsaný pramen zahodí. */
  async function leaveForm(): Promise<boolean> {
    if (form?.id === null) {
      form = null;
      return true;
    }
    return save();
  }

  /** Opuštění úpravy při zavření nebo přepnutí: okno se nikdy nezasekne. Úpravu, kterou nejde
   *  uložit (třeba bez názvu), zahodí a oznámí, co se neuložilo. */
  async function leaveOrDrop() {
    if (await leaveForm()) return;
    app.notify(tx().notSaved(error));
    error = "";
    form = null;
  }

  let closing = false;
  async function close() {
    if (closing) return;
    closing = true;
    try {
      await leaveOrDrop();
      onclose();
    } finally {
      closing = false;
    }
  }

  async function remove(s: SourceInfo) {
    await run("source_delete", { id: s.id }, sourceLabel(s));
    if (!error) selectedId = null;
  }

  /** Nabídka sloučení: nejspíš tytéž knihy jsou nahoře, jediná je rovnou vybraná. */
  async function startMerge(s: SourceInfo) {
    const found = await invoke<number[]>("source_twins", { id: s.id }).catch(() => []);
    if (selectedId !== s.id) return;
    twins = found;
    mergeInto = found.length === 1 ? found[0] : null;
    merging = true;
  }

  async function merge(s: SourceInfo) {
    if (mergeInto === null) return;
    const into = mergeInto;
    await run("source_merge", { into, other: s.id });
    if (!error) {
      selectedId = into;
      mergeInto = null;
      merging = false;
    }
  }

  async function select(id: number | null) {
    await leaveOrDrop();
    selectedId = id;
    offer = null;
    mergeInto = null;
    merging = false;
  }

  function startEdit(s: SourceInfo) {
    offer = null;
    form = { id: s.id, data: sourceData(s) };
  }
</script>

<Modal title={tx().title} onclose={close} huge>
  <div class="layout">
    <div class="list">
      <input type="search" bind:value={query} placeholder={tx().searchSources} />
      {#if books.length > 1}
        <div class="filters" role="group" aria-label={tx().filters}>
          {#each SCOPE_KINDS as k (k)}
            <button class="chip" class:on={filter.kinds.includes(k)} aria-pressed={filter.kinds.includes(k)} title={tx().kindName[k]} onclick={() => toggleKind(k)}>{tx().kindShort[k]}</button>
          {/each}
          <button class="chip" class:on={filter.kinds.includes("document")} aria-pressed={filter.kinds.includes("document")} onclick={() => toggleKind("document")}>{tx().filterDocuments}</button>
          <input class="year" inputmode="numeric" maxlength="4" bind:value={yearText} oninput={() => setYear(yearText)} placeholder={tx().filterYear} title={tx().filterYearTitle} aria-label={tx().filterYear} />
        </div>
        <div class="filters">
          <select bind:value={filter.archive} aria-label={tx().repository} disabled={!archives.length}>
            <option value="">{tx().allArchives}</option>
            {#each archives as a (a)}<option value={a}>{a}</option>{/each}
          </select>
          <select bind:value={sort} aria-label={tx().sortBy} title={tx().sortBy}>
            {#each SOURCE_SORTS as k (k)}<option value={k}>{tx().sorts[k]}</option>{/each}
          </select>
        </div>
      {/if}
      <ul>
        {#if loose}
          <li>
            <button class="loose" class:active={loose.id === selectedId} title={tx().looseTitle} onclick={() => select(loose.id)}>
              <span class="title">{tx().looseRecords}</span><span class="count">{loose.records}</span>
            </button>
          </li>
        {/if}
        {#each shown as s (s.id)}
          <li>
            <button class:active={s.id === selectedId} onclick={() => select(s.id)}>
              <span class="title">{s.document ? `📄 ${s.title}` : s.title}</span>
              <span class="muted">{[s.repository, s.call_number, tx().recordsCount(s.records)].filter(Boolean).join(" · ")}</span>
            </button>
          </li>
        {:else}
          <li class="muted empty">
            {books.length ? tx().noMatch : loose ? "" : tx().none}
            {#if books.length && (isFiltered(filter) || query.trim())}<button class="clear" onclick={clearFilter}>{tx().clearFilter}</button>{/if}
          </li>
        {/each}
      </ul>
      <button onclick={async () => { await leaveOrDrop(); form = { id: null, data: emptySource() }; selectedId = null; }}>+ {tx().add}</button>
      {#if registryNotes}
        <button class="registry" title={tx().regOpenTitle} onclick={async () => { await leaveOrDrop(); converting = true; }}>{tx().regOpen}</button>
      {/if}
    </div>

    <div class="detail">
      {#if form}
        <!-- formulář po zavření ještě dočítá odhad z názvu, `form` už pak není -->
        <SourceForm bind:data={() => form?.data as SourceData, (data) => form && (form.data = data)} onexisting={form.id === null ? (id) => { form = null; selectedId = id; } : undefined} inferred={form.id === null ? null : (sourcesState.list.find((s) => s.id === form!.id)?.inferred ?? null)} />
        <div class="actions">
          {#if form.id === null}
            <button onclick={() => (form = null)}>{tx().cancel}</button>
            <button class="primary" disabled={!anythingFilled(form.data)} onclick={save}>{t().common.add}</button>
          {:else}
            <button class="primary" onclick={save}>{tx().done}</button>
          {/if}
        </div>
      {:else if selected}
        {@const url = selected.unsorted ? null : safeUrl(selected.url)}
        <div class="head">
          <h3>{selected.unsorted ? tx().looseRecords : selected.title}</h3>
          {#if !selected.unsorted}
            <button onclick={() => startEdit(selected)}>{tx().edit}</button>
            <button
              title={tx().moreActions}
              aria-label={tx().moreActions}
              aria-haspopup="menu"
              onclick={(e) => {
                const r = e.currentTarget.getBoundingClientRect();
                menu = { x: r.left, y: r.bottom + 4 };
              }}>⋯</button>
          {/if}
        </div>
        {#if selected.unsorted}
          <p class="muted info">{tx().looseHint}</p>
        {:else}
          {@const scope = !isEmptyScope(selected.scope) ? scopeText(selected.scope) : !isEmptyScope(selected.inferred) ? tx().fromCitations(scopeText(selected.inferred)) : ""}
          <p class="muted info">
            {[selected.author, selected.repository, selected.call_number ? tx().signShort(selected.call_number) : "", scope].filter(Boolean).join(" · ")}
            {#if url}<button class="link" title={selected.url} onclick={() => openUrl(url).catch((e) => app.error(String(e)))}>{tx().openWeb} ↗</button>{:else if selected.url}{selected.url}{/if}
          </p>
          {#if offer}
            <p class="offer" role="status">{tx().renameOffer(offer.from, offer.books)}
              <button onclick={renameEverywhere}>{tx().renameAll(offer.to)}</button>
              <button onclick={() => (offer = null)}>{tx().renameKeep}</button>
            </p>
          {/if}
          {#if selected.note}<p class="note">{selected.note}</p>{/if}
        {/if}
        {#if merging}
          <div class="merge">
            <select bind:value={mergeInto} title={tx().mergeHint}>
              <option value={null}>{tx().merge}</option>
              {#if twins.length}
                <optgroup label={tx().mergeTwins}>
                  {#each books.filter((s) => twins.includes(s.id)) as s (s.id)}<option value={s.id}>{sourceLabel(s)}</option>{/each}
                </optgroup>
                <optgroup label={tx().mergeOthers}>
                  {#each books.filter((s) => s.id !== selected.id && !twins.includes(s.id)) as s (s.id)}<option value={s.id}>{sourceLabel(s)}</option>{/each}
                </optgroup>
              {:else}
                {#each books.filter((s) => s.id !== selected.id) as s (s.id)}<option value={s.id}>{sourceLabel(s)}</option>{/each}
              {/if}
            </select>
            {#if mergeInto !== null}
              <ConfirmButton label={tx().mergeConfirm} question={tx().mergeHint} onconfirm={() => merge(selected)} />
            {/if}
            <button onclick={() => ((merging = false), (mergeInto = null))}>{tx().cancel}</button>
          </div>
        {/if}
        <ul class="uses">
          {#each records as rec (rec[0].citation)}
            {@const head = rec[0]}
            <li class="record">
              <button class="tile" title={tx().openRecord} aria-label={[tx().openRecord, head.page].filter(Boolean).join(": ")} onclick={() => openUse(rec)}></button>
              {#if head.images.length}<RecordThumb media={head.images[0]} frames={head.frames} width={13} height={3.6} />{/if}
              <span class="body">
                {#if head.page || samePhoto(rec)}
                  <span>{#if head.page}<strong>{head.page}</strong>{/if} {#if samePhoto(rec)}<span class="muted">{tx().samePage}</span>{/if}</span>
                {/if}
                {#each byPerson(rec) as x, i (i)}
                  <span class="who">{#each x.people as p, j (p.id)}{#if j}, {/if}<button class="link" onclick={() => (app.go(p.id), close())}>{p.name}</button>{/each} {x.facts.join(", ")}</span>
                {/each}
                {#if head.note.trim()}<span class="use-note">{head.note.trim().split("\n")[0]}</span>{/if}
              </span>
            </li>
          {:else}
            <li class="muted">{tx().usesNone}</li>
          {/each}
        </ul>
        {#if searches.length}
          <div class="searched">
            <h4>{searchTx().searchedFor}</h4>
            {#each searches as s, i (i)}
              <span><button class="link" onclick={() => (app.go(s.person.id), close())}>{s.person.name}</button>{#if s.extent}, {s.extent}{/if} <span class="muted">{searchTx().states[s.state]}</span></span>
            {/each}
          </div>
        {/if}
        {#if !selected.unsorted && !(selected.document && records.length)}
          <button class="primary add" onclick={() => openRecord({ record: emptyRecord(selected.id), isNew: true, people: [] })}>{selected.document ? tx().addFromDocument : tx().addFromBook}</button>
        {/if}
      {:else if books.length || loose}
        <p class="muted">{tx().selectSource}</p>
      {/if}
      {#if error}<p class="error">{error}</p>{/if}
    </div>
  </div>
  {#snippet footer()}
    <button onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

<KnownBookAsk {check} />

{#if menu && selected}<ContextMenu {...menu} items={menuItems(selected)} onclose={() => (menu = null)} />{/if}
{#if converting}<RegistryDialog {app} onclose={() => (converting = false)} />{/if}

<style>
  .layout { display: grid; grid-template-columns: minmax(15rem, 23rem) minmax(0, 1fr); gap: 1.2rem; min-height: min(34rem, 62vh); align-items: start; }
  .list { display: flex; flex-direction: column; gap: 0.5rem; min-width: 0; }
  .list > button { align-self: flex-start; }
  ul { list-style: none; margin: 0; padding: 0; overflow-y: auto; max-height: 50vh; }
  .list li button { width: 100%; text-align: left; border: none; background: transparent; padding: 0.4rem 0.6rem; border-radius: 0.4rem; display: flex; flex-direction: column; }
  .list li button:hover { background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .list li button.active { background: color-mix(in srgb, var(--accent) 20%, transparent); }
  .list li button.loose { flex-direction: row; justify-content: space-between; border: 1px solid #b7862c; background: color-mix(in srgb, #d99a1c 14%, transparent); margin-bottom: 0.3rem; }
  .list li button.loose.active { background: color-mix(in srgb, #d99a1c 34%, transparent); }
  .filters { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; }
  .filters select { flex: 1; min-width: 0; font-size: 0.85rem; padding-top: 0.2rem; padding-bottom: 0.2rem; }
  .chip { border-radius: 1rem; padding: 0.15rem 0.7rem; font-size: 0.85rem; }
  .chip.on { background: var(--accent); color: var(--accent-fg, #fff); border-color: var(--accent); }
  .filters .year { width: 3.6rem; margin-left: auto; padding: 0.2rem 0.5rem; font-size: 0.85rem; }
  .list li button.clear { display: inline; width: auto; padding: 0; color: var(--accent); font-size: inherit; }
  .title { font-weight: 500; }
  .muted { color: var(--muted); font-size: 0.85rem; }
  .empty { padding: 0.5rem; }
  .registry { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; }
  .detail { min-width: 0; }
  .head { display: flex; align-items: flex-start; gap: 0.5rem; }
  h3 { margin: 0.2rem 0 0; flex: 1; overflow-wrap: anywhere; }
  .info { margin: 0.2rem 0 0.7rem; }
  .note { white-space: pre-wrap; margin: 0 0 0.7rem; }
  .offer { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; margin: 0 0 0.7rem; padding: 0.5rem 0.7rem; border: 1px solid var(--border); border-radius: 0.5rem; background: var(--panel-2); font-size: 0.9rem; }
  .actions, .merge { display: flex; gap: 0.5rem; margin: 0.75rem 0; align-items: center; flex-wrap: wrap; }
  .merge select { max-width: 100%; }
  .searched { display: flex; flex-direction: column; gap: 0.2rem; margin: 0.6rem 0; }
  .searched h4 { margin: 0; font-size: 0.9rem; }
  .uses { display: flex; flex-direction: column; gap: 0.5rem; max-height: 50vh; }
  /* celá dlaždice otevírá zápis; jména osob jsou nad ní a vedou na kartu */
  .record { position: relative; display: flex; align-items: center; gap: 0.8rem; border: 1px solid var(--border); border-radius: 0.5rem; background: var(--panel-2); padding: 0.55rem 0.7rem; }
  .record:hover { border-color: var(--accent); }
  .tile { position: absolute; inset: 0; border: none; background: transparent; }
  .record .link { position: relative; }
  .body { display: flex; flex-direction: column; gap: 0.1rem; min-width: 0; }
  .who { font-size: 0.9rem; }
  .use-note { font-size: 0.82rem; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .add { margin-top: 0.75rem; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; text-align: left; font: inherit; }
  .error { color: var(--danger); }
</style>
