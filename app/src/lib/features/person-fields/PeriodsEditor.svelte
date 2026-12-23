<script lang="ts">
  import { tx } from "./texts";
  // Seznam období jednoho druhu (bydliště, vzdělání, povolání): text, datum, hlavní
  // položka, ruční pořadí, přidání a odebrání. Datum je jedno pole (z matriky bývá znám jen
  // jeden rok); tlačítkem „od–do“ se rozdělí na začátek a konec období.
  import { emptyEvent, unverifiedState } from "../../edit";
  import DateField from "../date-input/DateField.svelte";
  import VerifyNote from "../unverified/VerifyNote.svelte";
  import MapPin from "../places/MapPin.svelte";
  import type { EventData, Warning } from "../../types";
  import CitationsEditor from "../sources/CitationsEditor.svelte";
  import CitationImages from "../sources/CitationImages.svelte";
  import {
    MAIN_FIELD,
    indexesOf,
    isPeriod,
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

  /** Řádky rozšířené tlačítkem „od–do“ (ještě bez vyplněného období). */
  let expanded = $state(new Set<number>());
  /** Řádek, do jehož jednoho data se právě píše: na „od“ a „do“ se rozdělí až po odchodu z pole. */
  let typing = $state<number | null>(null);
  const periodMode = (i: number) => typing !== i && (expanded.has(i) || isPeriod(events[i].date));

  function expand(i: number) {
    const p = splitPeriod(events[i].date);
    events[i].date = joinPeriod(p.from, p.to);
    expanded = new Set(expanded).add(i);
  }

  /** Zpět na jedno datum: zůstane začátek (nebo konec, když začátek chybí). */
  function collapse(i: number) {
    const p = splitPeriod(events[i].date);
    events[i].date = p.from || p.to;
    const next = new Set(expanded);
    next.delete(i);
    expanded = next;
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
    {#if rows.length > 1}<span class="legend">{tx().primaryLegend}</span>{/if}
  </div>
  {#each rows as i, n (i)}
    {@const p = splitPeriod(events[i].date)}
    <div class="row" class:primary={i === primary}>
      {#if rows.length > 1}
        <button
          type="button"
          class="prim star"
          class:on={i === primary}
          title={tx().primaryTitle}
          aria-label={tx().primary}
          aria-pressed={i === primary}
          onclick={() => markPrimary(events, i)}>{i === primary ? "★" : "☆"}</button
        >
      {:else}
        <span class="prim"></span>
      {/if}
      <input
        class="main"
        bind:value={events[i][main]}
        placeholder={tx().mainPlaceholder[kind]}
        list={mainList}
        use:focusOnMount={i}
      />
      {#if main === "place" && events[i].place.trim()}<MapPin place={events[i].place} />{/if}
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
    <div class="row second dates">
      {#if periodMode(i)}
        <span class="date">
          <DateField
            bind:value={() => p.from, (v) => setPeriod(i, "from", v)}
            bind:unverified={() => unverifiedState(events[i]), (v) => (events[i].unverified = !!v)}
            placeholder={tx().from}
            label={tx().fromLabel}
            chips={false}
          />
        </span>
        <span class="dash">–</span>
        <span class="date">
          <DateField
            bind:value={() => p.to, (v) => setPeriod(i, "to", v)}
            bind:unverified={() => unverifiedState(events[i]), (v) => (events[i].unverified = !!v)}
            placeholder={tx().to}
            label={tx().toLabel}
            chips={false}
          />
        </span>
        <button class="span on" title={tx().collapseTitle} aria-pressed="true" onclick={() => collapse(i)}>{tx().expand}</button>
      {:else}
        <span class="date when" onfocusin={() => (typing = i)}>
          <DateField
            bind:value={events[i].date}
            bind:unverified={() => unverifiedState(events[i]), (v) => (events[i].unverified = !!v)}
            placeholder={tx().when}
            label={tx().whenLabel}
            onfocusout={() => (typing = null)}
          />
        </span>
        <button class="span" title={tx().expandTitle} aria-pressed="false" onclick={() => expand(i)}>{tx().expand}</button>
      {/if}
      <input bind:value={events[i][second]} placeholder={tx().secondPlaceholder[kind]} list={secondList} />
      {#if second === "place" && events[i].place.trim()}<MapPin place={events[i].place} />{/if}
    </div>
    {#if events[i].unverified}<div class="second"><VerifyNote bind:event={events[i]} /></div>{/if}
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
  .date { width: 6.6rem; flex: none; display: flex; }
  .when { width: 9rem; }
  .dash { color: var(--muted); }
  .span {
    flex: none;
    border: 1px solid var(--border);
    background: transparent;
    color: var(--muted);
    border-radius: 999px;
    padding: 0.05rem 0.5rem;
    font-size: 0.78rem;
    white-space: nowrap;
  }
  .span:hover,
  .span.on { color: var(--accent); border-color: var(--accent); }
  .span.on { font-weight: 600; }
  .second { margin-left: 1.6rem; margin-bottom: 0.3rem; }
  .second input { flex: 1; font-size: 0.85rem; }
  .prim { width: 1.3rem; flex: none; display: flex; justify-content: center; }
  .star { border: none; background: transparent; color: var(--muted); padding: 0; font-size: 1rem; line-height: 1; }
  .star.on { color: var(--accent); }
  .star:hover { color: var(--accent); }
  .legend { margin-left: auto; color: var(--muted); font-size: 0.78rem; }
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
