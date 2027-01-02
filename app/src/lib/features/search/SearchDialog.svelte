<script lang="ts">
  // Podrobné hledání: slova ve všech údajích a léta událostí, výsledky se ukazují při psaní.
  // Filtry s počty nález zúží na jeden údaj; s nalezenými osobami jde rovnou pracovat dál.
  import { t } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import ContextMenu from "$lib/ContextMenu.svelte";
  import Icon from "$lib/Icon.svelte";
  import Panel from "$lib/Panel.svelte";
  import { displayName, eventLabel, lifespan } from "$lib/labels";
  import { highlight, searchWords } from "$lib/peopleList";
  import { openPersonMenu } from "$lib/personMenu.svelte";
  import type { Edited } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { YEAR_EVENTS, errorText, fieldLabel, type SearchResult, type TextField } from "./api";
  import { handOver } from "./handOver";
  import { PAGE, found, last } from "./state.svelte";
  import { tx } from "./texts";

  let { app, onclose }: FeatureProps = $props();
  let error = $state("");

  // ── Hledání při psaní ──

  /** Po kolika ms bez psaní se hledá. */
  const PAUSE = 180;
  /** Rozepsaný letopočet („18“) ještě není rok. */
  const year = (s: string) => (/^\d{1,3}$/.test(s.trim()) ? "" : s.trim());
  const query = $derived({
    text: last.text.trim(),
    from: year(last.from),
    to: year(last.to),
    event: last.event || null,
    field: last.field,
    place_hierarchy: last.placeHierarchy,
    limit: last.limit,
  });
  const empty = $derived(!query.text && !query.from && !query.to);
  const key = $derived(JSON.stringify([app.version, query]));
  const result = $derived(empty ? null : (found.value?.result ?? null));

  let seq = 0;
  const nextSeq = () => (seq = Math.max(seq + 1, Date.now()));

  $effect(() => {
    const [k, q] = [key, query];
    if (empty) {
      found.value = null;
      error = "";
      return;
    }
    // starší hledání, které ještě běží, už výsledek nezmění
    nextSeq();
    if (found.value?.key === k) return;
    const timer = setTimeout(async () => {
      const mine = nextSeq();
      try {
        const r = await invoke<SearchResult | null>("detail_search", { seq: mine, query: q });
        if (!r || mine !== seq) return;
        error = "";
        // po změně slov už ve zvoleném údaji nic není: hledá se zase všude
        if (q.field && !r.ids.length && r.everywhere) last.field = null;
        else found.value = { key: k, result: r };
      } catch (e) {
        if (mine !== seq) return;
        error = errorText(e);
        found.value = null;
      }
    }, PAUSE);
    return () => clearTimeout(timer);
  });
  // zavřené okno běžící hledání přeruší
  onDestroy(() => void invoke("detail_search", { seq: nextSeq(), query: null }).catch(() => null));

  function edited() {
    last.limit = PAGE;
  }

  // ── Filtry ──

  const FIELDS = 7;
  let allFields = $state(false);
  const fields = $derived.by(() => {
    const counts = result?.counts ?? [];
    if (allFields || counts.length <= FIELDS + 1) return counts;
    return counts.filter(([f], i) => i < FIELDS || f === last.field);
  });
  const hiddenFields = $derived((result?.counts.length ?? 0) - fields.length);

  function pick(field: TextField | null) {
    last.field = last.field === field ? null : field;
    last.limit = PAGE;
  }

  // ── Výsledky ──

  const words = $derived(searchWords(last.text));
  const lower = (s: string) => s.charAt(0).toLocaleLowerCase() + s.slice(1);
  let options = $state(false);

  // ── Co s nálezem ──

  let menu = $state<{ x: number; y: number } | null>(null);
  let groupName = $state<string | null>(null);
  const ids = $derived(result?.ids ?? []);

  function openMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: r.left, y: r.bottom + 2 };
  }
  function passTo(feature: string) {
    handOver([...ids]);
    app.openFeature(feature);
  }
  async function createGroup() {
    const name = groupName?.trim();
    if (!name) return;
    error = "";
    try {
      const edited = await invoke<Edited<number>>("create_group_with", { name, persons: ids });
      app.applyEdited(edited as Edited<unknown>);
      app.notify(tx().groupCreated(name));
      groupName = null;
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

{#snippet hl(text: string)}{#each highlight(text, words) as piece, i (i)}{#if piece.hit}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}{/snippet}

<Panel title={tx().title} {onclose}>
  <div class="what">
    <span class="glass"><Icon name="search" /></span>
    <!-- svelte-ignore a11y_autofocus -->
    <input bind:value={last.text} oninput={edited} placeholder={tx().textPlaceholder} aria-label={tx().textLabel} spellcheck="false" autocomplete="off" autofocus />
    {#if last.text}<button class="clear" onclick={() => ((last.text = ""), edited())} title={tx().clear} aria-label={tx().clear}>✕</button>{/if}
  </div>
  <div class="years">
    <span class="muted">{tx().inYears}</span>
    <input bind:value={last.from} oninput={edited} placeholder={last.to ? "" : "1840"} aria-label={tx().from} />
    <span>–</span>
    <input bind:value={last.to} oninput={edited} placeholder={last.from ? "" : "1860"} aria-label={tx().to} />
    <select bind:value={last.event} onchange={edited} aria-label={tx().eventLabel}>
      <option value="">{tx().anyEvent}</option>
      {#each YEAR_EVENTS as kind (kind)}<option value={kind}>{lower(eventLabel(kind))}</option>{/each}
    </select>
  </div>

  {#if options}
    <label class="option">
      <input type="checkbox" bind:checked={last.placeHierarchy} />
      <span>{tx().placeHierarchy}<br /><span class="muted small">{tx().placeHierarchyHint}</span></span>
    </label>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if empty}
    <p class="muted intro">{tx().intro}</p>
    <p class="muted intro">{tx().introYears}</p>
  {:else if result}
    {#if result.counts.length}
      <div class="chips">
        <button class:on={!last.field} aria-pressed={!last.field} onclick={() => pick(null)}>{tx().everywhere} <small>{result.everywhere}</small></button>
        {#each fields as [f, n] (f)}
          <button class:on={last.field === f} aria-pressed={last.field === f} data-field={f} onclick={() => pick(f)}>{fieldLabel(f)} <small>{n}</small></button>
        {/each}
        {#if hiddenFields > 0}<button class="more" onclick={() => (allFields = true)}>{tx().moreFields(hiddenFields)}</button>
        {:else if allFields && result.counts.length > FIELDS + 1}<button class="more" onclick={() => (allFields = false)}>{tx().lessFields}</button>{/if}
      </div>
    {/if}
    <div class="count">
      <strong aria-live="polite">{tx().people(ids.length)}</strong>
      {#if ids.length}<button onclick={openMenu} aria-haspopup="menu" aria-expanded={!!menu}>{tx().actions} ▾</button>{/if}
    </div>
    {#if groupName !== null}
      <form class="group" onsubmit={(e) => (e.preventDefault(), createGroup())}>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={groupName} aria-label={tx().groupName} placeholder={tx().groupName} autofocus
          onkeydown={(e) => { if (e.key === "Escape") { e.preventDefault(); groupName = null; } }} />
        <button class="primary" type="submit" disabled={!groupName.trim()}>{tx().createGroup}</button>
        <button type="button" onclick={() => (groupName = null)}>{t().common.cancel}</button>
      </form>
    {/if}
    {#if ids.length}
      <ul class="hits">
        {#each result.hits as h (h.person.id)}
          <li>
            <button class:on={app.selected === h.person.id} onclick={() => app.go(h.person.id)} oncontextmenu={(e) => openPersonMenu(e, h.person.id)} title={tx().showCard}>
              <span class="sex {h.person.sex}"></span>
              <span class="name">{@render hl(displayName(h.person))}</span>
              <span class="muted small life">{lifespan(h.person)}</span>
              {#each h.matches as m, i (i)}<span class="match"><em>{fieldLabel(m.field)}:</em> {@render hl(m.value)}</span>{/each}
              {#if h.years.length}<span class="match"><em>{tx().during} {h.years.map((y) => `${lower(eventLabel(y.field))} ${y.value}`).join(", ")}</em></span>{/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if result.hits.length < ids.length}
        <p class="next"><button onclick={() => (last.limit += PAGE)}>{tx().showMore}</button></p>
      {/if}
    {:else}
      <p class="muted">{tx().noMatch}</p>
    {/if}
  {/if}

  {#snippet footer()}
    <button class="link" aria-expanded={options} onclick={() => (options = !options)}><Icon name="settings" /> {tx().options}</button>
    <span class="space"></span>
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Panel>

{#if menu}
  <ContextMenu
    x={menu.x}
    y={menu.y}
    items={[
      { label: tx().toGroup, action: () => (groupName = last.text.trim()) },
      { label: tx().toBulk, action: () => passTo("bulk") },
      { label: tx().toTable, action: () => passTo("table-export") },
    ]}
    onclose={() => (menu = null)}
  />
{/if}

<style>
  .what { position: relative; display: flex; }
  .what input { flex: 1; min-width: 0; font-size: 1.05rem; padding: 0.5rem 2.1rem 0.5rem 2.2rem; }
  .glass { position: absolute; left: 0.65rem; top: 0; bottom: 0; display: flex; align-items: center; color: var(--muted); pointer-events: none; }
  .clear { position: absolute; right: 0.3rem; top: 0; bottom: 0; border: none; background: transparent; color: var(--muted); padding: 0 0.5rem; }
  .years { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; margin: 0.6rem 0; }
  .years input { width: 4.4rem; }
  .years select { margin-left: auto; max-width: 12rem; }
  .option { display: flex; gap: 0.45rem; align-items: baseline; font-size: 0.9rem; margin: 0.5rem 0; padding: 0.5rem 0.6rem; background: var(--panel-2); border-radius: 0.4rem; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .intro { margin: 0.7rem 0 0; font-size: 0.9rem; line-height: 1.45; }
  .error { color: var(--danger); font-size: 0.9rem; margin: 0.4rem 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.35rem; margin: 0.2rem 0 0.6rem; }
  .chips button { border-radius: 1rem; padding: 0.15rem 0.65rem; font-size: 0.87rem; }
  .chips small { opacity: 0.7; font-size: 0.8rem; }
  .chips .on { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); }
  .chips .more { border-color: transparent; background: transparent; color: var(--accent); }
  .count { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; margin: 0.4rem 0; min-height: 2rem; }
  .group { display: flex; flex-wrap: wrap; gap: 0.4rem; margin: 0 0 0.6rem; }
  .group input { flex: 1; min-width: 9rem; }
  .hits { list-style: none; margin: 0 -0.75rem; padding: 0; border-top: 1px solid var(--border); }
  .hits li { border-bottom: 1px solid var(--border); }
  .hits button {
    width: 100%; text-align: left; border: none; border-radius: 0; background: transparent; padding: 0.45rem 0.75rem;
    display: grid; grid-template-columns: 0.6rem 1fr auto; column-gap: 0.5rem; align-items: baseline;
  }
  .hits button:hover { background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .hits button.on { background: color-mix(in srgb, var(--accent) 15%, transparent); }
  .name { font-weight: 600; }
  .life { white-space: nowrap; }
  .match { grid-column: 2 / 4; font-size: 0.87rem; line-height: 1.4; overflow-wrap: anywhere; }
  .match em { font-style: normal; color: var(--muted); }
  mark { background: color-mix(in srgb, var(--accent) 25%, transparent); color: inherit; border-radius: 2px; }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); align-self: center; }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .next { text-align: center; margin: 0.7rem 0 0; }
  .link { border: none; background: transparent; color: var(--accent); padding-left: 0; display: inline-flex; gap: 0.35rem; align-items: center; }
  .space { flex: 1; }
</style>
