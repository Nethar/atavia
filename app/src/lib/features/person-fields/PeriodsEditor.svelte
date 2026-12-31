<script lang="ts">
  import { tx } from "./texts";
  // Seznam období jednoho druhu (bydliště, vzdělání, povolání): text, datum, hlavní
  // položka, ruční pořadí, přidání a odebrání. Datum je jedno pole (z matriky bývá znám jen
  // jeden rok); tlačítkem „od–do“ se rozdělí na začátek a konec období.
  import { emptyEvent, unverifiedState } from "../../edit";
  import DateField from "../date-input/DateField.svelte";
  import VerifyNote from "../unverified/VerifyNote.svelte";
  import MapPin from "../places/MapPin.svelte";
  import { tick } from "svelte";
  import { rowKeys } from "../../rowKeys";
  import type { EventData, Warning } from "../../types";
  import { eventPlace } from "../../eventOrder";
  import RecordRows from "../sources/RecordRows.svelte";
  import NoteField from "../../NoteField.svelte";
  import { headLine, noteLines, withHead, withNote } from "../../eventDetails";
  import { detailLabel } from "../../labels";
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

  /** Řádky s poznámkou otevřenou odkazem „+ poznámka“, dokud je prázdná (vyplněná je vidět vždy). */
  let noted = $state(new Set<number>());
  const hasNote = (i: number) => events[i].description.includes("\n") || noted.has(i);
  async function addNote(i: number, button: HTMLElement) {
    const row = button.closest(".period");
    noted = new Set(noted).add(i);
    await tick();
    row?.querySelector<HTMLTextAreaElement>("[data-note] textarea")?.focus();
  }
  /** Po změně pořadí by prázdné políčko patřilo k jinému řádku. */
  const closeNotes = () => (noted = new Set());

  /** Šipky ← → chodí po tlačítkách řádku (hvězdička, od–do, prameny, pořadí, odebrání). */
  function toolKeys(e: KeyboardEvent & { currentTarget: HTMLElement }) {
    const step = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
    if (!step || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const tools = [...e.currentTarget.querySelectorAll<HTMLElement>("[data-tool]:not(:disabled)")];
    const at = tools.indexOf(e.target as HTMLElement);
    if (at < 0) return;
    e.preventDefault();
    tools[at + step]?.focus();
  }

  let focusNext: number | null = null;
  function add() {
    // hned na své místo, aby se řádek po uložení nepřesunul a neztratil kurzor
    closeNotes();
    const at = eventPlace(events, kind);
    events.splice(at, 0, emptyEvent(kind));
    focusNext = at;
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
    <div class="period" use:rowKeys onkeydown={toolKeys} role="presentation">
    <div class="row" class:primary={i === primary}>
      {#if rows.length > 1}
        <button
          type="button"
          class="prim star"
          tabindex="-1"
          data-tool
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
        bind:value={() => (main === "place" ? events[i].place : headLine(events[i].description)), (v) => (main === "place" ? (events[i].place = v) : (events[i].description = withHead(events[i].description, v)))}
        placeholder={tx().mainPlaceholder[kind]}
        list={mainList}
        use:focusOnMount={i}
      />
      {#if main === "place" && events[i].place.trim()}<MapPin place={events[i].place} />{/if}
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
        <button tabindex="-1" data-tool class="span on" title={tx().collapseTitle} aria-pressed="true" onclick={() => collapse(i)}>{tx().expand}</button>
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
        <button tabindex="-1" data-tool class="span" title={tx().expandTitle} aria-pressed="false" onclick={() => expand(i)}>{tx().expand}</button>
      {/if}
      {#if second === "place"}
        <input bind:value={events[i].place} placeholder={tx().secondPlaceholder[kind]} list="places" />
      {:else}
        <NoteField bind:value={events[i].description} placeholder={tx().secondPlaceholder[kind]} list="sg-desc-{kind}" />
      {/if}
      {#if second === "place" && events[i].place.trim()}<MapPin place={events[i].place} />{/if}
    </div>
    {#if second === "place" && hasNote(i)}
      <!-- poznámka k povolání nebo vzdělání -->
      <div class="row second" data-note>
        <NoteField bind:value={() => noteLines(events[i].description), (v) => (events[i].description = withNote(events[i].description, v))} placeholder={detailLabel("description")} />
      </div>
    {:else if second === "place" && events[i].description.trim()}
      <div class="second"><button class="link" data-add-note onclick={(ev) => addNote(i, ev.currentTarget)}>+ {detailLabel("description")}</button></div>
    {/if}
    {#if events[i].unverified}<div class="second"><VerifyNote bind:event={events[i]} /></div>{/if}
    <!-- na konci pořadí tabulátoru, na obrazovce vpravo od hlavního políčka; tabulátor zastaví jen
         na sponce, mezi ostatními tlačítky řádku se chodí šipkami ← → -->
    <div class="tools" role="toolbar" aria-label={tx().tools}>
      <button
        class="icon cite"
        data-tool
        class:on={citing.has(i)}
        title={tx().sources}
        aria-expanded={citing.has(i)}
        onclick={() => toggleCiting(i)}>📎{#if events[i].citations?.length}&nbsp;{events[i].citations.length}{/if}</button
      >
      <button class="icon" tabindex="-1" data-tool title={tx().moveUp} disabled={n === 0} onclick={() => { closeNotes(); move(events, i, -1); }}>▲</button>
      <button class="icon" tabindex="-1" data-tool title={tx().moveDown} disabled={n === rows.length - 1} onclick={() => { closeNotes(); move(events, i, 1); }}>▼</button>
      <button class="icon" tabindex="-1" data-tool data-row-remove title={tx().remove} onclick={() => { closeNotes(); events.splice(i, 1); }}>✕</button>
    </div>
    {#if citing.has(i) || events[i].citations?.length}
      <div class="second citations" data-record-zone>
        <RecordRows bind:citations={events[i].citations} event={i} />
      </div>
    {/if}
    {#each warnings.filter((w) => w.event === i) as w}
      <div class="row second warning">⚠ {w.message}</div>
    {/each}
    </div>
  {/each}
</div>

<style>
  .periods { display: flex; flex-direction: column; gap: 0.25rem; margin-bottom: 0.6rem; }
  .head { display: flex; align-items: baseline; gap: 0.75rem; }
  h4 { margin: 0; font-size: 0.85rem; font-weight: 600; }
  .period { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0.25rem 0.3rem; align-items: center; }
  .period > :global(*) { grid-column: 1 / -1; }
  .period > .row:first-child { grid-column: 1; grid-row: 1; }
  .period > .tools { grid-column: 2; grid-row: 1; display: flex; gap: 0.3rem; align-items: center; }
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
  .second input { flex: 1; }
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
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; }
</style>
