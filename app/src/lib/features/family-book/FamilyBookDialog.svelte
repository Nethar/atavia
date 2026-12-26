<script lang="ts">
  // Kniha rodu: vybraná osoba a její potomci, předci nebo obojí po generacích, každý se životopisem,
  // portrétem a fotkami; čísla osob (1.2.3, u předků 1, 2, 3 …) a odkazy. Výsledek je PDF.
  import ScanCrop from "../biography/ScanCrop.svelte";
  import { t } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "$lib/Modal.svelte";
  import type { FeatureProps } from "../types";
  import { tx } from "../biography/texts";
  import { loadOptions, nameOptions, safeFileName, storeOptions } from "../biography/types";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  let options = $state(loadOptions());
  let count = $state<number | null>(null);
  let busy = $state(false);
  let error = $state("");

  const person = $derived(app.people.find((p) => p.id === app.selected) ?? null);
  const personName = $derived(person ? `${person.given} ${person.surname}`.trim() || t().common.noName : "");

  const directions = $derived([
    { value: "descendants", label: tx().descendants, intro: tx().bookIntro, file: tx().fileBook },
    { value: "ancestors", label: tx().ancestors, intro: tx().ancestorsIntro, file: tx().fileAncestors },
    { value: "both", label: tx().both, intro: tx().bothIntro, file: tx().fileBoth },
  ]);
  const direction = $derived(directions.find((d) => d.value === options.direction) ?? directions[0]);

  $effect(() => {
    storeOptions(options);
    const generations = Math.max(1, Math.min(50, Math.round(options.generations || 1)));
    void app.version;
    if (app.selected === null) {
      count = null;
      return;
    }
    invoke<number>("family_book_count", { person: app.selected, generations, direction: options.direction })
      .then((n) => (count = n))
      .catch(() => (count = null));
  });

  async function run(path: string | null) {
    if (app.selected === null) return;
    busy = true;
    error = "";
    try {
      const generations = Math.max(1, Math.min(50, Math.round(options.generations || 1)));
      const pages = await invoke<number>("family_book_pdf", {
        person: app.selected,
        options: { ...options, ...nameOptions(), generations },
        path,
      });
      if (path) {
        app.notify(tx().saved(pages));
        onclose();
      }
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function savePdf() {
    const name = options.title.trim() || direction.file(personName);
    const path = await save({
      defaultPath: `${safeFileName(name)}.pdf`,
      filters: [{ name: tx().pdfFilter, extensions: ["pdf"] }],
    });
    if (path) await run(path);
  }
</script>

<Modal title={tx().bookTitle} {onclose}>
  <div class="form">
    <div class="seg" role="radiogroup" aria-label={tx().direction}>
      {#each directions as d (d.value)}
        <label class:on={options.direction === d.value}><input type="radio" name="book-direction" value={d.value} bind:group={options.direction} /> {d.label}</label>
      {/each}
    </div>
    <p class="muted">{direction.intro}</p>
    {#if person}
      <p><strong>{tx().root(personName)}</strong></p>
    {:else}
      <p class="error">{tx().noRoot}</p>
    {/if}
    <label class="row">
      {tx().generations}
      <input class="num" type="number" min="1" max="50" bind:value={options.generations} />
    </label>
    <label class="row">
      {tx().bookName}
      <input type="text" bind:value={options.title} placeholder={tx().bookNameHint} />
    </label>
    <fieldset>
      <label><input type="checkbox" bind:checked={options.portraits} /> {tx().portraits}</label>
      <label><input type="checkbox" bind:checked={options.photos} /> {tx().photos}</label>
      <label><input type="checkbox" bind:checked={options.timeline} /> {tx().timeline}</label>
      <label><input type="checkbox" bind:checked={options.generation_pages} /> {tx().generationPages}</label>
      <label><input type="checkbox" bind:checked={options.sources} /> {tx().sources}</label>
      <label><input type="checkbox" bind:checked={options.scans} /> {tx().scans}</label>
      <ScanCrop bind:crop={options.scan_crop} bind:all={options.scan_all} disabled={!options.scans} />
      <label><input type="checkbox" bind:checked={options.notes} /> {tx().notes}</label>
      <label><input type="checkbox" bind:checked={options.roles} /> {tx().roles}</label>
      <label><input type="checkbox" bind:checked={options.hide_living} /> {tx().hideLiving}</label>
    </fieldset>
    {#if count !== null}<p class="note">{tx().count(count)}</p>{/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
    <button onclick={savePdf} disabled={busy || !person}>{tx().savePdf}</button>
    <button class="primary" onclick={() => run(null)} disabled={busy || !person}>{busy ? tx().preparing : tx().print}</button>
  {/snippet}
</Modal>

<style>
  .form { display: flex; flex-direction: column; gap: 0.7rem; }
  p { margin: 0; }
  .muted, .note { color: var(--muted); font-size: 0.9rem; }
  .row { display: flex; align-items: center; gap: 0.6rem; }
  .row input[type="text"] { flex: 1; }
  .num { width: 4.5rem; }
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.75rem; display: flex; flex-direction: column; gap: 0.4rem; }
  label { display: flex; align-items: center; gap: 0.45rem; }
  .error { color: var(--danger); }
  .seg { display: inline-flex; align-self: flex-start; border: 1px solid var(--border); border-radius: 0.5rem; overflow: hidden; }
  .seg label { gap: 0.3rem; padding: 0.3rem 0.8rem; cursor: pointer; }
  .seg label + label { border-left: 1px solid var(--border); }
  .seg label.on { background: var(--accent-soft, rgb(0 0 0 / 0.08)); font-weight: 600; }
  .seg input { margin: 0; }
</style>
