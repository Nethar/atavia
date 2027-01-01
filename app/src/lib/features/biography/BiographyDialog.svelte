<script lang="ts">
  // Životopis osoby: souvislý text z údajů rodokmenu (věty skládá jádro v jazyce
  // programu), časová osa života a seznam pramenů. Text jde zkopírovat, uložit,
  // nebo uložit a vytisknout jako PDF i s portrétem a fotkami.
  import BookPages from "./BookPages.svelte";
  import ScanCrop from "./ScanCrop.svelte";
  import { t } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "$lib/fileDialog";
  import Modal from "$lib/Modal.svelte";
  import WorkWindow from "$lib/WorkWindow.svelte";
  import { Work } from "$lib/work.svelte";
  import { mediaUrl } from "$lib/labels";
  import type { FeatureProps } from "../types";
  import { tx } from "./texts";
  import { loadOptions, nameOptions, plainText, safeFileName, storeOptions, type Biography, type BookStep } from "./types";
  import { nameMode } from "$lib/nameDisplay.svelte";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  let options = $state(loadOptions());
  let bio = $state<Biography | null>(null);
  const work = new Work<BookStep>("people");
  /** Text na obrazovce, nebo náhled stránek PDF. */
  let view = $state<"text" | "pages">("text");
  let copied = $state(false);
  let error = $state("");

  $effect(() => {
    const person = app.selected;
    const { sources, notes, roles, hide_living } = options;
    void app.version;
    storeOptions(options);
    if (person === null) {
      bio = null;
      return;
    }
    const birth_surnames = nameMode.birth;
    invoke<Biography | null>("biography", { person, options: { sources, notes, roles, hide_living, birth_surnames } })
      .then((b) => (bio = b))
      .catch((e) => (error = errorText(e)));
  });

  const text = $derived(bio ? plainText(bio, { timeline: tx().timelineHeading, sources: tx().sourcesHeading }) : "");

  async function copy() {
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  async function saveText() {
    if (!bio) return;
    const path = await save({
      defaultPath: `${safeFileName(tx().fileBio(bio.person.name))}.txt`,
      filters: [{ name: tx().textFilter, extensions: ["txt"] }],
    });
    if (path) await invoke("save_text", { path, text }).catch((e) => (error = errorText(e)));
  }

  /** Životopis je kniha s jedinou osobou, ať je v okně Kniha rodu zvolené cokoli. */
  const pdfOptions = () => ({ ...$state.snapshot(options), ...nameOptions(), direction: "descendants" as const, generations: 1 });
  const preview = $derived({ person: app.selected, options: pdfOptions() });

  async function pdf(path: string | null) {
    if (app.selected === null) return;
    error = "";
    try {
      const pages = await work.run((track) => invoke<number | null>("family_book_pdf", {
        person: app.selected,
        options: pdfOptions(),
        path,
        ...track,
      }));
      if (path && pages !== null) app.notify(tx().saved(pages));
    } catch (e) {
      error = errorText(e);
    }
  }

  async function savePdf() {
    if (!bio) return;
    const path = await save({
      defaultPath: `${safeFileName(tx().fileBio(bio.person.name))}.pdf`,
      filters: [{ name: tx().pdfFilter, extensions: ["pdf"] }],
    });
    if (path) await pdf(path);
  }
</script>

<div class="under" inert={!!work.progress}>
<Modal title={tx().title} {onclose} wide>
  <div class="bio">
    {#if !bio}
      <p class="muted">{tx().noPerson}</p>
    {:else}
      <div class="seg" role="radiogroup" aria-label={tx().view}>
        <label class:on={view === "text"}><input type="radio" name="bio-view" value="text" bind:group={view} /> {tx().viewText}</label>
        <label class:on={view === "pages"}><input type="radio" name="bio-view" value="pages" bind:group={view} /> {tx().viewPages}</label>
      </div>
      {#if view === "pages"}
        <div class="sheet"><BookPages request={preview} version={app.version} /></div>
      {:else}
      <article>
        {#if bio.portrait && !bio.hidden}<img class="portrait" src={mediaUrl(bio.portrait)} alt="" />{/if}
        <h3>{bio.title}</h3>
        {#each bio.paragraphs as p}<p>{p}</p>{/each}
        {#if bio.timeline.length}
          <h4>{tx().timelineHeading}</h4>
          <table>
            <thead>
              <tr><th>{tx().colDate}</th><th class="num">{tx().colAge}</th><th>{tx().colEvent}</th><th>{tx().colDetail}</th></tr>
            </thead>
            <tbody>
              {#each bio.timeline as row}
                <tr class:other={!row.own}>
                  <td>{row.date}</td><td class="num">{row.age ?? ""}</td><td>{row.text}</td><td class="detail">{row.detail}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
        {#if bio.sources.length}
          <h4>{tx().sourcesHeading}</h4>
          <ol class="sources">
            {#each bio.sources as s}
              <li value={s.number}>{s.text}{#if s.url} – <span class="url">{s.url}</span>{/if}</li>
            {/each}
          </ol>
        {/if}
      </article>
      {/if}
      <fieldset>
        <label><input type="checkbox" bind:checked={options.sources} /> {tx().sources}</label>
        <label><input type="checkbox" bind:checked={options.notes} /> {tx().notes}</label>
        <label><input type="checkbox" bind:checked={options.roles} /> {tx().roles}</label>
        <label><input type="checkbox" bind:checked={options.portraits} /> {tx().portraits} (PDF)</label>
        <label><input type="checkbox" bind:checked={options.photos} /> {tx().photos} (PDF)</label>
        <label><input type="checkbox" bind:checked={options.timeline} /> {tx().timeline} (PDF)</label>
        <label><input type="checkbox" bind:checked={options.scans} /> {tx().scans} (PDF)</label>
        <ScanCrop bind:crop={options.scan_crop} bind:all={options.scan_all} disabled={!options.scans} />
      </fieldset>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
    <button onclick={copy} disabled={!bio}>{copied ? tx().copied : tx().copy}</button>
    <button onclick={saveText} disabled={!bio}>{tx().saveText}</button>
    <button onclick={savePdf} disabled={!bio}>{tx().savePdf}</button>
    <button class="primary" data-print-key onclick={() => pdf(null)} disabled={!bio}>{tx().print}</button>
  {/snippet}
</Modal>
</div>
<WorkWindow {work} title={tx().workTitle} steps={tx().steps} cancelLabel={tx().cancelWork} />

<style>
  .under { display: contents; }
  .bio { display: flex; flex-direction: column; gap: 0.75rem; }
  .sheet { height: max(16rem, calc(90vh - 24rem)); }
  .seg { display: inline-flex; align-self: flex-start; border: 1px solid var(--border); border-radius: 0.5rem; overflow: hidden; }
  .seg label { gap: 0.3rem; padding: 0.3rem 0.8rem; cursor: pointer; }
  .seg label + label { border-left: 1px solid var(--border); }
  .seg label.on { background: var(--accent-soft, rgb(0 0 0 / 0.08)); font-weight: 600; }
  .seg input { margin: 0; }
  /* pod text se vejdou i volby, ať se neposouvá celé okno */
  article { max-height: max(16rem, calc(90vh - 24rem)); overflow: auto; line-height: 1.5; padding-right: 0.5rem; }
  h3 { margin: 0 0 0.5rem; }
  h4 { margin: 1rem 0 0.35rem; font-size: 0.95rem; }
  /* poznámky si nechají své řádky */
  p { margin: 0 0 0.6rem; white-space: pre-line; }
  .portrait { float: right; max-width: 9rem; max-height: 11rem; margin: 0 0 0.5rem 0.75rem; border-radius: 0.35rem; }
  table { border-collapse: collapse; width: 100%; font-size: 0.88rem; clear: both; }
  th, td { text-align: left; padding: 0.2rem 0.4rem; border-bottom: 1px solid var(--border); vertical-align: top; }
  .detail { white-space: pre-line; }
  .num { text-align: right; white-space: nowrap; }
  tr.other td { color: var(--muted); }
  .sources { font-size: 0.88rem; padding-left: 1.6rem; margin: 0; }
  .url { word-break: break-all; color: var(--muted); }
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.45rem 0.75rem; display: flex; flex-wrap: wrap; gap: 0.35rem 1rem; }
  label { display: flex; align-items: center; gap: 0.4rem; }
  .muted { color: var(--muted); }
  .error { color: var(--danger); margin: 0; }
</style>
