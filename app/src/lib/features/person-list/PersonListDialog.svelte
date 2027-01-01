<script lang="ts" module>
  import { shownSurname } from "$lib/nameDisplay.svelte";
  /** Hlavní osoba, hledání a posunutí seznamu při posledním přechodu na osobu (do zavření programu). */
  let remembered: { root: number | null; query: string; scroll: number } | null = null;
</script>

<script lang="ts">
  import { locale, t } from "$lib/i18n";
  import { tx } from "./texts";
  // Všechny osoby v tabulce, po generacích od zvolené osoby nebo najednou: hledání,
  // řazení klepnutím na záhlaví, volba sloupců; tisk, PDF a Excel vezmou to, co je vidět.
  import { tick, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "$lib/Modal.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import { highlight, searchWords } from "$lib/peopleList";
  import { VirtualRows } from "$lib/virtualRows.svelte";
  import type { FeatureProps } from "../types";
  import { errorText, printPdf, savePdf, saveText, type Block, type PdfDocument } from "../anniversaries/calendar";
  import { COLUMN_KEYS, nextSort, parsePrefs, searcher, sortPersons, type ColumnKey, type ListGroup, type ListPerson, type ListSort } from "./rows";

  interface PersonList {
    root: string | null;
    groups: ListGroup[];
  }
  type Row = { key: string; group: ListGroup } | { key: string; person: ListPerson };

  /** Poměrná šířka sloupců v okně i v PDF. */
  const NAME_WIDTH = 2.6;
  const WIDTHS: Record<ColumnKey, number> = {
    ident: 0.6, birth: 1.2, birth_place: 1.4, death: 1.2, death_place: 1.4, residence: 1.4, education: 1.4, occupation: 1.4,
  };

  let { app, onclose }: FeatureProps = $props();

  const prefs = parsePrefs(localStorage.getItem("personList"));
  let view = $state(prefs.view);
  let sort = $state<ListSort>(prefs.sort);
  let shown = $state<ColumnKey[]>(prefs.columns);
  $effect(() => localStorage.setItem("personList", JSON.stringify({ view, sort, columns: shown })));

  // výchozí hlavní osoba je vybraná osoba v okně (jen při otevření)
  // po přechodu na osobu se okno zavře; při dalším otevření je seznam jako předtím
  const initial = (() => remembered?.root ?? app.selected ?? app.people[0]?.id ?? null)();
  let root = $state<number | null>(initial);
  let query = $state(remembered?.query ?? "");
  let menu = $state<"root" | "columns" | null>(null);
  let list = $state.raw<PersonList | null>(null);
  let error = $state("");

  let asked = 0;
  $effect(() => {
    void app.version;
    const my = ++asked;
    invoke<PersonList>("calendar_person_list", { root, order: view === "generations" ? "generations" : "alphabetical" })
      .then((l) => {
        if (my !== asked) return;
        list = l;
        error = "";
      })
      .catch((e) => my === asked && (error = errorText(e)));
  });

  const words = $derived(searchWords(query));
  const people = $derived(list?.groups.flatMap((g) => g.persons) ?? []);
  const match = $derived(searcher(people, shown));
  // skrytý sloupec neřadí
  const sortNow = $derived<ListSort>(sort.by === "name" || shown.includes(sort.by) ? sort : { by: "name", desc: false });
  const sorted = $derived(list?.groups.map((g) => ({ ...g, persons: sortPersons(g.persons, sortNow, locale()) })) ?? []);
  /** Skupiny tak, jak jsou vidět; stejné jdou do tisku, PDF a Excelu. */
  const groups = $derived(
    words.length ? sorted.map((g) => ({ ...g, persons: g.persons.filter((p) => match(p, words)) })).filter((g) => g.persons.length) : sorted,
  );
  const count = $derived(groups.reduce((n, g) => n + g.persons.length, 0));
  const rootPerson = $derived(app.people.find((p) => p.id === root));
  const rootName = $derived(rootPerson ? [rootPerson.given, shownSurname(rootPerson)].filter(Boolean).join(" ") || t().common.noName : tx().pick);

  const rows = $derived(
    groups.flatMap((g): Row[] => [
      ...(g.label ? [{ key: `g${g.generation}`, group: g }] : []),
      ...g.persons.map((person) => ({ key: `p${person.id}`, person })),
    ]),
  );
  const virt = new VirtualRows<Row>(() => rows, (r) => "group" in r);
  const tableWidth = $derived(NAME_WIDTH + shown.reduce((n, k) => n + WIDTHS[k], 0));

  let scroller = $state<HTMLDivElement | null>(null);
  let restore = remembered?.scroll ?? null;
  $effect(() => {
    if (!list || !scroller || restore === null) return;
    const top = restore;
    restore = null;
    tick().then(() => scroller && (scroller.scrollTop = top));
  });
  // jiné hledání, řazení nebo zobrazení začíná zase nahoře
  let first = true;
  $effect(() => {
    void [query, sort, view, root];
    if (first) {
      first = false;
      return;
    }
    untrack(() => {
      scroller?.scrollTo({ top: 0 });
      virt.scrollTop = 0;
    });
  });

  function toggle(key: ColumnKey) {
    shown = COLUMN_KEYS.filter((k) => (k === key) !== shown.includes(k));
    virt.reset();
  }

  function title(): string {
    return `${view === "generations" ? tx().titleGenerations : tx().title} – ${app.tree?.name ?? ""}`;
  }

  function doc(): PdfDocument {
    const blocks: Block[] = [];
    for (const g of groups) {
      if (g.label) blocks.push({ type: "heading", text: `${g.label} (${g.persons.length})` });
      blocks.push({
        type: "table",
        columns: [{ title: tx().name, width: NAME_WIDTH }, ...shown.map((k) => ({ title: tx().columns[k], width: WIDTHS[k] }))],
        rows: g.persons.map((p) => [p.name, ...shown.map((k) => p[k])]),
      });
    }
    return {
      title: title(),
      subtitle: [
        view === "generations" && list?.root ? tx().mainPerson(list.root) : tx().personCount(count),
        ...(words.length ? [tx().searched(query.trim())] : []),
      ].join(" · "),
      landscape: shown.length > 4,
      blocks,
    };
  }

  function tsv(): string {
    const byGeneration = view === "generations";
    const head = [...(byGeneration ? [tx().generation] : []), tx().name, ...shown.map((k) => tx().columns[k])];
    const clean = (s: string) => s.replace(/[\t\r\n]+/g, " ");
    const lines = groups.flatMap((g) =>
      g.persons.map((p) => [...(byGeneration ? [g.label] : []), p.name, ...shown.map((k) => p[k])].map(clean).join("\t")),
    );
    return [head.join("\t"), ...lines].join("\n") + "\n";
  }

  function go(id: number) {
    remembered = { root, query, scroll: scroller?.scrollTop ?? 0 };
    app.go(id);
    onclose();
  }
</script>

<svelte:window
  onpointerdown={(e) => menu && !(e.target as Element).closest?.("[data-list-menu]") && (menu = null)}
  onkeydowncapture={(e) => {
    // Esc zavře nejdřív rozbalenou nabídku, teprve pak okno
    if (e.key !== "Escape" || !menu) return;
    e.preventDefault();
    e.stopPropagation();
    menu = null;
  }}
/>

{#snippet hl(text: string)}{#each highlight(text, words) as piece}{#if piece.hit}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}{/snippet}

{#snippet head(by: ListSort["by"], label: string)}
  <th aria-sort={sortNow.by !== by ? undefined : sortNow.desc ? "descending" : "ascending"}>
    <button class:on={sortNow.by === by} onclick={() => (sort = nextSort(sortNow, by))} data-sort={by}>
      {label}<span class="arrow" aria-hidden="true">{sortNow.by !== by ? "" : sortNow.desc ? "▼" : "▲"}</span>
    </button>
  </th>
{/snippet}

<Modal title={tx().title} {onclose} wide>
  <div class="controls">
    <!-- svelte-ignore a11y_autofocus -->
    <input type="search" bind:value={query} placeholder={tx().search} title={tx().searchTitle} autofocus />
    <div class="switch" role="group" aria-label={tx().viewLabel}>
      {#each ["generations", "all"] as const as v (v)}
        <button class:on={view === v} aria-pressed={view === v} onclick={() => (view = v)} data-view={v}>{tx().views[v]}</button>
      {/each}
    </div>
    {#if view === "generations"}
      <div class="drop" data-list-menu>
        <button class="root" aria-expanded={menu === "root"} title={tx().fromTitle} onclick={() => (menu = menu === "root" ? null : "root")} data-root>
          <span>{tx().from(rootName)}</span> ▾
        </button>
        {#if menu === "root"}
          <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events (klepnutí na osobu v seznamu výběr zavře) -->
          <div class="popup picker" onclick={(e) => (e.target as Element).closest("[data-id]") && (menu = null)}>
            <PersonPicker people={app.people} bind:selected={root} />
          </div>
        {/if}
      </div>
    {/if}
    <div class="drop" data-list-menu>
      <button aria-expanded={menu === "columns"} onclick={() => (menu = menu === "columns" ? null : "columns")} data-columns>{tx().columnsButton(shown.length)} ▾</button>
      {#if menu === "columns"}
        <div class="popup">
          {#each COLUMN_KEYS as k (k)}
            <label><input type="checkbox" checked={shown.includes(k)} onchange={() => toggle(k)} /> {tx().columns[k]}</label>
          {/each}
        </div>
      {/if}
    </div>
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="scroll" bind:this={scroller} use:virt.attach>
    {#if !list}
      {#if !error}<p class="muted empty">{tx().loading}</p>{/if}
    {:else}
      <table style:min-width="{tableWidth * 5}rem">
        <colgroup>
          <col style:width="{(NAME_WIDTH / tableWidth) * 100}%" />
          {#each shown as k (k)}<col style:width="{(WIDTHS[k] / tableWidth) * 100}%" />{/each}
        </colgroup>
        <thead><tr>{@render head("name", tx().name)}{#each shown as k (k)}{@render head(k, tx().columns[k])}{/each}</tr></thead>
        <tbody>
          {#if virt.range.top}<tr class="spacer" aria-hidden="true"><td colspan={shown.length + 1} style:height="{virt.range.top}px"></td></tr>{/if}
          {#each virt.visible as row (row.key)}
            {#if "group" in row}
              <tr class="group" use:virt.measure={row.key}><th colspan={shown.length + 1}>{row.group.label} <span class="muted">({row.group.persons.length})</span></th></tr>
            {:else}
              {@const p = row.person}
              <tr class="row" use:virt.measure={row.key}>
                <td><span class="sex {p.sex}"></span><button class="person" onclick={() => go(p.id)}>{@render hl(p.name)}</button></td>
                {#each shown as k (k)}<td>{@render hl(p[k])}</td>{/each}
              </tr>
            {/if}
          {/each}
          {#if virt.range.bottom}<tr class="spacer" aria-hidden="true"><td colspan={shown.length + 1} style:height="{virt.range.bottom}px"></td></tr>{/if}
        </tbody>
      </table>
      {#if words.length && !count}<p class="muted empty">{tx().nothing}</p>{/if}
    {/if}
  </div>
  {#snippet footer()}
    <span class="count muted" data-count>
      {#if list}{#if words.length}{tx().personsShown(count, people.length)}{#if count}{" · "}{tx().onlyShown}{/if}{:else}{tx().persons(count)}{/if}{/if}
    </span>
    <button onclick={() => saveText(app, tsv(), title(), "tsv")} disabled={!count}>{tx().saveExcel}</button>
    <button onclick={() => savePdf(app, doc())} disabled={!count}>{tx().savePdf}</button>
    <button onclick={() => printPdf(app, doc())} disabled={!count}>{tx().print}</button>
    <button class="primary" onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .controls { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin-bottom: 0.6rem; }
  .controls > input { flex: 1 1 12rem; min-width: 0; }
  .switch { display: inline-flex; border: 1px solid var(--border-strong); border-radius: var(--radius); overflow: hidden; }
  .switch button { border: none; border-radius: 0; background: transparent; color: var(--muted); }
  .switch button.on { background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--accent); font-weight: 600; }
  .drop { position: relative; }
  .root { display: flex; gap: 0.3rem; }
  .root span { max-width: 11rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .popup {
    position: absolute; top: calc(100% + 0.3rem); right: 0; z-index: 3; display: flex; flex-direction: column; gap: 0.35rem; padding: 0.6rem 0.8rem;
    background: var(--panel); border: 1px solid var(--border-strong); border-radius: var(--radius); box-shadow: var(--shadow-lg); white-space: nowrap;
  }
  .popup label { display: flex; gap: 0.45rem; align-items: center; font-size: 0.9rem; }
  .picker { display: block; width: 20rem; }
  /* stálá výška: při psaní do hledání se okno nesmí zmenšovat a poskakovat */
  .scroll { height: 55vh; overflow: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  table { table-layout: fixed; border-collapse: collapse; width: 100%; font-size: 0.85rem; }
  th, td { text-align: left; padding: 0.3rem 0.5rem; border-bottom: 1px solid var(--border); vertical-align: top; overflow-wrap: break-word; }
  thead th { position: sticky; top: 0; z-index: 1; background: var(--panel); border-bottom: none; box-shadow: inset 0 -1px var(--border); }
  thead button { padding: 0; border: none; background: none; color: var(--muted); font-size: 0.8rem; font-weight: 600; text-align: left; }
  thead button:hover, thead button.on { color: var(--accent); }
  .arrow { display: inline-block; width: 1em; margin-left: 0.25em; font-size: 0.7em; }
  .group th { background: color-mix(in srgb, var(--accent) 10%, var(--panel)); font-weight: 600; }
  .row:hover { background: color-mix(in srgb, var(--accent) 6%, transparent); }
  .spacer td { padding: 0; border: none; }
  .sex { display: inline-block; width: 0.5rem; height: 0.5rem; margin-right: 0.4rem; border-radius: 50%; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .person { display: inline; border: none; background: transparent; padding: 0; color: var(--accent); text-align: left; white-space: normal; }
  .person:hover { text-decoration: underline; }
  mark { background: var(--warn-bg, #ffe28a); color: inherit; border-radius: 2px; }
  .empty { padding: 0 0.6rem; }
  .count { flex: 1; align-self: center; font-size: 0.85rem; }
  .muted { color: var(--muted); }
  .error { color: var(--danger); }
</style>
