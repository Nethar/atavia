<script lang="ts">
  // Políčko Archiv: napsat jde cokoli, seznam nabízí archivy z rodokmenu (s počtem knih)
  // a pod nimi další české. Otevře se klepnutím, psaním nebo šipkou dolů.
  import { tick } from "svelte";
  import { archiveGroups } from "./archives";
  import { fold, sourcesState } from "./state.svelte";
  import { tx } from "./texts";

  let { value = $bindable() }: { value: string } = $props();

  let input: HTMLInputElement;
  let list = $state<HTMLDivElement | null>(null);
  let open = $state(false);
  /** Seznam se zužuje podle textu, až když uživatel píše; po klepnutí ukáže všechno. */
  let typed = $state(false);
  let active = $state(-1);
  let place = $state({ left: 0, top: 0, width: 0, height: 300, up: false });
  const uid = $props.id();

  const groups = $derived.by(() => {
    const words = typed ? fold(value).split(/\s+/).filter(Boolean) : [];
    const fits = (x: { name: string }) => words.every((w) => fold(x.name).includes(w));
    const { used, other } = archiveGroups(sourcesState.list.filter((s) => !s.unsorted && !s.document));
    return { used: used.filter(fits), other: other.filter(fits) };
  });
  const names = $derived([...groups.used, ...groups.other].map((x) => x.name));

  function measure() {
    const r = input.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 12;
    const up = below < 200 && r.top > below;
    place = { left: r.left, top: up ? r.top - 4 : r.bottom + 4, width: r.width, height: Math.min(360, (up ? r.top : below) - 8), up };
  }

  function show(typing = false) {
    typed = typing;
    active = -1;
    if (!open) measure();
    open = true;
  }

  function choose(name: string) {
    value = name;
    open = false;
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && open) {
      e.preventDefault();
      open = false;
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!open) return show();
      const n = names.length;
      if (!n) return;
      active = e.key === "ArrowDown" ? (active + 1) % n : (active <= 0 ? n : active) - 1;
      tick().then(() => list?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
    } else if (e.key === "Enter" && open && active >= 0) {
      e.preventDefault();
      choose(names[active]);
    }
  }
</script>

<svelte:window onresize={() => open && measure()} onscrollcapture={(e) => open && e.target !== list && measure()} />

{#snippet option(name: string, index: number, books: number)}
  <button type="button" role="option" id="{uid}-{index}" tabindex="-1" aria-selected={index === active} class:on={index === active} onclick={() => choose(name)}>
    <span>{name}</span>{#if books}<span class="count">{tx().booksCount(books)}</span>{/if}
  </button>
{/snippet}

<span class="picker">
  <input
    bind:this={input}
    data-archive-picker
    role="combobox"
    aria-expanded={open}
    aria-controls="{uid}-list"
    aria-activedescendant={open && active >= 0 ? `${uid}-${active}` : undefined}
    aria-autocomplete="list"
    autocomplete="off"
    bind:value
    placeholder={tx().repositoryPlaceholder}
    oninput={() => document.activeElement === input && show(true)}
    onclick={() => show()}
    onblur={() => (open = false)}
    {onkeydown}
  />
  <span class="arrow" aria-hidden="true">▾</span>
</span>

{#if open && names.length}
  <!-- výběr myší nesmí políčku vzít kurzor dřív, než se klepnutí zpracuje; seznam je uvnitř
       <label>, který by po klepnutí na položku klepl i do políčka a seznam znovu otevřel -->
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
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
    onclick={(e) => e.preventDefault()}
  >
    {#if groups.used.length}<p class="head">{tx().archivesUsed}</p>{/if}
    {#each groups.used as a, i (a.name)}{@render option(a.name, i, a.books)}{/each}
    {#if groups.used.length && groups.other.length}<p class="head">{tx().archivesOther}</p>{/if}
    {#each groups.other as a, i (a.name)}{@render option(a.name, groups.used.length + i, 0)}{/each}
  </div>
{/if}

<style>
  .picker { position: relative; display: block; }
  .picker input { width: 100%; box-sizing: border-box; padding-right: 1.8rem; text-overflow: ellipsis; }
  /* silnější než šedá barva popisku kolem políčka v theme.css */
  .picker.picker input { color: var(--ink); }
  .picker input::placeholder { color: var(--muted); opacity: 0.6; font-style: italic; }
  .arrow { position: absolute; right: 0.6rem; top: 50%; transform: translateY(-50%); color: var(--muted); pointer-events: none; }
  .list { position: fixed; z-index: 30; overflow-y: auto; box-sizing: border-box; padding: 0.35rem 0; background: var(--panel); border: 1px solid var(--border); border-radius: 0.5rem; box-shadow: var(--shadow-lg); }
  .head { margin: 0.35rem 0.7rem 0.1rem; font-size: 0.72rem; letter-spacing: 0.05em; text-transform: uppercase; color: var(--muted); }
  .list button { display: flex; justify-content: space-between; align-items: baseline; gap: 0.7rem; width: 100%; text-align: left; border: none; border-radius: 0; background: transparent; color: var(--ink); font-size: 0.95rem; padding: 0.35rem 0.7rem; }
  .list button:hover, .list button.on { background: color-mix(in srgb, var(--accent) 16%, transparent); }
  .count { font-size: 0.8rem; color: var(--muted); white-space: nowrap; }
</style>
