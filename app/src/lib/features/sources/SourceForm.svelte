<script lang="ts">
  // Údaje pramene: název, původce, archiv, signatura, odkaz a poznámka. Pod nimi rozsah:
  // co v knize je (narození, oddaní, zemřelí), období a obce. Rozsah se u nového pramene
  // doplní z názvu („Matrika N 1784–1830, Mirotice“), u citovaného ho jde převzít z citací.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { tx } from "./texts";
  import OpenLink from "./OpenLink.svelte";
  import { SCOPE_KINDS, isEmptyScope, scopeText, type SourceData, type SourceScope } from "./state.svelte";

  let {
    data = $bindable(),
    inferred = null,
  }: {
    data: SourceData;
    /** Rozsah odhadnutý z citací (jen u existujícího pramene). */
    inferred?: SourceScope | null;
  } = $props();

  /** Rozsah se doplňuje z názvu, dokud ho uživatel sám nezmění. */
  let auto = $state(untrack(() => isEmptyScope(data.scope)));
  let guessed = $state(false);
  let placesText = $state(untrack(() => data.scope.places.join(", ")));

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const title = data.title;
    if (!untrack(() => auto)) return;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      try {
        const scope = await invoke<SourceScope>("source_guess_scope", { title });
        if (!auto) return;
        data.scope = scope;
        placesText = scope.places.join(", ");
        guessed = !isEmptyScope(scope);
      } catch {
        /* odhad je jen pomoc */
      }
    }, 250);
    return () => clearTimeout(timer);
  });

  function touched() {
    auto = false;
    guessed = false;
  }

  function toggleKind(k: string) {
    touched();
    const kinds = data.scope.kinds.includes(k) ? data.scope.kinds.filter((x) => x !== k) : [...data.scope.kinds, k];
    data.scope.kinds = SCOPE_KINDS.filter((x) => kinds.includes(x));
  }

  function year(value: string): number | null {
    const n = parseInt(value, 10);
    return Number.isFinite(n) ? n : null;
  }

  function setPlaces(value: string) {
    touched();
    placesText = value;
    data.scope.places = value.split(/[,;\n]/).map((p) => p.trim()).filter(Boolean);
  }

  function useInferred() {
    if (!inferred) return;
    touched();
    data.scope = $state.snapshot(inferred);
    placesText = inferred.places.join(", ");
  }
</script>

<div class="form">
  <label>{tx().sourceTitle}
    <!-- svelte-ignore a11y_autofocus -->
    <input bind:value={data.title} placeholder={tx().titlePlaceholder} autofocus />
  </label>
  <label>{tx().author}<input bind:value={data.author} placeholder={tx().authorPlaceholder} /></label>
  <div class="two">
    <label>{tx().repository}<input bind:value={data.repository} placeholder={tx().repositoryPlaceholder} list="source-repos" /></label>
    <label>{tx().callNumber}<input bind:value={data.call_number} /></label>
  </div>
  <label>{tx().url}<span class="url"><input bind:value={data.url} placeholder="https://…" /><OpenLink url={data.url} /></span></label>
  <label>{tx().note}<textarea rows="2" bind:value={data.note}></textarea></label>

  <fieldset class="scope" class:guessed>
    <legend>{tx().scopeLegend}</legend>
    <div class="kinds">
      {#each SCOPE_KINDS as k (k)}
        <button
          type="button"
          class="chip"
          class:on={data.scope.kinds.includes(k)}
          aria-pressed={data.scope.kinds.includes(k)}
          onclick={() => toggleKind(k)}
        ><b>{tx().kindShort[k]}</b> {tx().kindName[k]}</button>
      {/each}
    </div>
    <div class="period">
      <label>{tx().period}
        <span class="years">
          <input type="number" min="1000" max="2100" placeholder={tx().periodFrom} value={data.scope.from ?? ""} oninput={(e) => { touched(); data.scope.from = year(e.currentTarget.value); }} />
          –
          <input type="number" min="1000" max="2100" placeholder={tx().periodTo} value={data.scope.to ?? ""} oninput={(e) => { touched(); data.scope.to = year(e.currentTarget.value); }} />
        </span>
      </label>
      <label class="places">{tx().places}
        <input value={placesText} placeholder={tx().placesPlaceholder} list="places" oninput={(e) => setPlaces(e.currentTarget.value)} />
      </label>
    </div>
    {#if guessed}
      <p class="hint">✨ {tx().guessed}</p>
    {:else if inferred && !isEmptyScope(inferred) && JSON.stringify(inferred) !== JSON.stringify($state.snapshot(data.scope))}
      <p class="hint">{tx().fromCitations(scopeText(inferred))} <button type="button" class="link" onclick={useInferred}>{tx().useInferred}</button></p>
    {:else}
      <p class="muted">{tx().scopeHint}</p>
    {/if}
  </fieldset>
</div>

<style>
  .form { display: flex; flex-direction: column; gap: 0.5rem; }
  label { display: flex; flex-direction: column; gap: 0.15rem; font-size: 0.85rem; color: var(--muted); }
  input, textarea { color: var(--fg); font-size: 0.95rem; }
  /* nápověda v prázdném políčku se nesmí plést s vyplněnou hodnotou */
  input::placeholder, textarea::placeholder { color: var(--muted); opacity: 0.6; font-style: italic; }
  .url { display: flex; align-items: center; gap: 0.25rem; }
  .url input { flex: 1; min-width: 0; }
  .two { display: grid; grid-template-columns: 2fr 1fr; gap: 0.5rem; }
  .scope { border: 1px solid var(--border); border-radius: 0.4rem; padding: 0.4rem 0.6rem 0.5rem; margin: 0.2rem 0 0; display: flex; flex-direction: column; gap: 0.4rem; }
  .scope.guessed { border-color: var(--accent); }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  .kinds { display: flex; gap: 0.35rem; flex-wrap: wrap; }
  .chip { border-radius: 1rem; padding: 0.15rem 0.7rem; font-size: 0.85rem; }
  .chip.on { background: var(--accent); color: var(--accent-fg, #fff); border-color: var(--accent); }
  .period { display: grid; grid-template-columns: auto 1fr; gap: 0.6rem; }
  .years { display: flex; align-items: center; gap: 0.3rem; color: var(--muted); }
  .years input { width: 6.5rem; }
  .hint, .muted { margin: 0; font-size: 0.8rem; }
  .hint { color: var(--fg); }
  .muted { color: var(--muted); }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.8rem; }
</style>
