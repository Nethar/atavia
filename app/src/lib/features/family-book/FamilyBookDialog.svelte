<script lang="ts">
  // Kniha rodu: vybraná osoba a její potomci, předci nebo obojí po generacích, každý se životopisem,
  // portrétem a fotkami; čísla osob (1.2.3, u předků 1, 2, 3 …) a odkazy. Nebo všechny osoby
  // rodokmenu podle abecedy s čísly stránek. Výsledek je PDF.
  import BookPages from "../biography/BookPages.svelte";
  import ScanCrop from "../biography/ScanCrop.svelte";
  import { locale, t } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "$lib/fileDialog";
  import Modal from "$lib/Modal.svelte";
  import WorkWindow from "$lib/WorkWindow.svelte";
  import { Work } from "$lib/work.svelte";
  import { sizeLabel } from "../media/api";
  import type { FeatureProps } from "../types";
  import { tx } from "../biography/texts";
  import { generationCount, loadOptions, nameOptions, safeFileName, storeOptions, type BookEstimate, type BookStep } from "../biography/types";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  let options = $state(loadOptions());
  /** Od kolika stran nebo jak velkého souboru okno upozorní, že je kniha na prohlížení velká. */
  const LARGE = { pages: 500, bytes: 200_000_000 };

  let estimate = $state<BookEstimate | null>(null);
  const work = new Work<BookStep>("people");
  let error = $state("");

  const person = $derived(app.people.find((p) => p.id === app.selected) ?? null);
  const personName = $derived(person ? `${person.given} ${person.surname}`.trim() || t().common.noName : "");

  const directions = $derived([
    { value: "descendants", label: tx().descendants, intro: tx().bookIntro, file: tx().fileBook },
    { value: "ancestors", label: tx().ancestors, intro: tx().ancestorsIntro, file: tx().fileAncestors },
    { value: "both", label: tx().both, intro: tx().bothIntro, file: tx().fileBoth },
    { value: "everyone", label: tx().everyone, intro: tx().everyoneIntro, file: tx().fileEveryone },
  ]);
  const direction = $derived(directions.find((d) => d.value === options.direction) ?? directions[0]);
  /** Abecední kniha výchozí osobu nemá. */
  const everyone = $derived(direction.value === "everyone");
  const ready = $derived(everyone ? app.people.length > 0 : person !== null);
  const large = $derived(estimate !== null && (estimate.pages >= LARGE.pages || estimate.bytes >= LARGE.bytes));

  const bookOptions = () => ({ ...$state.snapshot(options), ...nameOptions(), generations: generationCount(options) });

  /** Náhled potřebuje i název, ostatní volby jsou stejné jako pro PDF. */
  const preview = $derived(ready ? { person: everyone ? null : app.selected, options: bookOptions() } : null);

  $effect(() => {
    storeOptions(options);
    void app.version;
    const book = { ...bookOptions(), title: "" };
    if (!ready) {
      estimate = null;
      return;
    }
    const args = { person: everyone ? null : app.selected, options: book };
    // u velkého rodokmenu se odhad chvíli počítá; platí jen ten poslední
    let current = true;
    const timer = setTimeout(() => {
      invoke<BookEstimate>("family_book_estimate", args)
        .then((e) => current && (estimate = e))
        .catch(() => current && (estimate = null));
    }, 150);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  async function run(path: string | null) {
    if (!ready) return;
    error = "";
    try {
      const pages = await work.run((track) => invoke<number | null>("family_book_pdf", {
        person: everyone ? null : app.selected,
        options: bookOptions(),
        path,
        ...track,
      }));
      if (path && pages !== null) {
        app.notify(tx().saved(pages));
        onclose();
      }
    } catch (e) {
      error = errorText(e);
    }
  }

  async function savePdf() {
    const name = options.title.trim() || direction.file(everyone ? app.tree?.name ?? "" : personName);
    // Testy ovládání podstrčí cestu, nativní okno uložení se v nich ovládat nedá.
    const hook = window as unknown as { __bookSave?: string };
    const path = hook.__bookSave ?? await save({
      defaultPath: `${safeFileName(name)}.pdf`,
      filters: [{ name: tx().pdfFilter, extensions: ["pdf"] }],
    });
    if (path) await run(path);
  }
</script>

<div class="under" inert={!!work.progress}>
<Modal title={tx().bookTitle} {onclose} huge>
  <div class="split">
  <div class="form">
    <div class="seg" role="radiogroup" aria-label={tx().direction}>
      {#each directions as d (d.value)}
        <label class:on={options.direction === d.value}><input type="radio" name="book-direction" value={d.value} bind:group={options.direction} /> {d.label}</label>
      {/each}
    </div>
    <p class="muted">{direction.intro}</p>
    {#if everyone}
      {#if !ready}<p class="error">{tx().emptyTree}</p>{/if}
    {:else}
      {#if person}
        <p><strong>{tx().root(personName)}</strong></p>
      {:else}
        <p class="error">{tx().noRoot}</p>
      {/if}
      <label class="row">
        {tx().generations}
        <input class="num" type="number" min="1" max="50" bind:value={options.generations} />
      </label>
    {/if}
    <label class="row">
      {tx().bookName}
      <input type="text" bind:value={options.title} placeholder={everyone ? tx().everyoneNameHint : tx().bookNameHint} />
    </label>
    <fieldset>
      <label><input type="checkbox" bind:checked={options.portraits} /> {tx().portraits}</label>
      <label><input type="checkbox" bind:checked={options.photos} /> {tx().photos}</label>
      <label><input type="checkbox" bind:checked={options.timeline} /> {tx().timeline}</label>
      {#if !everyone}<label><input type="checkbox" bind:checked={options.generation_pages} /> {tx().generationPages}</label>{/if}
      <label><input type="checkbox" bind:checked={options.sources} /> {tx().sources}</label>
      <label><input type="checkbox" bind:checked={options.scans} /> {tx().scans}</label>
      <ScanCrop bind:crop={options.scan_crop} bind:all={options.scan_all} disabled={!options.scans} />
      <label><input type="checkbox" bind:checked={options.notes} /> {tx().notes}</label>
      <label><input type="checkbox" bind:checked={options.roles} /> {tx().roles}</label>
      <label><input type="checkbox" bind:checked={options.hide_living} /> {tx().hideLiving}</label>
    </fieldset>
    {#if estimate}
      {@const pages = estimate.pages.toLocaleString(locale())}
      <p class="note">{tx().count(estimate.people)}{#if !large}{" "}{tx().bookSize(estimate.pages, pages, sizeLabel(estimate.bytes))}{/if}</p>
      {#if large}<p class="large">{tx().bookLarge(pages, sizeLabel(estimate.bytes))}{#if estimate.compact}{" "}{tx().bookCompact}{/if}</p>{/if}
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  {#if preview}<div class="sheet"><BookPages request={preview} version={app.version} refs={everyone} /></div>{/if}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
    <button onclick={savePdf} disabled={!ready}>{tx().savePdf}</button>
    <button class="primary" data-print-key onclick={() => run(null)} disabled={!ready}>{tx().print}</button>
  {/snippet}
</Modal>
</div>
<WorkWindow {work} title={tx().workTitle} steps={tx().steps} cancelLabel={tx().cancelWork} />

<style>
  .under { display: contents; }
  .large { padding: 0.5rem 0.7rem; border: 1px solid var(--warn-border); border-radius: var(--radius-chip); background: var(--warn-bg); color: var(--warn-ink); font-size: 0.9rem; }
  .split { display: grid; grid-template-columns: 23rem minmax(0, 1fr); gap: 1.1rem; height: min(44rem, calc(90vh - 10rem)); }
  .split > .form { overflow-y: auto; min-height: 0; padding-right: 0.2rem; }
  .sheet { min-height: 0; }
  /* úzké okno: volby nahoře, náhled pod nimi */
  @media (max-width: 52rem) {
    .split { display: flex; flex-direction: column; height: auto; }
    .split > .form { overflow: visible; }
    .sheet { height: 60vh; flex: none; }
  }
  .form { display: flex; flex-direction: column; gap: 0.7rem; }
  p { margin: 0; }
  .muted, .note { color: var(--muted); font-size: 0.9rem; }
  .row { display: flex; align-items: center; gap: 0.6rem; }
  .row input[type="text"] { flex: 1; }
  .num { width: 4.5rem; }
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.75rem; display: flex; flex-direction: column; gap: 0.4rem; }
  label { display: flex; align-items: center; gap: 0.45rem; }
  .error { color: var(--danger); }
  /* dvě a dvě, ať se názvy vejdou ve všech jazycích; linky mezi políčky dělá pozadí */
  .seg { display: grid; grid-template-columns: 1fr 1fr; gap: 1px; flex: none; background: var(--border); border: 1px solid var(--border); border-radius: 0.5rem; overflow: hidden; }
  .seg label { gap: 0.3rem; padding: 0.35rem 0.6rem; cursor: pointer; background: var(--panel); }
  .seg label.on { background: linear-gradient(var(--accent-soft, rgb(0 0 0 / 0.08)) 0 0) var(--panel); font-weight: 600; }
  .seg input { margin: 0; }
</style>
