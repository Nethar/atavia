<script lang="ts">
  // Průvodce „Vyplnit z webu archivu“: uživatel na webu archivu zkopíruje stránku matriky, vloží ji
  // sem, zkontroluje, co Atavia poznala, a potvrdí. Rozbor dělá jádro, nic se nestahuje.
  // Vyplněná políčka formuláře se nepřepisují.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "$lib/Modal.svelte";
  import { withKeys } from "$lib/keys";
  import { errorText } from "$lib/util";
  import { scopeText, sourceById, sourceLabel, type ArchiveRecord, type SourceData } from "./state.svelte";
  import { composeTitle } from "./titleSync";
  import { tx } from "./texts";
  import opava from "./ukazky/opava.webp";
  import hradec from "./ukazky/hradec.webp";
  import brno from "./ukazky/brno.webp";

  let {
    current,
    onfill,
    onexisting,
    onimage,
    onclose,
  }: {
    /** Co už je ve formuláři (název jen ten, který uživatel napsal sám). */
    current: SourceData;
    onfill: (data: SourceData, index: boolean) => void;
    onexisting?: (id: number) => void;
    /** Kniha se vyplňuje k zápisu: číslo snímku ze zkopírované stránky. */
    onimage?: (image: number) => void;
    onclose: () => void;
  } = $props();

  const SAMPLES: Record<string, string> = { opava, hradec, brno };
  let archive = $state("opava");
  let text = $state("");
  let record = $state<ArchiveRecord | null>(null);
  let unknown = $state(false);
  let error = $state("");

  $effect(() => {
    const value = text;
    if (!value.trim()) {
      record = null;
      unknown = false;
      error = "";
      return;
    }
    let stale = false;
    const timer = setTimeout(async () => {
      try {
        const found = await invoke<ArchiveRecord | null>("source_from_archive", { text: value });
        if (stale) return;
        record = found;
        unknown = !found;
        error = "";
        // text z jiného archivu, než je vybraný: archiv se přepne sám
        if (found) archive = found.archive;
      } catch (e) {
        if (stale) return;
        record = null;
        unknown = false;
        error = errorText(e);
      }
    }, 150);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });

  /** Formulář po vyplnění: co už v něm je, zůstane. */
  const merged = $derived.by((): SourceData | null => {
    if (!record) return null;
    const d = record.data;
    const s = current.scope;
    const years = s.from != null || s.to != null;
    return {
      title: current.title,
      document: current.document,
      author: current.author.trim() ? current.author : d.author,
      repository: current.repository.trim() ? current.repository : d.repository,
      call_number: current.call_number.trim() ? current.call_number : d.call_number,
      url: current.url,
      note: current.note.trim() ? current.note : d.note,
      scope: {
        kinds: s.kinds.length ? s.kinds : d.scope.kinds,
        from: years ? s.from : d.scope.from,
        to: years ? s.to : d.scope.to,
        places: s.places.length ? s.places : d.scope.places,
        volume: s.volume.trim() ? s.volume : d.scope.volume,
      },
    };
  });

  const rows = $derived.by(() => {
    if (!record || !merged) return [];
    const d = record.data;
    const title = composeTitle(merged.scope, tx().kindShort, record.index ? tx().indexWord : tx().registerWord, tx().volumeOf);
    return [
      { label: tx().sourceTitle, value: title, kept: current.title.trim() },
      { label: tx().author, value: d.author, kept: current.author.trim() },
      { label: tx().repository, value: d.repository, kept: current.repository.trim() },
      { label: tx().callNumber, value: d.call_number, kept: current.call_number.trim() },
      { label: tx().scopeLegend, value: scopeText(d.scope), kept: scopeText(merged.scope) },
      { label: tx().note, value: d.note, kept: current.note.trim() },
      { label: tx().pageLabel, value: onimage && record.image !== null ? tx().imagePage(String(record.image)) : "", kept: "" },
    ]
      .filter((r) => r.value)
      .map((r) => ({ ...r, kept: r.kept && r.kept !== r.value ? r.kept : "" }));
  });

  const noEnd = $derived(!!merged && (merged.scope.from == null || merged.scope.to == null));
  /** Acta Publica: obce jsou jen v záložce s podrobnostmi. */
  const noPlaces = $derived(record?.archive === "brno" && !merged?.scope.places.length);
  const existing = $derived(onexisting && record?.existing != null ? sourceById(record.existing) : undefined);

  function fill() {
    if (!merged) return;
    onfill($state.snapshot(merged) as SourceData, !!record?.index);
    if (record?.image != null) onimage?.(record.image);
    onclose();
  }

  function takeExisting(id: number) {
    onclose();
    onexisting?.(id);
    if (record?.image != null) onimage?.(record.image);
  }
</script>

<Modal title={tx().archiveTitle} {onclose} wide>
  <div class="layout">
    <section class="guide">
      <div class="archives" role="group" aria-label={tx().archiveWhich}>
        {#each Object.keys(SAMPLES) as id (id)}
          <button type="button" class="chip" class:on={archive === id} aria-pressed={archive === id} onclick={() => (archive = id)}>{tx().archiveNames[id]}</button>
        {/each}
      </div>
      <p class="muted">{tx().archiveMore}</p>
      <ol>
        {#each tx().archiveSteps[archive] as step, i (i)}<li>{withKeys(step)}</li>{/each}
      </ol>
      <img src={SAMPLES[archive]} alt={tx().archiveSample} />
    </section>
    <section class="paste">
      <label>{tx().archivePaste}
        <!-- svelte-ignore a11y_autofocus -->
        <textarea rows="5" bind:value={text} placeholder={tx().archivePlaceholder} spellcheck="false" autofocus></textarea>
      </label>
      <p class="muted">🔒 {tx().archiveLocal}</p>
      <div aria-live="polite">
        {#if error}
          <p class="error">{error}</p>
        {:else if unknown}
          <p class="warn">{tx().archiveUnknown}</p>
        {:else if record}
          {#if existing}
            <p class="warn existing">{tx().archiveExisting(sourceLabel(existing))}
              <button type="button" onclick={() => takeExisting(existing.id)}>{tx().archiveUseExisting}</button></p>
          {/if}
          <h3>{tx().archiveFound}</h3>
          <dl>
            {#each rows as r (r.label)}
              <dt>{r.label}</dt>
              <dd>
                {#if r.kept}{r.kept} <span class="muted">({tx().archiveKept})</span>{:else}{r.value}{/if}
              </dd>
            {/each}
          </dl>
          {#if noPlaces}<p class="warn">{tx().archiveNoPlaces}</p>{/if}
          {#if noEnd}<p class="warn">{tx().archiveNoEnd}</p>{/if}
        {/if}
      </div>
    </section>
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
    <button class="primary" disabled={!merged} onclick={fill}>{tx().archiveFill}</button>
  {/snippet}
</Modal>

<style>
  .layout { display: grid; grid-template-columns: 1fr 1fr; gap: 1.2rem; }
  @media (max-width: 45rem) { .layout { grid-template-columns: 1fr; } }
  .guide, .paste { min-width: 0; }
  .archives { display: flex; gap: 0.35rem; flex-wrap: wrap; }
  .chip { border-radius: 1rem; padding: 0.2rem 0.8rem; font-size: 0.85rem; }
  .chip.on { background: var(--accent); color: var(--accent-fg, #fff); border-color: var(--accent); }
  .muted { color: var(--muted); font-size: 0.8rem; margin: 0.3rem 0; }
  ol { margin: 0.5rem 0; padding-left: 1.3rem; font-size: 0.9rem; }
  li { margin-bottom: 0.3rem; }
  img { display: block; max-width: 100%; max-height: 17rem; border: 1px solid var(--border); border-radius: 0.4rem; }
  label { display: flex; flex-direction: column; gap: 0.15rem; font-size: 0.85rem; color: var(--muted); }
  textarea { color: var(--ink); font-size: 0.85rem; resize: vertical; }
  textarea::placeholder { color: var(--muted); opacity: 0.6; font-style: italic; }
  h3 { margin: 0.6rem 0 0.3rem; font-size: 0.95rem; }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.25rem 0.8rem; margin: 0; font-size: 0.9rem; }
  dt { color: var(--muted); }
  dd { margin: 0; overflow-wrap: anywhere; }
  .warn { margin: 0.5rem 0; padding: 0.4rem 0.6rem; border: 1px solid var(--accent); border-radius: 0.4rem; font-size: 0.88rem; }
  .existing button { margin-left: 0.4rem; }
  .error { color: var(--danger); }
</style>
