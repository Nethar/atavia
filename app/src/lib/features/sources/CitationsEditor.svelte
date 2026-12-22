<script lang="ts">
  // Prameny u události nebo osoby ve formuláři: pramen, strana, odkaz na snímek, výřezy
  // z matriky (vložené ⌘V / Ctrl+V) a přepis zápisu. U události se nahoře nabídnou prameny,
  // které k ní sedí, strana se předvyplní začátkem z minulé citace („fol. “) a z prvního
  // řádku přepisu jde vyplnit pramen i stranu.
  import { invoke } from "@tauri-apps/api/core";
  import type { Citation } from "$lib/types";
  import NewSourceDialog from "./NewSourceDialog.svelte";
  import CitationImages from "./CitationImages.svelte";
  import OpenLink from "./OpenLink.svelte";
  import SourceSelect from "./SourceSelect.svelte";
  import UseEntryDialog from "./UseEntryDialog.svelte";
  import {
    citePerson,
    manageSource,
    clipboardImages,
    type CitationEntry,
    fold,
    pagePrefix,
    sourceById,
    sourcesState,
    suggest,
    type CitationHeader,
    type EventQuery,
  } from "./state.svelte";
  import { tx } from "./texts";

  let {
    citations = $bindable(),
    compact = false,
    event = null,
    onerror = () => {},
  }: {
    citations: Citation[] | null | undefined;
    /** Jen odkaz „+ Pramen“ bez vlastního řádku (pod událostí). */
    compact?: boolean;
    /** Událost, ke které citace patří (nabídka pramenů, které k ní sedí). */
    event?: EventQuery | null;
    onerror?: (message: string) => void;
  } = $props();

  /** Pořadí citace, pro kterou se zakládá nový pramen (případně s předvyplněným názvem); bez
   *  čísla se citace přidá, až pramen vznikne. Pořadí, ne sama citace: karta osoby se mezitím
   *  může uložit a načíst znovu, takže objekt citace je pak jiný. */
  let creating: { index: number | null; initial: { title: string; call_number: string } | null } | null = $state(null);
  /** Pořadí citací s otevřeným přepisem (pořadí ze stejného důvodu jako u `creating`). */
  let transcriptOpen = $state(new Set<number>());
  /** Rozbor prvního řádku přepisu podle pořadí citace. */
  let headers = $state(new Map<number, CitationHeader | null>());
  /** Otevřené okno „Použít zápis, který už máte“. */
  let reusing = $state(false);
  const person = citePerson();

  /** Připojí sdílený zápis: pramen, strana, odkaz, výřezy i přepis jsou společné a oprava
   *  kdekoli se projeví u všech údajů, které ho používají. */
  function reuse(e: CitationEntry) {
    if (!citations) citations = [];
    citations.push({ source: e.source, page: e.page, url: e.url, note: e.note, images: [...e.images], share_with: e.citation });
  }

  /** Zápis přestane být sdílený: oprava pak platí jen tady. */
  function detach(c: Citation) {
    c.share = null;
    c.share_with = null;
    c.shared = 0;
  }

  /** Pramen otevřený k úpravě odkazem „upravit“. */
  let editing: number | null = $state(null);
  let imageBoxes: (CitationImages | undefined)[] = $state([]);

  /** Šířka řádku v bodech (všechny citace jsou stejně široké). */
  let rowWidth = $state(0);
  /** V úzkém sloupci karty jsou strana a odkaz na druhém řádku, aby byl vidět název knihy.
   *  Mez je v rem, takže platí i s větším písmem. */
  const narrow = $derived(rowWidth > 0 && rowWidth < 38 * parseFloat(getComputedStyle(document.documentElement).fontSize));

  async function add() {
    // první pramen v rodokmenu: citace bez pramene by se s kartou uložila jako prázdná a zmizela
    if (!sourcesState.list.length) {
      creating = { index: null, initial: null };
      return;
    }
    if (!citations) citations = [];
    const [s] = event ? await suggest([event]) : [{ fits: [], recent: [] }];
    const source = s.fits[0] ?? s.recent[0] ?? citations.at(-1)?.source ?? sourcesState.list[0]?.id ?? 0;
    citations.push({ source, page: pagePrefix(sourceById(source)?.last_page ?? ""), url: "", note: "", images: [] });
  }

  /** Založený pramen dostane citace, u které se zakládal, nebo nová citace. */
  function created(id: number) {
    const c = creating?.index != null ? citations?.[creating.index] : undefined;
    if (c) return setSource(c, id);
    if (!citations) citations = [];
    citations.push({ source: id, page: "", url: "", note: "", images: [] });
  }

  function setSource(c: Citation, id: number) {
    const before = pagePrefix(sourceById(c.source)?.last_page ?? "");
    c.source = id;
    // prázdnou nebo jen předvyplněnou stranu nahradí začátek z minulé citace nového pramene
    if (!c.page.trim() || c.page === before) c.page = pagePrefix(sourceById(id)?.last_page ?? "");
  }

  function remove(i: number) {
    citations?.splice(i, 1);
    const shift = (k: number) => (k > i ? k - 1 : k);
    transcriptOpen = new Set([...transcriptOpen].filter((k) => k !== i).map(shift));
    headers = new Map([...headers].filter(([k]) => k !== i).map(([k, h]) => [shift(k), h]));
  }

  /** Obrázek vložený s kurzorem ve Straně nebo v Odkazu (když ve schránce není text). */
  function pasteInRow(e: ClipboardEvent, i: number) {
    const files = clipboardImages(e);
    if (!files.length || e.clipboardData?.getData("text/plain")) return;
    e.preventDefault();
    imageBoxes[i]?.pasteFiles(files);
  }

  let headerTimer: ReturnType<typeof setTimeout> | undefined;
  function transcriptChanged(c: Citation, i: number) {
    clearTimeout(headerTimer);
    headerTimer = setTimeout(async () => {
      const h = await invoke<CitationHeader | null>("citation_header", { text: c.note }).catch(() => null);
      headers = new Map(headers).set(i, h);
    }, 300);
  }

  /** Najde pramen podle názvu z přepisu. */
  function sourceByTitle(title: string): number | null {
    const t = fold(title);
    return sourcesState.list.find((s) => fold(s.title) === t)?.id ?? null;
  }

  /** Nabídka z přepisu má smysl, jen když by se něco změnilo. */
  function headerUseful(c: Citation, h: CitationHeader | null | undefined): h is CitationHeader {
    if (!h) return false;
    const pageDiffers = !!h.page && h.page !== c.page.trim();
    const sourceDiffers = sourceByTitle(h.title) !== c.source;
    return pageDiffers || sourceDiffers;
  }

  function fillFromHeader(c: Citation, i: number, h: CitationHeader) {
    if (h.page) c.page = h.page;
    const found = sourceByTitle(h.title);
    if (found !== null) c.source = found;
    else creating = { index: i, initial: { title: h.title, call_number: h.call_number } };
    headers = new Map(headers).set(i, null);
  }

  function imageName(c: Citation): string {
    return [sourceById(c.source)?.title, c.page.trim()].filter(Boolean).join(", ");
  }
</script>

{#each citations ?? [] as c, i (i)}
  {@const h = headers.get(i)}
  <div class="citation">
    <div class="row" class:narrow bind:clientWidth={rowWidth}>
      <SourceSelect value={c.source} {event} onpick={(id) => setSource(c, id)} onnew={() => (creating = { index: i, initial: null })} />
      {#if sourceById(c.source)}
        <button class="link edit" title={tx().editSourceTitle} onclick={() => (editing = c.source)}>{tx().editSource}</button>
        <button class="icon manage" title={tx().manageSource} aria-label={tx().manageSource} onclick={() => manageSource(c.source)}>🗂</button>
      {/if}
      <span class="break"></span>
      <input class="page" bind:value={c.page} placeholder={tx().page} onpaste={(e) => pasteInRow(e, i)} />
      <input class="url" bind:value={c.url} placeholder={tx().scan} onpaste={(e) => pasteInRow(e, i)} />
      <OpenLink url={c.url} />
      <button class="icon remove" title={tx().removeCitation} onclick={() => remove(i)}>✕</button>
    </div>
    {#if c.share_with || (c.share != null && (c.shared ?? 0) > 0)}
      <p class="shared">
        🔗 {c.share_with ? tx().sharedNew : tx().sharedWith((c.shared ?? 0) + 1)}
        <button class="link" title={tx().detachTitle} onclick={() => detach(c)}>{tx().detach}</button>
      </p>
    {/if}
    <CitationImages bind:this={imageBoxes[i]} bind:images={c.images} editable name={imageName(c)} {onerror} />
    {#if c.note || transcriptOpen.has(i)}
      <label class="transcript">{tx().transcript}
        <textarea rows={Math.min(8, Math.max(2, c.note.split("\n").length))} bind:value={c.note} placeholder={tx().transcriptPlaceholder} oninput={() => transcriptChanged(c, i)}></textarea>
      </label>
      {#if headerUseful(c, h)}
        <p class="header">{tx().headerFound(h.title, h.call_number, h.page)} <button class="link" onclick={() => fillFromHeader(c, i, h)}>{tx().headerFill}</button></p>
      {/if}
    {:else}
      <button class="link" onclick={() => (transcriptOpen = new Set(transcriptOpen).add(i))}>{tx().addTranscript}</button>
    {/if}
  </div>
{/each}
<span class="adds" class:compact>
  <button class="link" onclick={add}>{tx().addCitation}</button>
  <button class="link" onclick={() => (reusing = true)}>{tx().useEntry}</button>
</span>

{#if reusing}
  <UseEntryDialog person={person()} onpick={reuse} onclose={() => (reusing = false)} />
{/if}

{#if editing !== null}
  <NewSourceDialog id={editing} onclose={() => (editing = null)} />
{/if}

{#if creating}
  <NewSourceDialog initial={creating.initial} oncreated={created} onclose={() => (creating = null)} />
{/if}

<style>
  .manage { flex: none; font-size: 0.85rem; padding: 0 0.15rem; opacity: 0.75; }
  .manage:hover { opacity: 1; }
  .citation { display: flex; flex-direction: column; gap: 0.3rem; padding-bottom: 0.3rem; }
  .row { display: flex; gap: 0.4rem; align-items: center; }
  .break { display: none; }
  .narrow { flex-wrap: wrap; row-gap: 0.15rem; }
  .narrow .remove { order: 1; }
  .narrow .break { display: block; order: 2; flex-basis: 100%; height: 0; }
  .narrow .break ~ :global(:not(.remove)) { order: 3; }
  .page { flex: 1; min-width: 0; }
  .row .edit { flex: none; align-self: center; }
  /* nápověda v prázdném políčku se nesmí plést s vyplněnou hodnotou */
  input::placeholder, textarea::placeholder { color: var(--muted); opacity: 0.6; font-style: italic; }
  .url { flex: 1.3; min-width: 0; }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; align-self: flex-start; }
  .shared { margin: 0; font-size: 0.8rem; color: var(--muted); display: flex; gap: 0.6rem; align-items: baseline; }
  .adds { display: flex; gap: 1.2rem; flex-wrap: wrap; align-self: flex-start; }
  .transcript { display: flex; flex-direction: column; gap: 0.15rem; font-size: 0.8rem; color: var(--muted); }
  .transcript textarea { color: var(--fg); font-size: 0.9rem; resize: vertical; }
  .header { margin: 0; font-size: 0.8rem; color: var(--fg); }
</style>
