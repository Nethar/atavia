<script lang="ts">
  import { shortcut } from "$lib/keys";
  // Rychlý skok (Ctrl+K, na Macu ⌘K): jedno pole, které najde osobu i funkci.
  // Enter otevře kartu osoby nebo spustí funkci, Ctrl/⌘+Enter ukáže strom od osoby.
  // Jména a funkce hledá hned; po krátké pauze v psaní doplní pod ně i osoby nalezené
  // v ostatních údajích (povolání, místa, poznámky …), které prochází jádro.
  import { onDestroy, onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { fieldLabel, type QuickHit } from "$lib/features/search/api";
  import { highlight, searchWords } from "$lib/peopleList";
  import type { TopMenu } from "$lib/menu/types";
  import type { PersonSummary } from "$lib/types";
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { shownYear } from "$lib/util";
  import { commands, findBoth, recentList, remember, type Command } from "./jump";
  import { synonyms } from "./synonyms";
  import { tx } from "./texts";

  let {
    people,
    menus,
    extra = [],
    onperson,
    onsearch,
    onclose,
  }: {
    people: PersonSummary[];
    menus: TopMenu[];
    /** Akce karty vybrané osoby (přidat rodiče, smazat …). */
    extra?: Command[];
    /** Otevře kartu osoby, nebo (tree) strom od ní. */
    onperson: (id: number, tree: boolean) => void;
    /** Otevře okno Hledat a najde text ve všech údajích. */
    onsearch: (text: string) => void;
    onclose: () => void;
  } = $props();

  let query = $state("");
  let active = $state(0);
  let input = $state<HTMLInputElement | null>(null);
  onMount(() => input?.focus());

  const all = $derived([...commands(menus, synonyms()), ...extra]);
  const byId = $derived(new Map(people.map((p) => [p.id, p])));
  type DataRow = { person: PersonSummary; matches: QuickHit["matches"] };
  type Row = { person: PersonSummary } | DataRow | { command: Command } | { search: string };
  const words = $derived(searchWords(query));
  const rows = $derived.by<{ people: Row[]; features: Row[] }>(() => {
    if (!words.length) {
      const recent = recentList();
      const ps = recent.flatMap((r) => ("person" in r && byId.has(r.person) ? [{ person: byId.get(r.person)! }] : []));
      const cs = recent.flatMap((r) => {
        const c = "command" in r ? all.find((x) => `${x.path} › ${x.label}` === r.command) : undefined;
        return c ? [{ command: c }] : [];
      });
      return { people: ps.slice(0, 5), features: cs.slice(0, 4) };
    }
    const found = findBoth(people, all, query);
    return {
      people: found.people.map((person) => ({ person })),
      features: found.commands.map((command) => ({ command })),
    };
  });

  // ---- osoby nalezené v údajích ----
  /** Od kolika písmen (nejdelšího slova) se v údajích hledá a jak dlouhá pauza v psaní stačí. */
  const MIN_LETTERS = 3;
  const PAUSE = 250;
  const MAX_DATA = 5;
  const dataQuery = $derived(words.some((w) => w.length >= MIN_LETTERS) ? words.join(" ") : "");
  let hits = $state.raw<QuickHit[]>([]);
  let pending = $state(false);
  /** Hledání trvá déle, takže se to vyplatí napsat (jinak by text jen problikl). */
  let slow = $state(false);
  // čísla dotazů rostou i po novém otevření okna; jádro podle nich přeruší starší hledání
  let seq = Date.now();
  /** Běží právě hledání v jádře? (jen pro přerušení, nic nevykresluje) */
  let running = false;
  const nextSeq = () => (seq = Math.max(seq + 1, Date.now()));
  const ask = (n: number, text: string, longTexts: boolean) =>
    invoke<QuickHit[] | null>("quick_search", { seq: n, text, limit: MAX_DATA, longTexts });

  $effect(() => {
    const text = dataQuery;
    // rozběhnuté hledání předchozího textu už nikdo nechce
    if (running) void ask(nextSeq(), "", false).catch(() => {});
    running = false;
    pending = !!text;
    slow = false;
    if (!text) {
      hits = [];
      return;
    }
    let current = true;
    const slowTimer = setTimeout(() => (slow = true), PAUSE + 600);
    const timer = setTimeout(async () => {
      const n = nextSeq();
      running = true;
      try {
        // napřed krátké údaje (hned), pak i poznámky a přepisy
        for (const longTexts of [false, true]) {
          const found = await ask(n, text, longTexts);
          if (!current || !found) return;
          if (longTexts || found.length) hits = found;
          if (found.length >= MAX_DATA) break;
        }
      } catch {
        if (current) hits = [];
      } finally {
        if (current) {
          pending = false;
          running = false;
          clearTimeout(slowTimer);
        }
      }
    }, PAUSE);
    return () => {
      current = false;
      clearTimeout(timer);
      clearTimeout(slowTimer);
    };
  });
  onDestroy(() => {
    if (running) void ask(nextSeq(), "", false).catch(() => {});
  });
  const dataRows = $derived<DataRow[]>(hits.flatMap((h) => (byId.has(h.person) ? [{ person: byId.get(h.person)!, matches: h.matches }] : [])));

  const flat = $derived<Row[]>([...rows.people, ...rows.features, ...dataRows, ...(dataRows.length ? [{ search: query.trim() }] : [])]);
  $effect(() => {
    void query;
    active = 0;
  });

  function run(row: Row, tree: boolean) {
    onclose();
    if ("search" in row) {
      onsearch(row.search);
    } else if ("person" in row) {
      remember({ person: row.person.id });
      onperson(row.person.id, tree);
    } else {
      remember({ command: `${row.command.path} › ${row.command.label}` });
      row.command.action();
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      active = Math.min(flat.length - 1, active + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      active = Math.max(0, active - 1);
    } else if (e.key === "Enter" && flat[active]) {
      e.preventDefault();
      run(flat[active], e.ctrlKey || e.metaKey);
    }
  }

  /** Roky narození a úmrtí: „* 1820 † 1879“. */
  function years(p: PersonSummary): string {
    const y = (s: string | null) => shownYear(s) || (s ?? "");
    const b = y(p.birth);
    const d = y(p.death);
    return [b && `* ${b}`, d && `† ${d}`].filter(Boolean).join(" ");
  }
  const name = (p: PersonSummary) => [p.given, shownSurname(p)].filter(Boolean).join(" ");
</script>

{#snippet hl(text: string)}
  {#each highlight(text, words) as piece, i (i)}{#if piece.hit}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="backdrop" onmousedown={(e) => e.target === e.currentTarget && onclose()}>
  <div class="jump" role="dialog" aria-modal="true" aria-label={tx().placeholder}>
    <input bind:this={input} bind:value={query} {onkeydown} placeholder={tx().placeholder} aria-label={tx().placeholder} spellcheck="false" />
    <div class="results" role="listbox">
      {#if !words.length && flat.length}<div class="head">{tx().recent}</div>{/if}
      {#if rows.people.length}
        {#if words.length}<div class="head">{tx().people}</div>{/if}
        {#each rows.people as row, i ("p" + i)}
          {#if "person" in row}
            <button class="row" class:on={active === i} role="option" aria-selected={active === i} onmousemove={() => (active = i)} onclick={(e) => run(row, e.ctrlKey || e.metaKey)}>
              <span class="dot {row.person.sex}"></span>
              <span class="label">{@render hl(name(row.person))}</span>
              <span class="detail">{years(row.person)}</span>
            </button>
          {/if}
        {/each}
      {/if}
      {#if rows.features.length}
        {#if words.length}<div class="head">{tx().features}</div>{/if}
        {#each rows.features as row, j ("f" + j)}
          {@const i = rows.people.length + j}
          {#if "command" in row}
            <button class="row" class:on={active === i} role="option" aria-selected={active === i} title={row.command.title} onmousemove={() => (active = i)} onclick={() => run(row, false)}>
              <span class="dot cmd">›</span>
              <span class="label">{@render hl(row.command.label)}</span>
              <span class="detail">{row.command.path}</span>
            </button>
          {/if}
        {/each}
      {/if}
      {#if dataRows.length}
        <div class="head">{tx().data}</div>
        {#each dataRows as row, j (row.person.id)}
          {@const i = rows.people.length + rows.features.length + j}
          <button class="row" class:on={active === i} role="option" aria-selected={active === i} onmousemove={() => (active = i)} onclick={(e) => run(row, e.ctrlKey || e.metaKey)}>
            <span class="dot {row.person.sex}"></span>
            <span class="label who">{@render hl(name(row.person))}</span>
            <span class="found" title={row.matches.map((m) => `${fieldLabel(m.field)}: ${m.text}`).join("\n")}>
              {#each row.matches as m, k (k)}{#if k}{" · "}{/if}{fieldLabel(m.field)}: <span class="value">{@render hl(m.text)}</span>{/each}
            </span>
            <span class="detail">{years(row.person)}</span>
          </button>
        {/each}
        <button class="row" class:on={active === flat.length - 1} role="option" aria-selected={active === flat.length - 1} onmousemove={() => (active = flat.length - 1)} onclick={() => run(flat[flat.length - 1], false)}>
          <span class="dot cmd">›</span>
          <span class="label">{tx().allData}</span>
        </button>
      {/if}
      {#if pending && slow}<div class="none">{tx().searching}</div>
      {:else if words.length && !flat.length && !pending}<div class="none">{tx().none}</div>{/if}
    </div>
    <div class="foot">{tx().hint(shortcut("Mod"))}</div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 60; background: rgb(0 0 0 / 0.3); display: flex; justify-content: center; align-items: flex-start; padding-top: 12vh; }
  .jump { width: min(36rem, 92vw); background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--shadow-lg); overflow: hidden; display: flex; flex-direction: column; }
  input { border: none; border-bottom: 1px solid var(--border); border-radius: 0; padding: 0.85rem 1rem; background: transparent; }
  input:focus { outline: none; box-shadow: none; }
  .results { max-height: 55vh; overflow-y: auto; padding: 0.3rem; }
  .head { font-size: 0.72rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); padding: 0.5rem 0.6rem 0.2rem; }
  .row { display: flex; align-items: center; gap: 0.6rem; width: 100%; border: none; background: transparent; text-align: left; padding: 0.4rem 0.6rem; border-radius: var(--radius); }
  .row.on { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .label.who { flex: 0 1 auto; max-width: 45%; }
  .found { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); font-size: 0.88rem; }
  .found .value { color: var(--ink); }
  .detail { color: var(--muted); font-size: 0.82rem; white-space: nowrap; }
  .dot { width: 0.55rem; height: 0.55rem; border-radius: 50%; background: var(--unknown); flex: none; }
  .dot.Male { background: var(--male); }
  .dot.Female { background: var(--female); }
  .dot.cmd { background: transparent; width: auto; height: auto; color: var(--muted); }
  mark { background: color-mix(in srgb, var(--accent) 25%, transparent); color: inherit; border-radius: 2px; }
  .none { padding: 0.8rem; color: var(--muted); }
  .foot { font-size: 0.75rem; color: var(--muted); padding: 0.45rem 0.9rem; border-top: 1px solid var(--border); background: var(--panel-2); }
</style>
