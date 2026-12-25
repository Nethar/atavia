<script lang="ts">
  // Výběr pramene u zápisu: do políčka se píše cokoli z názvu, obce, roku nebo signatury.
  // Nahoře je stále vidět založení nového pramene a „Dokument“ (rodný list, parte …), pod nimi
  // se posouvá seznam: knihy, které k události sedí, naposledy použité a ostatní. Nic není
  // předvybrané; při psaní Enter bere první nalezenou knihu, nikdy nezakládá novou.
  import { onMount, tick } from "svelte";
  import { rowKeys } from "$lib/rowKeys";
  import { fold, sourcesState, suggest, type EventQuery, type SourceInfo } from "./state.svelte";
  import { tx } from "./texts";

  let {
    label,
    event = null,
    eventText = "",
    disabled = false,
    focused = false,
    onpick,
    ondocument,
    onnew,
    online,
    onclear,
  }: {
    /** Text vybraného pramene; prázdný = nevybráno. */
    label: string;
    event?: EventQuery | null;
    /** Událost slovy do nadpisu skupiny („Narození 1885, Telč“). */
    eventText?: string;
    disabled?: boolean;
    /** Po otevření okna je kurzor tady; seznam se sám nerozbalí, aby nezakryl zbytek okna. */
    focused?: boolean;
    onpick: (id: number) => void;
    /** Bez ní se „Dokument“ nenabízí. */
    ondocument?: () => void;
    /** Založit pramen; dostane napsaný text. */
    onnew: (title: string) => void;
    /** Vložený text: popis zápisu v jednom řádku nebo stránku z webu archivu si vezme a vrátí true, jinak se podle něj hledá. */
    online: (text: string) => Promise<boolean>;
    onclear: () => void;
  } = $props();

  let input = $state<HTMLInputElement | null>(null);
  let list = $state<HTMLDivElement | null>(null);
  let open = $state(false);
  let query = $state("");
  /** Napsaný text, ze kterého se nic nevybralo: zůstane v políčku a nabídne se založení. */
  let left = $state("");
  let active = $state(-1);
  let groups = $state({ fits: [] as number[], recent: [] as number[] });
  let place = $state({ left: 0, top: 0, width: 0, height: 320, up: false });

  const uid = $props.id();

  async function load() {
    const [s] = await suggest([event ?? { kind: "", date: "", place: "" }]);
    groups = s;
  }

  function matches(s: SourceInfo, words: string[]): boolean {
    const text = fold([s.title, s.author, s.repository, s.call_number, ...s.scope.places, ...s.inferred.places].join(" "));
    return words.every((w) => {
      if (text.includes(w)) return true;
      // rok uvnitř období knihy: „Telč 1885“ najde matriku 1880–1890
      if (!/^\d{4}$/.test(w)) return false;
      const y = Number(w);
      return [s.scope, s.inferred].some((x) => x.from != null && x.from <= y && y <= (x.to ?? x.from));
    });
  }

  type Option = { type: "source"; source: SourceInfo } | { type: "document" } | { type: "new" };
  type Row = { head: string } | { option: Option; index: number };
  /** Volby nad seznamem; knihy se číslují až za nimi. */
  const TOP: Option[] = $derived(ondocument ? [{ type: "new" }, { type: "document" }] : [{ type: "new" }]);

  const rows = $derived.by(() => {
    const words = fold(query).split(/[\s,]+/).filter(Boolean);
    const all = sourcesState.list.filter((s) => !s.unsorted && (words.length ? matches(s, words) : !s.document));
    const byIds = (ids: number[]) => ids.flatMap((id) => all.find((s) => s.id === id) ?? []);
    const fits = byIds(groups.fits);
    const recent = byIds(groups.recent).filter((s) => !fits.includes(s));
    const other = all.filter((s) => !fits.includes(s) && !recent.includes(s));
    const out: Row[] = [];
    let index = TOP.length;
    const add = (head: string, items: SourceInfo[]) => {
      if (!items.length) return;
      if (head) out.push({ head });
      for (const source of items) out.push({ option: { type: "source", source }, index: index++ });
    };
    add(eventText ? tx().fitsTo(eventText) : tx().groupFits, fits);
    add(tx().groupRecent, recent);
    add(fits.length || recent.length ? tx().groupOther : "", other);
    return { out, books: index - TOP.length, count: index };
  });

  function measure() {
    if (!input) return;
    const r = input.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 12;
    const up = below < 220 && r.top > below;
    place = { left: r.left, top: up ? r.top - 4 : r.bottom + 4, width: r.width, height: Math.min(380, (up ? r.top : below) - 8), up };
  }

  function show() {
    if (open || disabled) return;
    query = left;
    active = -1;
    open = true;
    measure();
    load();
  }

  /** Kurzor se vrací sám (otevření okna, návrat z prohlížeče), nikdo na políčko neklepl. */
  let quiet = false;
  onMount(() => {
    if (!focused) return;
    // až je okno na svém místě v stránce; dřív by kurzor nezískalo
    tick().then(() => {
      quiet = true;
      input?.focus();
      quiet = false;
    });
  });

  function onfocus() {
    if (!quiet) show();
    quiet = false;
  }

  function onblur() {
    // přepnutí do jiného programu: políčko zůstává aktivní a po návratu se seznam sám neotevře
    quiet = document.activeElement === input;
    if (open) leave();
  }

  function hide() {
    open = false;
    query = "";
    left = "";
  }

  function leave() {
    const text = query.trim();
    hide();
    left = text;
  }

  function choose(o: Option) {
    const text = query.trim() || left;
    hide();
    input?.blur();
    if (o.type === "source") onpick(o.source.id);
    else if (o.type === "document") ondocument?.();
    else onnew(text);
  }

  async function pasted(e: ClipboardEvent) {
    const copied = e.clipboardData?.getData("text/plain").trim();
    if (!copied) return;
    // text se do políčka zapíše až po obsluze události
    await new Promise((r) => setTimeout(r));
    const text = query;
    if (e.defaultPrevented || !text.trim() || !(await online(copied.includes("\n") ? copied : text)) || query !== text) return;
    hide();
    input?.blur();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && open) {
      e.preventDefault();
      hide();
      return;
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!open) return show();
      const n = rows.count;
      active = e.key === "ArrowDown" ? (active + 1) % n : (active <= 0 ? n : active) - 1;
      tick().then(() => list?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
    } else if (e.key === "Enter" && open) {
      e.preventDefault();
      if (TOP[active]) return choose(TOP[active]);
      const row = rows.out.find((r) => "option" in r && r.index === active);
      if (row && "option" in row) choose(row.option);
    }
  }
</script>

<svelte:window onresize={() => open && measure()} onscrollcapture={(e) => open && !list?.contains(e.target as Node) && measure()} />

{#snippet option(o: Option, index: number)}
  <button type="button" role="option" aria-selected={index === active} class={o.type} class:on={index === active} onclick={() => choose(o)}>
    {#if o.type === "source"}
      <span class="name">{o.source.title}</span>
      {#if o.source.repository || o.source.call_number}<span class="where">{[o.source.repository, o.source.call_number].filter(Boolean).join(", ")}</span>{/if}
    {:else if o.type === "document"}
      <span class="name">📄 {tx().document}</span> <span class="where">{tx().documentHint}</span>
    {:else}
      <span class="name">{tx().newBook}</span>
    {/if}
  </button>
{/snippet}

<div class="wrap" use:rowKeys>
  <span class="picker">
    <input
      bind:this={input}
      class:chosen={label && !open}
      data-source-picker
      role="combobox"
      aria-expanded={open}
      aria-controls="{uid}-list"
      aria-autocomplete="list"
      autocomplete="off"
      {disabled}
      title={label}
      placeholder={open && label ? label : tx().pickerPlaceholder}
      value={open ? query : label || left}
      oninput={(e) => {
        const v = e.currentTarget.value;
        show();
        query = v;
        active = rows.books && v.trim() ? TOP.length : -1;
      }}
      {onfocus}
      onclick={show}
      {onblur}
      onpaste={pasted}
      {onkeydown}
    />
    {#if label && !disabled}
      <button type="button" class="clear" tabindex="-1" data-row-remove title={tx().clearSource} aria-label={tx().clearSource} onmousedown={(e) => e.preventDefault()} onclick={() => (hide(), onclear())}>✕</button>
    {/if}
  </span>

  {#if left && !open && !label}
    <p class="left">{tx().notPicked} <button type="button" onclick={() => choose({ type: "new" })}>{tx().notPickedAdd}</button></p>
  {/if}
</div>

{#if open}
  <!-- výběr myší nesmí políčku vzít kurzor dřív, než se klepnutí zpracuje -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    bind:this={list}
    class="list"
    id="{uid}-list"
    role="listbox"
    tabindex="-1"
    style:left="{place.left}px"
    style:width="{place.width}px"
    style:max-height="{place.height}px"
    style:top={place.up ? "auto" : `${place.top}px`}
    style:bottom={place.up ? `${window.innerHeight - place.top}px` : "auto"}
    onmousedown={(e) => e.preventDefault()}
  >
    <div class="top" class:alone={!rows.books && !query.trim()}>
      {#each TOP as o, i (o.type)}{@render option(o, i)}{/each}
    </div>
    <div class="books">
      {#if query.trim() && !rows.books}<p class="none">{tx().noMatch}</p>{/if}
      {#each rows.out as r, i (i)}
        {#if "head" in r}<p class="head">{r.head}</p>{:else}{@render option(r.option, r.index)}{/if}
      {/each}
    </div>
  </div>
{/if}

<style>
  .wrap { position: relative; flex: 1; min-width: 0; }
  .picker { position: relative; display: block; }
  .picker input { width: 100%; color: var(--ink); box-sizing: border-box; text-overflow: ellipsis; }
  .picker input.chosen { padding-right: 1.9rem; }
  .picker input::placeholder { color: var(--muted); opacity: 0.8; }
  .clear { position: absolute; right: 0.2rem; top: 50%; transform: translateY(-50%); border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
  .list { position: fixed; z-index: 30; display: flex; flex-direction: column; overflow: hidden; box-sizing: border-box; background: var(--panel); border: 1px solid var(--border); border-radius: 0.5rem; box-shadow: var(--shadow-lg); }
  .top { flex: none; padding: 0.35rem 0; border-bottom: 1px solid var(--border); }
  .top.alone { border-bottom: none; }
  .books { min-height: 0; overflow-y: auto; }
  .books:not(:empty) { padding: 0.2rem 0 0.35rem; }
  .head { margin: 0.35rem 0.7rem 0.1rem; font-size: 0.72rem; letter-spacing: 0.05em; text-transform: uppercase; color: var(--muted); }
  /* v řádku s popiskem, aby se nic pod políčkem neposunulo právě pod klepnutím */
  .left { position: absolute; right: 0; bottom: 100%; margin: 0 0 0.2rem; white-space: nowrap; font-size: 0.8rem; color: var(--muted); }
  .left button { border: none; background: transparent; color: var(--accent); padding: 0; font-size: inherit; }
  .none { margin: 0.35rem 0.7rem; color: var(--muted); font-size: 0.85rem; }
  .list button { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 0.5rem; width: 100%; text-align: left; border: none; border-radius: 0; background: transparent; color: var(--ink); font-size: 0.95rem; padding: 0.35rem 0.7rem; }
  .list button:hover, .list button.on { background: color-mix(in srgb, var(--accent) 16%, transparent); }
  .where { font-size: 0.8rem; color: var(--muted); }
  .list button.new .name { color: var(--accent); }
</style>
