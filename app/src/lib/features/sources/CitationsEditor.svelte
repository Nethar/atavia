<script lang="ts">
  // Prameny u události nebo osoby ve formuláři: pramen, strana, odkaz na snímek, výřezy
  // z matriky (vložené ⌘V / Ctrl+V) a přepis zápisu. U události se nahoře nabídnou prameny,
  // které k ní sedí, strana se předvyplní začátkem z minulé citace („fol. “) a z prvního
  // řádku přepisu jde vyplnit pramen i stranu.
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount, tick, untrack } from "svelte";
  import type { Citation, Edited } from "$lib/types";
  import { errorText } from "$lib/util";
  import { imageUrl, pickFiles } from "../media/api";
  import { hoverPreview } from "../media/hoverPreview";
  import NewSourceDialog from "./NewSourceDialog.svelte";
  import CitationImages from "./CitationImages.svelte";
  import OpenLink from "./OpenLink.svelte";
  import SourceSelect from "./SourceSelect.svelte";
  import UseEntryDialog from "./UseEntryDialog.svelte";
  import WhichSourceDialog from "./WhichSourceDialog.svelte";
  import {
    type AddedImage,
    addImageFile,
    citePerson,
    manageSource,
    clipboardImages,
    type CitationEntry,
    fold,
    type ImageName,
    pagePrefix,
    reloadSources,
    sourceById,
    sourcesState,
    suggest,
    type CitationHeader,
    type EventQuery,
    type SourceData,
  } from "./state.svelte";
  import { tx } from "./texts";
  import { composeTitle } from "./titleSync";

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

  /** Snímek, který čeká na založení pramene, a soubory vybrané s ním. */
  type PendingFile = { path: string; page: string; rest: string[] };

  /** Pořadí citace, pro kterou se zakládá nový pramen (případně s předvyplněným názvem); bez
   *  čísla se citace přidá, až pramen vznikne. Pořadí, ne sama citace: karta osoby se mezitím
   *  může uložit a načíst znovu, takže objekt citace je pak jiný. */
  let creating: { index: number | null; initial: Partial<SourceData> | null; file?: PendingFile } | null = $state(null);
  /** Pořadí citací s otevřeným přepisem (pořadí ze stejného důvodu jako u `creating`). */
  let transcriptOpen = $state(new Set<number>());
  /** Rozbor prvního řádku přepisu podle pořadí citace. */
  let headers = $state(new Map<number, CitationHeader | null>());
  /** Je u citace vyplněné něco víc než pramen? Rozepsaná zůstane otevřená, aby bylo vidět, co chybí. */
  const filled = (c: Citation) => !!(c.images?.length || c.url.trim() || c.note.trim() || !pageUntouched(c));
  /** Pořadí citací sbalených na jeden řádek: víc pramenů u jednoho údaje se otevře sbalených,
   *  co uživatel právě přidal, zůstane otevřené. Jediný pramen se nesbaluje. */
  let closed = $state(new Set(untrack(() => ((citations?.length ?? 0) > 1 ? citations!.flatMap((c, i) => (filled(c) ? [i] : [])) : []))));
  const several = $derived((citations?.length ?? 0) > 1);

  function toggle(i: number) {
    const next = new Set(closed);
    if (!next.delete(i)) next.add(i);
    closed = next;
  }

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

  /** Soubory, z jejichž názvu se kniha nepoznala: pramen vybere uživatel v okně. */
  let asking: string[] | null = $state(null);

  /** Pramen otevřený k úpravě odkazem „upravit“. */
  let editing: number | null = $state(null);
  let imageBoxes: (CitationImages | undefined)[] = $state([]);

  /** Šířka řádku v bodech (všechny citace jsou stejně široké). */
  let rowWidth = $state(0);
  /** V úzkém sloupci karty jsou strana a odkaz na druhém řádku, aby byl vidět název knihy.
   *  Mez je v rem, takže platí i s větším písmem. */
  const narrow = $derived(rowWidth > 0 && rowWidth < 38 * parseFloat(getComputedStyle(document.documentElement).fontSize));

  /** Pramen nabídnutý k události: který k ní sedí, naposledy použitý, nebo kterýkoli (0 = žádný není). */
  async function bestSource(): Promise<number> {
    const [s] = event ? await suggest([event]) : [{ fits: [], recent: [] }];
    return s.fits[0] ?? s.recent[0] ?? citations?.at(-1)?.source ?? sourcesState.list[0]?.id ?? 0;
  }

  async function add() {
    // první pramen v rodokmenu: citace bez pramene by se s kartou uložila jako prázdná a zmizela
    if (!sourcesState.list.length) {
      creating = { index: null, initial: null };
      return;
    }
    if (!citations) citations = [];
    const source = await bestSource();
    citations.push({ source, page: pagePrefix(sourceById(source)?.last_page ?? ""), url: "", note: "", images: [] });
  }

  // ───── snímek stažený z webu archivu: pramen a strana z názvu souboru ─────

  /** Co se z názvu souboru vyplnilo nebo co má uživatel doplnit. */
  let notice = $state("");
  /** Kniha z adresy, kterou rodokmen nezná: vedle hlášky je tlačítko na založení. */
  let missing = $state<{ found: ImageName; index: number } | null>(null);
  let filing = $state(false);
  let dropping = $state(false);
  let addsRow = $state<HTMLSpanElement | null>(null);

  const readName = (path: string) => invoke<ImageName | null>("source_from_image_name", { path }).catch(() => null);

  /** Pramen podle názvu souboru: ten, který už v rodokmenu je, jinak se založí. Když je
   *  v názvu jen signatura (Hradec), vrátí null a pramen založí uživatel. */
  async function sourceFor(found: ImageName): Promise<number | null> {
    if (found.existing !== null) {
      if (!notice) notice = tx().fileFound(sourceById(found.existing)?.title ?? "");
      return found.existing;
    }
    if (!found.complete) return null;
    const word = found.index ? tx().indexWord : tx().registerWord;
    const data = { ...found.data, title: composeTitle(found.data.scope, tx().kindShort, word) };
    const edited = await invoke<Edited<number>>("source_create", { data });
    await reloadSources();
    notice = tx().fileCreated(data.title);
    return edited.value;
  }

  /** Strana je prázdná nebo jen předvyplněný začátek („fol.“, „snímek“). Začátek může být i od
   *  jiného pramene (řádek ho mezitím změnil) a uložení karty z něj ořízne mezeru na konci. */
  function pageUntouched(c: Citation): boolean {
    const page = c.page.trim();
    return !page || page === tx().imagePage("").trim() || sourcesState.list.some((s) => pagePrefix(s.last_page).trim() === page);
  }

  /** „snímek 63“, k dalšímu snímku téhož zápisu „snímek 63, 64“. */
  function withImage(page: string, image: number | null): string {
    if (image === null) return page;
    const lead = tx().imagePage("");
    const numbers = page.startsWith(lead) ? page.slice(lead.length) : "";
    if (!/^\d+(, \d+)*$/.test(numbers)) return page.trim() ? page : tx().imagePage(String(image));
    return numbers.split(", ").includes(String(image)) ? page : `${page}, ${image}`;
  }

  /** Neúplný název: okno nového pramene s archivem a signaturou. */
  function askForSource(found: ImageName, index: number | null, file?: PendingFile) {
    missing = null;
    notice = tx().fileUnknownBook(found.data.call_number);
    creating = { index, initial: { repository: found.data.repository, call_number: found.data.call_number }, file };
  }

  /** Soubor vložený do řádku pramene. Prázdný řádek dostane pramen a snímek z názvu,
   *  v rozepsaném zůstane, co v něm je. */
  async function fileInRow(path: string, i: number) {
    const found = await readName(path);
    let c = citations?.[i];
    if (!found || !c || c.share_with || (c.shared ?? 0) > 0) return;
    if (c.images?.length || c.note.trim()) {
      if (found.existing === c.source) c.page = withImage(c.page, found.image);
      return;
    }
    missing = null;
    notice = "";
    const untouched = pageUntouched(c);
    const id = await sourceFor(found);
    c = citations?.[i];
    if (!c) return;
    if (id !== null) c.source = id;
    if (untouched) c.page = withImage("", found.image);
    if (id === null) askForSource(found, i);
  }

  // adresa snímku v Acta Publica: kniha a číslo snímku

  let addressTimer: ReturnType<typeof setTimeout> | undefined;
  function addressChanged(i: number) {
    clearTimeout(addressTimer);
    addressTimer = setTimeout(async () => {
      const url = citations?.[i]?.url ?? "";
      if (!url.includes("actapublica")) return;
      const found = await readName(url.trim());
      const c = citations?.[i];
      if (!found || !c || c.url !== url || c.share_with || (c.shared ?? 0) > 0) return;
      // prázdná strana, předvyplněný začátek nebo číslo snímku z předchozí adresy
      const lead = tx().imagePage("");
      const own = !pageUntouched(c) && !(c.page.startsWith(lead) && /^\d+$/.test(c.page.slice(lead.length)));
      if (found.existing !== null) c.source = found.existing;
      if (!own && found.image !== null) c.page = tx().imagePage(String(found.image));
      missing = found.existing === null ? { found, index: i } : null;
      notice = found.existing === null
        ? tx().addressUnknownBook(found.data.call_number)
        : tx().addressFound(sourceById(found.existing)?.title ?? "", !own && found.image !== null);
    }, 300);
  }

  function createMissing() {
    if (!missing) return;
    const { found, index } = missing;
    creating = { index, initial: { repository: found.data.repository, call_number: found.data.call_number } };
  }

  function upload(path: string, source: number, page: string): Promise<AddedImage> {
    return addImageFile(path, [sourceById(source)?.title, page].filter(Boolean).join(", "));
  }

  /** Nový zápis se snímky v pořadí, jak se vložily (tentýž soubor vybraný dvakrát je tu dvakrát). */
  type NewRecord = { source: number; page: string; added: AddedImage[] };

  /** Přidá zápisy a pod snímky, které už v rodokmenu byly, to napíše. */
  async function addRecords(records: NewRecord[]) {
    const start = citations?.length ?? 0;
    citations = [
      ...(citations ?? []),
      ...records.map(({ source, page, added }) => ({ source, page, url: "", note: "", images: [...new Set(added.map((a) => a.id))] })),
    ];
    await tick();
    records.forEach(({ added }, r) =>
      added.forEach((a, n) => imageBoxes[start + r]?.noteSame(a, added.findIndex((x) => x.id === a.id) < n)),
    );
  }

  /** Snímky bez řádku pramene: každá kniha dostane jeden zápis, snímky téže knihy jsou jeho stránky.
   *  Na pramen snímků s neznámým názvem se zeptá, sám ho nevybírá. */
  async function addFiles(paths: string[]) {
    if (!paths.length || filing) return;
    filing = true;
    missing = null;
    notice = "";
    try {
      const records: NewRecord[] = [];
      const unknown: string[] = [];
      for (const [n, path] of paths.entries()) {
        const found = await readName(path);
        if (!found) {
          unknown.push(path);
          continue;
        }
        const source = await sourceFor(found);
        if (source === null) {
          // neznámé soubory se vrátí mezi zbylé, zeptá se na ně po založení pramene
          askForSource(found, null, { path, page: withImage("", found.image), rest: [...unknown, ...paths.slice(n + 1)] });
          break;
        }
        let record = records.find((r) => r.source === source);
        const page = withImage(record?.page ?? "", found.image);
        const image = await upload(path, source, page);
        if (!record) records.push((record = { source, page, added: [] }));
        record.page = page;
        record.added.push(image);
      }
      // až nakonec: karta osoby se mezitím může uložit a načíst znovu
      if (records.length) await addRecords(records);
      if (unknown.length && !creating) asking = unknown;
    } catch (e) {
      onerror(errorText(e));
    } finally {
      filing = false;
    }
  }

  /** Snímky z okna s dotazem připojí jako jeden zápis k vybranému prameni. */
  async function attach(paths: string[], source: number) {
    filing = true;
    try {
      const added: AddedImage[] = [];
      for (const path of paths) added.push(await upload(path, source, ""));
      await addRecords([{ source, page: "", added }]);
      notice = tx().fileAddPage;
    } catch (e) {
      onerror(errorText(e));
    } finally {
      filing = false;
    }
  }

  onMount(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "leave") {
          dropping = false;
          return;
        }
        const ratio = window.devicePixelRatio || 1;
        const at = document.elementFromPoint(p.position.x / ratio, p.position.y / ratio);
        const inside = !!at && !!addsRow?.contains(at);
        dropping = inside && p.type !== "drop";
        if (inside && p.type === "drop") addFiles(p.paths);
      })
      .then((u) => (unlisten = u))
      .catch(() => {});
    return () => unlisten?.();
  });

  /** Založený pramen dostane citace, u které se zakládal, nebo nová citace. */
  async function created(id: number) {
    missing = null;
    notice = "";
    const file = creating?.file;
    if (file) {
      try {
        await addRecords([{ source: id, page: file.page, added: [await upload(file.path, id, file.page)] }]);
        await addFiles(file.rest);
      } catch (e) {
        onerror(errorText(e));
      }
      return;
    }
    const c = creating?.index != null ? citations?.[creating.index] : undefined;
    if (c) return setSource(c, id);
    if (!citations) citations = [];
    citations.push({ source: id, page: "", url: "", note: "", images: [] });
  }

  function setSource(c: Citation, id: number) {
    const untouched = pageUntouched(c);
    c.source = id;
    // prázdnou nebo jen předvyplněnou stranu nahradí začátek z minulé citace nového pramene
    if (untouched) c.page = pagePrefix(sourceById(id)?.last_page ?? "");
  }

  function remove(i: number) {
    if (missing) {
      missing = null;
      notice = "";
    }
    citations?.splice(i, 1);
    const shift = (k: number) => (k > i ? k - 1 : k);
    transcriptOpen = new Set([...transcriptOpen].filter((k) => k !== i).map(shift));
    // když zbude jediný pramen, je otevřený a otevřený zůstane i po přidání dalšího
    closed = new Set(several ? [...closed].filter((k) => k !== i).map(shift) : []);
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
  {#if several && closed.has(i)}
  <div class="citation boxed folded">
    <button class="fold summary" title={tx().expandCitation} aria-expanded="false" onclick={() => toggle(i)}>
      <span class="arrow" aria-hidden="true">▸</span>
      <span class="name">{sourceById(c.source)?.title ?? ""}</span>
      {#if c.page.trim()}<span class="where">· {c.page.trim()}</span>{/if}
      {#if c.share_with || (c.share != null && (c.shared ?? 0) > 0)}<span title={c.share_with ? tx().sharedNew : tx().sharedWith((c.shared ?? 0) + 1)}>🔗</span>{/if}
      {#each (c.images ?? []).slice(0, 3) as id (id)}
        <img src={imageUrl(id)} alt="" use:hoverPreview={imageUrl(id)} />
      {/each}
    </button>
    <button class="icon remove" title={tx().removeCitation} onclick={() => remove(i)}>✕</button>
  </div>
  {:else}
  <div class="citation" class:boxed={several}>
    <div class="row" class:narrow bind:clientWidth={rowWidth}>
      {#if several}
        <button class="fold" title={tx().collapseCitation} aria-label={tx().collapseCitation} aria-expanded="true" onclick={() => toggle(i)}><span class="arrow">▾</span></button>
      {/if}
      <SourceSelect value={c.source} {event} onpick={(id) => setSource(c, id)} onnew={() => (creating = { index: i, initial: null })} />
      {#if sourceById(c.source)}
        <button class="link edit" title={tx().editSourceTitle} onclick={() => (editing = c.source)}>{tx().editSource}</button>
        <button class="icon manage" title={tx().manageSource} aria-label={tx().manageSource} onclick={() => manageSource(c.source)}>🗂</button>
      {/if}
      <span class="break"></span>
      <input class="page" bind:value={c.page} placeholder={tx().page} onpaste={(e) => pasteInRow(e, i)} />
      <input class="url" bind:value={c.url} placeholder={tx().scan} oninput={() => addressChanged(i)} onpaste={(e) => pasteInRow(e, i)} />
      <OpenLink url={c.url} />
      <button class="icon remove" title={tx().removeCitation} onclick={() => remove(i)}>✕</button>
    </div>
    {#if c.share_with || (c.share != null && (c.shared ?? 0) > 0)}
      <p class="shared">
        🔗 {c.share_with ? tx().sharedNew : tx().sharedWith((c.shared ?? 0) + 1)}
        <button class="link" title={tx().detachTitle} onclick={() => detach(c)}>{tx().detach}</button>
      </p>
    {/if}
    <CitationImages bind:this={imageBoxes[i]} bind:images={c.images} editable name={imageName(c)} onfile={(path) => fileInRow(path, i)} {onerror} />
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
  {/if}
{/each}
{#if notice}<p class="notice" role="status">{notice}{#if missing}{" "}<button class="link" onclick={createMissing}>{tx().addressCreate}</button>{/if}</p>{/if}
<span class="adds" class:compact class:dropping bind:this={addsRow} data-drop-target="citation-file">
  <button class="link" onclick={add}>{tx().addCitation}</button>
  <button class="link" onclick={() => (reusing = true)}>{tx().useEntry}</button>
  <button class="link" title={tx().addFileTitle} disabled={filing} onclick={async () => addFiles(await pickFiles(true).catch(() => []))}>{filing ? tx().pasteBusy : tx().addFile}</button>
</span>

{#if reusing}
  <UseEntryDialog person={person()} onpick={reuse} onclose={() => (reusing = false)} />
{/if}

{#if asking}
  {@const paths = asking}
  <WhichSourceDialog {paths} {event} onpick={(id) => attach(paths, id)} onclose={() => (asking = null)} />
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
  /* víc pramenů u jednoho údaje: každý ve vlastním rámečku, aby bylo vidět, co k němu patří */
  .boxed { border: 1px solid var(--border); border-radius: 0.5rem; background: var(--panel-2); padding: 0.45rem 0.5rem; }
  .folded { flex-direction: row; align-items: center; padding-block: 0.15rem; }
  .fold { border: none; background: transparent; color: inherit; padding: 0; flex: none; text-align: left; font: inherit; }
  .arrow { display: inline-block; width: 1rem; flex: none; color: var(--muted); }
  .fold:hover .arrow, .fold:focus-visible .arrow { color: var(--accent); }
  .summary { flex: 1; min-width: 0; display: flex; align-items: center; gap: 0.4rem; min-height: 1.9rem; }
  .summary .arrow { margin-right: -0.4rem; }
  .summary .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .summary .where { flex: none; max-width: 45%; overflow: hidden; text-overflow: ellipsis; color: var(--muted); white-space: nowrap; }
  .summary img { width: 1.9rem; height: 1.4rem; object-fit: cover; border-radius: 0.2rem; border: 1px solid var(--border); flex: none; }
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
  .adds { display: flex; gap: 0.2rem 1.2rem; flex-wrap: wrap; align-self: flex-start; }
  .adds.dropping { outline: 2px dashed var(--accent); outline-offset: 0.3rem; border-radius: 0.2rem; }
  .notice { margin: 0 0 0.2rem; font-size: 0.8rem; color: var(--ink); }
  .transcript { display: flex; flex-direction: column; gap: 0.15rem; font-size: 0.8rem; color: var(--muted); }
  .transcript textarea { color: var(--ink); font-size: 0.9rem; resize: vertical; }
  .header { margin: 0; font-size: 0.8rem; color: var(--ink); }
</style>
