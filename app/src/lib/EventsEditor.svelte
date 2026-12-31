<script lang="ts">
  import { enterNext } from "./enterNext";
  import { rowKeys } from "./rowKeys";
  import { weekdayOf } from "./weekday";
  import { t } from "$lib/i18n";
  // Seznam událostí ve formuláři: druh, datum, místo, poznámka a doplňující údaje.
  import { emptyEvent, unverifiedState } from "./edit";
  import DateField from "./features/date-input/DateField.svelte";
  import RecordRows from "./features/sources/RecordRows.svelte";
  import RecordThumb from "./features/sources/RecordThumb.svelte";
  import PersonLink from "./features/sources/PersonLink.svelte";
  import { tick, untrack } from "svelte";
  import { detailPlace, filledDetails, headLine, isBlank, noteLines, prepareDetails, withHead, withNote } from "./eventDetails";
  import NoteField from "./NoteField.svelte";
  import { byDate, datedOrder, eventPlace } from "./eventOrder";
  import { invoke } from "@tauri-apps/api/core";
  import { EVENT_DETAILS, SINGLE_EVENT_KINDS, detailLabel, eventLabel } from "./labels";
  import type { EventData, Warning } from "./types";
  import { MAIN_FIELD } from "./features/person-fields/periods";
  import { preparedFields } from "./features/card-edit/prefs.svelte";
  import MapPin from "./features/places/MapPin.svelte";
  import VerifyMark from "./features/unverified/VerifyMark.svelte";
  import VerifyNote from "./features/unverified/VerifyNote.svelte";
  import { tx as periodsTx } from "./features/person-fields/texts";

  let {
    events = $bindable(),
    kinds,
    warnings = [],
    exclude = [],
    collapsible = false,
    living = false,
    opened = [],
    offerLinks = false,
  }: {
    events: EventData[];
    kinds: string[];
    warnings?: Warning[];
    /** Druhy upravované jinde (období bydliště, vzdělání a povolání). */
    exclude?: readonly string[];
    /** Karta osoby: každá událost jeden řádek (druh · datum · místo), klik ji rozbalí. */
    collapsible?: boolean;
    /** Žijící osoba: prázdné úmrtí v řádku ukáže „žije“ místo „doplnit“. */
    living?: boolean;
    /** Druhy událostí rozbalené hned po otevření. */
    opened?: readonly string[];
    /** Nová osoba: úmrtí (dohledává se většinou později) a u rodičů a partnera i křest se otevřou až odkazem. */
    offerLinks?: boolean;
  } = $props();

  let adding = $state("");
  /** Druhy v nabídce: bez upravovaných jinde a bez těch, které mohou být jen jednou a už tu jsou. */
  const addable = $derived(
    kinds.filter((k) => !exclude.includes(k) && !(SINGLE_EVENT_KINDS.includes(k) && events.some((e, i) => e.kind === k && !isHidden(i)))),
  );
  /** Pořadí události mezi zobrazenými: období přidané jinde ho nezmění. */
  const shown = (i: number) => events.slice(0, i).filter((e) => !exclude.includes(e.kind)).length;
  /** Rozbalené události (podle `shown`). */
  let open = $state(new Set<number>(untrack(() => events.flatMap((e, i) => (opened.includes(e.kind) || (opened.includes("birth") && isReady(e)) ? [shown(i)] : [])))));
  /** Události s poznámkou (`description`) otevřenou odkazem „+ poznámka“ nebo právě upravovaným (podle `shown`). */
  let described = $state(new Set<number>());
  /** Vlastní událost, jejíž název se právě píše (podle `shown`). */
  let naming = $state<number | null>(null);
  /** Druh z nabídky má pevný název. Vlastní název, který se při psaní na chvíli shoduje s kódem
   *  druhu (anglicky „census 1921“), zůstane políčkem, dokud z něj kurzor neodejde. */
  const isListed = (e: EventData, i: number) => kinds.includes(e.kind) && naming !== shown(i);
  /** Poznámka se ukazuje vyplněná, nebo když ji uživatel otevřel. U vlastní události je to hlavní
   *  údaj (nic jiného než datum a místo nemá), proto je u ní vidět vždy. */
  const hasDescription = (e: EventData, i: number) => !!e.description.trim() || described.has(shown(i)) || !isListed(e, i);
  /** Přečísluje rozbalené události a otevřené poznámky po změně pořadí (null = událost zmizela). */
  function renumber(to: (n: number) => number | null) {
    const move = (set: Set<number>) => new Set([...set].map(to).filter((n) => n !== null));
    open = move(open);
    described = move(described);
  }
  const isOpen = (i: number) => !collapsible || open.has(shown(i)) || warnings.some((w) => w.event === i);
  /** Připravený, ještě nevyplněný křest: otevírá a zavírá se spolu s narozením. */
  function isReady(e: EventData): boolean {
    return e.kind === "baptism" && isBlank(e);
  }
  /** Připravený křest se na kartě neukazuje, dokud je narození sbalené. */
  const isHidden = (i: number) =>
    collapsible && isReady(events[i]) && !open.has(shown(i)) && !events.some((e, n) => e.kind === "birth" && isOpen(n));
  function toggle(i: number) {
    const next = new Set(open);
    const at = shown(i);
    const closing = next.has(at);
    if (closing) {
      next.delete(at);
      hideDescription(i);
    } else next.add(at);
    if (events[i].kind === "birth") {
      events.forEach((e, n) => {
        if (!isReady(e)) return;
        if (closing) next.delete(shown(n));
        else next.add(shown(n));
      });
    }
    open = next;
    if (closing) {
      closed = at;
      settle();
    }
  }

  /** Rozbalení z klávesnice postaví kurzor do prvního políčka; myší se kurzor nikam nestěhuje. */
  async function expand(i: number, ev: MouseEvent) {
    const at = shown(i);
    toggle(i);
    if (ev.detail > 0) return;
    await tick();
    host?.querySelectorAll(".event")[at]?.querySelector<HTMLInputElement>("input")?.focus();
  }

  // Řazení podle data: dokud je událost rozbalená, zůstává na místě. Zařadí se po sbalení
  // a chvilku je podbarvená, aby bylo vidět, kam se přesunula.
  /** Právě sbalená událost, která se ještě nezařadila (podle `shown`). */
  let closed: number | null = null;
  /** Právě přesunutá událost (podle `shown`). */
  let moved = $state<number | null>(null);
  let fade: ReturnType<typeof setTimeout> | undefined;
  let host = $state<HTMLDivElement>();
  /** Místa v `events`, mezi kterými se řadí. */
  const places = () => events.flatMap((e, i) => (datedOrder(e.kind) && !exclude.includes(e.kind) ? [i] : []));
  const dates = $derived(JSON.stringify(places().map((i) => [i, events[i].kind, events[i].date])));

  async function settle(): Promise<void> {
    const at = places();
    if (at.length < 2) {
      closed = null;
      return;
    }
    const before = dates;
    const keys = await invoke<(number | null)[]>("date_sort_keys", { texts: at.map((i) => events[i].date) }).catch(() => null);
    if (!keys) return;
    // mezitím upravené datum (pole ho po opuštění ještě přepíše): znovu s novým
    if (before !== dates) return closed === null ? undefined : settle();
    const order = byDate(keys);
    const from = closed;
    closed = null;
    if (order.every((o, n) => o === n)) return;
    const next = [...events];
    const goes = new Map<number, number>();
    order.forEach((o, n) => {
      next[at[n]] = events[at[o]];
      goes.set(shown(at[o]), shown(at[n]));
    });
    events = next;
    renumber((k) => goes.get(k) ?? k);
    const to = from === null ? null : (goes.get(from) ?? from);
    if (to === null || to === from) return;
    moved = to;
    clearTimeout(fade);
    fade = setTimeout(() => (moved = null), 2500);
    await tick();
    host?.querySelector(".moved")?.scrollIntoView({ block: "nearest" });
  }
  // nic není rozbalené: srovná se i to, co změnilo Zpět nebo jiné okno
  $effect(() => {
    if (!collapsible || dates === "[]") return;
    if (!events.some((e, i) => !exclude.includes(e.kind) && isOpen(i))) untrack(settle);
  });

  /** Událost rozbalená jen kvůli upozornění se po opravě nesbalí uživateli pod rukama. */
  function keepOpen(i: number) {
    if (collapsible && !open.has(shown(i))) open = new Set(open).add(shown(i));
  }
  /** Den v týdnu až u roku se čtyřmi číslicemi, aby se při psaní letopočtu neměnil. */
  const weekday = (date: string) => (/\d{4}/.test(date) ? (weekdayOf(date) ?? "") : "");

  function add(kind: string) {
    if (!kind) return;
    closed = moved = null;
    adding = "";
    const added = kind === "__custom" ? "" : kind;
    // křest už je připravený, jen není vidět
    const ready = events.findIndex((e, i) => e.kind === added && isHidden(i));
    if (ready >= 0) {
      open = new Set(open).add(shown(ready));
      return;
    }
    insert(eventPlace(events, added), added);
    if (added === "birth" && preparedFields() && !events.some((e) => e.kind === "baptism")) insert(eventPlace(events, "baptism"), "baptism");
  }

  function insert(at: number, kind: string) {
    const e = emptyEvent(kind);
    events.splice(at, 0, preparedFields() ? prepareDetails(e) : e);
    // rozbalené události za přidanou se posunou o jednu níž
    const n = shown(at);
    renumber((k) => (k >= n ? k + 1 : k));
    open = new Set(open).add(n);
  }

  /** Události, které nová osoba ještě nemá a otevřou se odkazem. */
  const offered = $derived(offerLinks ? ["baptism", "death"].filter((k) => !events.some((e) => e.kind === k)) : []);
  /** Kde jsou odkazy a kam se otevře úmrtí: před bydlištěm a povoláním jako na kartě; -1 = nikde. */
  const linksAt = $derived.by(() => {
    if (!offered.length) return -1;
    const period = events.findIndex((e) => e.kind in MAIN_FIELD && !exclude.includes(e.kind));
    return period < 0 ? eventPlace(events, "death") : period;
  });
  async function openOffered(kind: string) {
    const at = kind === "death" ? linksAt : eventPlace(events, kind);
    insert(at, kind);
    await tick();
    host?.querySelectorAll(".event")[shown(at)]?.querySelector<HTMLInputElement>("input.date")?.focus();
  }

  function remove(i: number) {
    closed = moved = null;
    const n = shown(i);
    events.splice(i, 1);
    // rozbalené události za odebranou se posunou o jednu výš
    renumber((k) => (k === n ? null : k > n ? k - 1 : k));
  }

  /** Údaje nabízené odkazem „+ …“; příčina je jen jedna, její odkaz při otevřeném políčku zmizí. */
  function detailKinds(e: EventData): string[] {
    return (EVENT_DETAILS[e.kind] ?? []).filter((k) => k !== "cause" || !e.details.some((d) => d.kind === k));
  }

  function showDescription(i: number) {
    if (!described.has(shown(i))) described = new Set(described).add(shown(i));
  }
  function hideDescription(i: number) {
    described = new Set([...described].filter((k) => k !== shown(i)));
  }
  async function addDescription(i: number, button: HTMLElement) {
    const box = button.closest(".event");
    showDescription(i);
    await tick();
    box?.querySelector<HTMLTextAreaElement>("[data-description] textarea, [data-note] textarea")?.focus();
  }
  /** Povolání a vzdělání: poznámka pod názvem, nabídne se, jakmile je název vyplněný. */
  const offersNote = (e: EventData, i: number) =>
    MAIN_FIELD[e.kind] === "description" && !!e.description.trim() && !e.description.includes("\n") && !described.has(shown(i));
  function removeDescription(i: number) {
    events[i].description = "";
    hideDescription(i);
  }

  /** Přidá údaj na jeho pevné místo a postaví do něj kurzor. */
  async function addDetail(e: EventData, kind: string, button: HTMLElement) {
    const at = detailPlace(e.details, kind);
    const box = button.closest(".event");
    e.details.splice(at, 0, { kind, value: "" });
    await tick();
    box?.querySelectorAll<HTMLInputElement>("[data-detail] > input")[at]?.focus();
  }

  /** Údaje, které jsou osobou (dají se propojit s osobou rodokmenu). */
  const PERSON_DETAILS = ["godparent", "officiant", "witness", "witnesses", "midwife", "last_rites"];
</script>

{#snippet links()}
  <!-- u žijící osoby odkaz „+ Úmrtí“ není vidět, ale místo mu zůstane: „žijící“ se mění i podle psaného narození -->
  <div class="offer">
    {#each offered as k (k)}<button class="link" class:away={living && k === "death"} onclick={() => openOffered(k)}>+ {eventLabel(k)}</button>{/each}
  </div>
{/snippet}

<div class="events" class:collapsible use:enterNext bind:this={host}>
  {#each events as e, i (i)}
    {#if i === linksAt}{@render links()}{/if}
    {#if !exclude.includes(e.kind) && !isHidden(i)}
    {#if !isOpen(i)}
      <button class="event summary" class:moved={moved === shown(i)} title={t().editor.expandEvent} aria-expanded="false" onclick={(ev) => expand(i, ev)}>
        <span class="kind">{eventLabel(e.kind) || e.kind}</span>
        {#if e.date || e.place}
          <span class="when">{e.date}</span>
          {#if e.place}<span class="where">{e.place}</span>{/if}
          {#if e.description}<span class="more">· {e.description}</span>{/if}
        {:else}
          <span class="empty">{e.description || (living && e.kind === "death" ? t().editor.deathLiving : t().editor.fillEvent)}</span>
        {/if}
        {#if e.unverified}<VerifyMark note={e.verify_note} />{/if}
        {#if e.citations?.length}<span class="badge" title={t().editor.eventSources(e.citations.length)}>📎 {e.citations.length}</span>{/if}
        <!-- obrázek u pramene (výřez z matriky) už v zavřeném řádku; zvětší se po rozbalení -->
        {#each (e.citations ?? []).flatMap((c) => (c.images ?? []).map((m) => ({ m, frames: c.frames }))).slice(0, 3) as x, k (k)}
          <span class="cite-thumb"><RecordThumb media={x.m} frames={x.frames} width={1.9} height={1.4} /></span>
        {/each}
        {#if filledDetails(e).length}<span class="badge">+{filledDetails(e).length}</span>{/if}
      </button>
    {:else}
    <!-- tabulátor jde jen po políčkách a tlačítkách „+ …“, křížky a šipku nahrazují zkratky (rowKeys) -->
    <div class="event" data-record-zone use:rowKeys onfocusin={() => keepOpen(i)}>
      <div class="row">
        <!-- šipka vlevo u názvu: rozbalí i sbalí na stejném místě, křížek zůstává vpravo -->
        {#if collapsible && !warnings.some((w) => w.event === i)}
          {#if isListed(e, i)}
            <button class="kind toggle" tabindex="-1" data-row-collapse aria-expanded="true" title={t().editor.collapseEvent} onclick={() => toggle(i)}>{eventLabel(e.kind)}</button>
          {:else}
            <button class="arrow-only" tabindex="-1" data-row-collapse aria-expanded="true" title={t().editor.collapseEvent} aria-label={t().editor.collapseEvent} onclick={() => toggle(i)}>▾</button>
            <input class="kind short" bind:value={e.kind} placeholder={t().editor.eventKind} onfocus={() => (naming = shown(i))} onblur={() => (naming = null)} />
          {/if}
        {:else if isListed(e, i)}
          <span class="kind" class:pad={collapsible}>{eventLabel(e.kind)}</span>
        {:else}
          <input class="kind" bind:value={e.kind} placeholder={t().editor.eventKind} onfocus={() => (naming = shown(i))} onblur={() => (naming = null)} />
        {/if}
        {#if MAIN_FIELD[e.kind]}
          <!-- bydliště, vzdělání, povolání: hlavní je místo nebo text, datum (období) je až pod ním -->
          {@const main = MAIN_FIELD[e.kind]}
          <input class="main" data-main={main} bind:value={() => (main === "place" ? e.place : headLine(e.description)), (v) => (main === "place" ? (e.place = v) : (e.description = withHead(e.description, v)))} placeholder={periodsTx().mainPlaceholder[e.kind]} list={main === "place" ? "places" : `sg-desc-${e.kind}`} />
          {#if main === "place" && e.place.trim()}<MapPin place={e.place} />{/if}
        {:else}
          <DateField bind:value={e.date} bind:unverified={() => unverifiedState(e), (v) => (e.unverified = !!v)} bad={warnings.some((w) => w.event === i)} placeholder={t().editor.datePlaceholder} />
          <span class="weekday">{weekday(e.date)}</span>
        {/if}
        <button class="icon" tabindex="-1" data-row-remove title={t().editor.removeEvent} onclick={() => remove(i)}>✕</button>
      </div>
      {#if MAIN_FIELD[e.kind]}
        {@const second = MAIN_FIELD[e.kind] === "place" ? "description" : "place"}
        <div class="row indent">
          <span class="period-date"><DateField bind:value={e.date} bind:unverified={() => unverifiedState(e), (v) => (e.unverified = !!v)} bad={warnings.some((w) => w.event === i)} placeholder={periodsTx().whenPlaceholder} /></span>
          {#if second === "place"}
            <input bind:value={e.place} placeholder={periodsTx().secondPlaceholder[e.kind]} list="places" />
          {:else}
            <NoteField bind:value={e.description} placeholder={periodsTx().secondPlaceholder[e.kind]} list="sg-desc-{e.kind}" />
          {/if}
          {#if second === "place" && e.place.trim()}<MapPin place={e.place} />{/if}
        </div>
        {#if second === "place" && (e.description.includes("\n") || described.has(shown(i)))}
          <div class="row indent note" data-note>
            <span class="detail-label">{detailLabel("description")}</span>
            <NoteField bind:value={() => noteLines(e.description), (v) => (e.description = withNote(e.description, v))} label={detailLabel("description")} />
          </div>
        {/if}
      {:else}
      <div class="row indent">
        <input bind:value={e.place} placeholder={t().editor.place} list="places" />
        {#if e.place.trim()}<MapPin place={e.place} />{/if}
      </div>
      {/if}
      {#if e.unverified}<div class="indent"><VerifyNote bind:event={events[i]} /></div>{/if}
      {#each warnings.filter((w) => w.event === i) as w}
        <div class="row indent warning">⚠ {w.message}</div>
      {/each}
      {#each e.details as d, j (j)}
        <div class="row indent" data-detail use:rowKeys>
          <span class="detail-label">{detailLabel(d.kind, e.kind)}</span>
          <input bind:value={d.value} list="sg-detail-{d.kind}" />
          {#if PERSON_DETAILS.includes(d.kind)}<PersonLink bind:detail={e.details[j]} />{/if}
          <button class="icon" tabindex="-1" data-row-remove title={t().editor.removeDetail} onclick={() => e.details.splice(j, 1)}>✕</button>
        </div>
      {/each}
      {#if !MAIN_FIELD[e.kind] && hasDescription(e, i)}
        <!-- vymazaná poznámka zůstane otevřená, dokud se událost nesbalí, aby políčko nezmizelo pod kurzorem -->
        <div class="row indent note" data-description use:rowKeys>
          <span class="detail-label">{detailLabel("description")}</span>
          <NoteField bind:value={e.description} onfocus={() => showDescription(i)} list="sg-desc-{e.kind}" label={detailLabel("description")} />
          {#if isListed(e, i)}
            <button class="icon" tabindex="-1" data-row-remove title={t().editor.removeDetail} onclick={() => removeDescription(i)}>✕</button>
          {/if}
        </div>
      {/if}
      <!-- hned pod údaji, aby se nové políčko objevilo u tlačítka, na které uživatel klepl -->
      {#if detailKinds(e).length || offersNote(e, i) || (!MAIN_FIELD[e.kind] && !hasDescription(e, i))}
        <div class="row indent add-detail">
          {#each detailKinds(e) as k}
            <button class="link" onclick={(ev) => addDetail(e, k, ev.currentTarget)}>+ {detailLabel(k, e.kind)}</button>
          {/each}
          {#if offersNote(e, i) || (!MAIN_FIELD[e.kind] && !hasDescription(e, i))}
            <button class="link" onclick={(ev) => addDescription(i, ev.currentTarget)}>+ {detailLabel("description")}</button>
          {/if}
        </div>
      {/if}
      <div class="indent citations">
        <RecordRows bind:citations={e.citations} event={i} />
      </div>
    </div>
    {/if}
    {/if}
  {/each}
  {#if linksAt === events.length}{@render links()}{/if}
  <select bind:value={adding} onchange={() => add(adding)}>
    <option value="">{t().editor.addEvent}</option>
    {#each addable as k}<option value={k}>{eventLabel(k)}</option>{/each}
    <option value="__custom">{t().editor.otherEvent}</option>
  </select>
</div>

<style>
  .events { display: flex; flex-direction: column; gap: 0.6rem; }
  .event { display: flex; flex-direction: column; gap: 0.3rem; padding-bottom: 0.6rem; border-bottom: 1px solid var(--border); }
  .summary {
    display: flex; align-items: baseline; gap: 0.6rem; width: 100%; text-align: left;
    border: none; border-bottom: 1px solid var(--border); border-radius: 0; background: transparent;
    padding: 0.15rem 0 0.55rem; flex-direction: row;
  }
  .summary:hover .kind::before, .summary:focus-visible .kind::before, .toggle:hover::before, .arrow-only:hover { color: var(--accent); }
  .summary .when { white-space: nowrap; }
  .summary .where { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .summary .more, .summary .empty { color: var(--muted); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .summary .badge { font-size: 0.75rem; color: var(--muted); white-space: nowrap; }
  .moved { animation: moved 2.5s ease-out; }
  @keyframes moved {
    0%, 40% { background: color-mix(in srgb, var(--accent) 22%, transparent); }
    100% { background: transparent; }
  }
  .offer { display: flex; gap: 0.75rem; padding-bottom: 0.6rem; border-bottom: 1px solid var(--border); }
  .away { visibility: hidden; }
  .row { display: flex; gap: 0.4rem; align-items: center; }
  .row > input { flex: 1; min-width: 0; }
  .row.note { align-items: flex-start; }
  .row.note > .detail-label { padding-top: 0.35rem; }
  .indent { margin-left: 7rem; }
  .kind { width: 6.5rem; flex: none !important; font-weight: 500; }
  /* šipka je jen v CSS, aby text názvu zůstal „Narození“ */
  .summary .kind::before, .toggle::before, .kind.pad::before { display: inline-block; width: 1rem; color: var(--muted); font-weight: normal; }
  .summary .kind::before { content: "▸"; }
  .toggle::before { content: "▾"; }
  .kind.pad::before { content: ""; }
  .events.collapsible .kind { width: 7.5rem; }
  .events.collapsible .indent { margin-left: 8rem; }
  .toggle { border: none; background: transparent; padding: 0; text-align: left; color: inherit; font: inherit; font-weight: 500; }
  .arrow-only { border: none; background: transparent; padding: 0; width: 1rem; color: var(--muted); flex: none; }
  .events.collapsible .kind.short { width: 6.5rem; }
  .detail-label { width: 6rem; color: var(--muted); font-size: 0.85rem; }
  .add-detail { gap: 0.75rem; flex-wrap: wrap; }
  .citations { display: flex; flex-direction: column; gap: 0.3rem; }
  .cite-thumb { align-self: center; flex: none; }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; }
  select { align-self: flex-start; }
  .warning { color: #9a6700; font-size: 0.85rem; }
  .main { flex: 1; min-width: 0; }
  .period-date { flex: 1; min-width: 0; display: flex; }
  .period-date :global(> *) { flex: 1; min-width: 0; }
  /* místo má i prázdný, aby se pole data při psaní neměnilo */
  .weekday { width: 4.5rem; flex: none; color: var(--muted); font-size: 0.8rem; }
</style>
