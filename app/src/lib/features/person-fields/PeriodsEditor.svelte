<script lang="ts">
  import { tx } from "./texts";
  // Seznam období jednoho druhu (bydliště, vzdělání, zaměstnání) jako v Ancestry 1:
  // text, od, do, hlavní položka, ruční pořadí, přidání a odebrání.
  import { emptyEvent } from "../../edit";
  import type { EventData, Warning } from "../../types";
  import CitationsEditor from "../sources/CitationsEditor.svelte";
  import CitationImages from "../sources/CitationImages.svelte";
  import {
    MAIN_FIELD,
    indexesOf,
    joinPeriod,
    markPrimary,
    move,
    primaryIndex,
    splitPeriod,
  } from "./periods";

  let {
    events = $bindable(),
    kind,
    warnings = [],
  }: { events: EventData[]; kind: string; warnings?: Warning[] } = $props();

  const rows = $derived(indexesOf(events, kind));
  const primary = $derived(primaryIndex(events, kind));
  const main = $derived(MAIN_FIELD[kind]);
  const second = $derived(main === "place" ? "description" : "place");
  const mainList = $derived(main === "place" ? "places" : `sg-desc-${kind}`);
  const secondList = $derived(second === "place" ? "places" : `sg-desc-${kind}`);

  function setPeriod(i: number, part: "from" | "to", value: string) {
    const p = splitPeriod(events[i].date);
    p[part] = value;
    events[i].date = joinPeriod(p.from, p.to);
  }

  /** Řádky s rozbalenými prameny (pořadí v seznamu událostí). */
  let citing = $state(new Set<number>());
  function toggleCiting(i: number) {
    const next = new Set(citing);
    if (next.has(i)) next.delete(i);
    else next.add(i);
    citing = next;
  }

  let focusNext: number | null = null;
  function add() {
    events.push(emptyEvent(kind));
    focusNext = events.length - 1;
  }

  function focusOnMount(node: HTMLInputElement, i: number) {
    if (focusNext === i) {
      node.focus();
      focusNext = null;
    }
  }
</script>

<div class="periods" data-kind={kind}>
  <div class="head">
    <h4>{tx().periods[kind]}</h4>
    <button class="link" onclick={add}>{tx().add}</button>
  </div>
  {#each rows as i, n (i)}
    {@const p = splitPeriod(events[i].date)}
    <div class="row" class:primary={i === primary}>
      <label class="prim" title={tx().primaryTitle}>
        <input
          type="radio"
          name="primary-{kind}"
          checked={i === primary}
          aria-label={tx().primary}
          onchange={() => markPrimary(events, i)}
        />
      </label>
      <input
        class="main"
        bind:value={events[i][main]}
        placeholder={tx().mainPlaceholder[kind]}
        list={mainList}
        use:focusOnMount={i}
      />
      <input
        class="date"
        value={p.from}
        placeholder={tx().from}
        aria-label={tx().fromLabel}
        oninput={(e) => setPeriod(i, "from", e.currentTarget.value)}
      />
      <input
        class="date"
        value={p.to}
        placeholder={tx().to}
        aria-label={tx().toLabel}
        oninput={(e) => setPeriod(i, "to", e.currentTarget.value)}
      />
      <button
        class="icon cite"
        class:on={citing.has(i)}
        title={tx().sources}
        aria-expanded={citing.has(i)}
        onclick={() => toggleCiting(i)}>📎{#if events[i].citations?.length}&nbsp;{events[i].citations.length}{/if}</button
      >
      <button class="icon" title={tx().moveUp} disabled={n === 0} onclick={() => move(events, i, -1)}>▲</button>
      <button class="icon" title={tx().moveDown} disabled={n === rows.length - 1} onclick={() => move(events, i, 1)}>▼</button>
      <button class="icon" title={tx().remove} onclick={() => events.splice(i, 1)}>✕</button>
    </div>
    <div class="row second">
      <input bind:value={events[i][second]} placeholder={tx().secondPlaceholder[kind]} list={secondList} />
    </div>
    {#if citing.has(i)}
      <div class="second citations">
        <CitationsEditor bind:citations={events[i].citations} />
      </div>
    {:else if events[i].citations?.some((c) => c.images?.length)}
      <div class="row second thumbs">
        <CitationImages images={events[i].citations.flatMap((c) => c.images ?? [])} onerror={() => {}} />
      </div>
    {/if}
    {#each warnings.filter((w) => w.event === i) as w}
      <div class="row second warning">⚠ {w.message}</div>
    {/each}
  {/each}
</div>

<style>
  .periods { display: flex; flex-direction: column; gap: 0.25rem; margin-bottom: 0.6rem; }
  .head { display: flex; align-items: baseline; gap: 0.75rem; }
  h4 { margin: 0; font-size: 0.85rem; font-weight: 600; }
  .row { display: flex; gap: 0.3rem; align-items: center; }
  .row > input { min-width: 0; }
  .main { flex: 2; }
  .date { width: 6.5rem; flex: none; }
  .second { margin-left: 1.6rem; margin-bottom: 0.3rem; }
  .second input { flex: 1; font-size: 0.85rem; }
  .prim { width: 1.3rem; display: flex; justify-content: center; }
  .primary .main { font-weight: 600; }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.3rem; }
  .icon:disabled { opacity: 0.3; }
  .warning { color: #9a6700; font-size: 0.85rem; }
  .cite { font-size: 0.8rem; white-space: nowrap; }
  .cite.on { color: var(--accent); }
  .citations { display: flex; flex-direction: column; gap: 0.3rem; }
  .thumbs { flex-wrap: wrap; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; }
</style>
