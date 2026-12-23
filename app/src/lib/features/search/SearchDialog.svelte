<script lang="ts">
  import { t } from "$lib/i18n";
  // Rozšířené hledání (v Ancestry 1 „Hledat“): slova ve zvolených polích nebo data událostí.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Panel from "$lib/Panel.svelte";
  import { displayName, lifespan } from "$lib/labels";
  import type { FeatureProps } from "../types";
  import { ALL_TEXT_FIELDS, DATE_FIELDS, TEXT_FIELDS, errorText, fieldLabel, type SearchResult } from "./api";
  import { tx } from "./texts";
  import { last } from "./state.svelte";
  import { openPersonMenu } from "$lib/personMenu.svelte";

  let { app, onclose }: FeatureProps = $props();
  let error = $state("");
  let busy = $state(false);

  // výsledky z dřívějška platí jen pro nezměněný rodokmen
  untrack(() => {
    if (last.version !== app.version) last.result = null;
  });

  // v úzkém sloupci se po hledání volby polí sbalí, aby byly vidět výsledky
  let showFields = $state(!last.result && !last.run);
  const fieldNames = $derived(last.fields.map(fieldLabel).join(", "));

  async function run() {
    error = "";
    busy = true;
    try {
      last.result =
        last.tab === "text"
          ? await invoke<SearchResult>("search_text", {
              query: { text: last.text, fields: last.fields, place_hierarchy: last.placeHierarchy },
            })
          : await invoke<SearchResult>("search_dates", {
              query: { fields: last.dateFields, mode: last.mode, from: last.from, to: last.to },
            });
      last.version = app.version;
      showFields = false;
    } catch (e) {
      error = errorText(e);
      last.result = null;
    } finally {
      busy = false;
    }
  }

  // hledání připravené z rychlého skoku (i když už je tento přehled otevřený)
  $effect(() => {
    if (!last.run) return;
    last.run = false;
    untrack(run);
  });

  // přehled zůstává v levém sloupci, vpravo se jen ukáže karta
  function open(id: number) {
    app.go(id);
  }
</script>

<Panel title={tx().title} {onclose}>
  <div class="tabs">
    <button class:on={last.tab === "text"} onclick={() => ((last.tab = "text"), (last.result = null))}>{tx().tabText}</button>
    <button class:on={last.tab === "date"} onclick={() => ((last.tab = "date"), (last.result = null))}>{tx().tabDate}</button>
  </div>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      run();
    }}
  >
    {#if last.tab === "text"}
      <div class="row">
        <!-- svelte-ignore a11y_autofocus -->
        <input class="grow" type="search" bind:value={last.text} placeholder={tx().textPlaceholder} aria-label={tx().textLabel} autofocus />
        <button class="primary" type="submit" disabled={busy}>{tx().search}</button>
      </div>
      <details class="where" bind:open={showFields}>
      <summary>{tx().searchIn} <span class="muted">{fieldNames || "—"}</span></summary>
      <div class="fields">
        {#each TEXT_FIELDS as g}
          <fieldset>
            <legend>{tx().groups[g.group]}</legend>
            {#each g.fields as f}
              <label><input type="checkbox" bind:group={last.fields} value={f} /> {fieldLabel(f)}</label>
            {/each}
          </fieldset>
        {/each}
      </div>
      <p class="muted small">
        {tx().textHint}
        <button type="button" class="link" onclick={() => (last.fields = [...ALL_TEXT_FIELDS])}>{tx().selectAll}</button>
        <button type="button" class="link" onclick={() => (last.fields = [])}>{tx().selectNone}</button>
      </p>
      <label class="small" title={tx().placeHierarchyHint}>
        <input type="checkbox" bind:checked={last.placeHierarchy} />
        {tx().placeHierarchy}
      </label>
      </details>
    {:else}
      <div class="row">
        <select bind:value={last.mode} aria-label={tx().modeLabel}>
          <option value="exact">{tx().exact}</option>
          <option value="between">{tx().between}</option>
          <option value="after">{tx().after}</option>
          <option value="before">{tx().before}</option>
        </select>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={last.from} placeholder={tx().datePlaceholder} aria-label={tx().date} autofocus />
        {#if last.mode === "between"}
          <span>–</span>
          <input bind:value={last.to} placeholder={tx().to} aria-label={tx().dateTo} />
        {/if}
        <button class="primary" type="submit" disabled={busy}>{tx().search}</button>
      </div>
      <div class="row wrap">
        {#each DATE_FIELDS as f}
          <label><input type="checkbox" bind:group={last.dateFields} value={f} /> {fieldLabel(f)}</label>
        {/each}
      </div>
      <p class="muted small">{tx().dateHint}</p>
    {/if}
  </form>

  {#if error}<p class="error">{error}</p>{/if}

  {#if last.result}
    <h3>
      {tx().found(last.result.total)}
      {#if last.result.total > last.result.hits.length}<span class="muted small">{tx().shownFirst(last.result.hits.length)}</span>{/if}
    </h3>
    <ul class="hits">
      {#each last.result.hits as h (h.person.id)}
        <li>
          <button onclick={() => open(h.person.id)} oncontextmenu={(e) => openPersonMenu(e, h.person.id)} title={tx().showCard}>
            <span class="sex {h.person.sex}"></span>
            <span class="name">{displayName(h.person)}</span>
            <span class="muted small">{lifespan(h.person)}</span>
            <span class="matches small">
              {#each h.matches as m}<span><em>{fieldLabel(m.field)}:</em> {m.value}</span>{/each}
            </span>
          </button>
        </li>
      {:else}
        <li class="muted">{tx().noMatch}</li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Panel>

<style>
  .tabs { display: flex; gap: 0.25rem; margin-bottom: 0.75rem; }
  .tabs button.on { background: color-mix(in srgb, var(--accent) 18%, var(--panel)); font-weight: 600; }
  .row { display: flex; gap: 0.5rem; align-items: center; margin-bottom: 0.6rem; }
  .row.wrap { flex-wrap: wrap; gap: 0.4rem 1rem; }
  .grow { flex: 1; }
  .fields { display: grid; grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr)); gap: 0.5rem; }
  fieldset { border: 1px solid var(--border); border-radius: 0.4rem; padding: 0.3rem 0.6rem 0.5rem; margin: 0; display: flex; flex-direction: column; gap: 0.15rem; }
  legend { color: var(--muted); font-size: 0.8rem; }
  label { font-size: 0.9rem; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .link { border: none; background: transparent; text-decoration: underline; color: inherit; padding: 0 0.3rem; }
  .error { color: var(--danger); }
  h3 { font-size: 0.95rem; margin: 1rem 0 0.4rem; }
  .hits { list-style: none; margin: 0; padding: 0; max-height: 22rem; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  .hits li.muted { padding: 0.5rem; }
  .hits button {
    width: 100%; text-align: left; border: none; border-radius: 0; background: transparent; padding: 0.35rem 0.6rem;
    display: grid; grid-template-columns: 0.6rem auto 1fr; column-gap: 0.5rem; align-items: baseline;
  }
  .hits button:hover { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .matches { grid-column: 2 / 4; display: flex; flex-wrap: wrap; gap: 0 1rem; color: var(--muted); }
  .matches em { font-style: normal; }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); align-self: center; }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .where > summary { cursor: pointer; margin: 0.3rem 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
