<script lang="ts" module>
  import { shownSurname } from "$lib/nameDisplay.svelte";
  /** Hlavní osoba a posunutí seznamu při posledním přechodu na osobu (do zavření programu). */
  let remembered: { root: number | null; scroll: number } | null = null;
</script>

<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Seznam osob po generacích vzhledem ke zvolené osobě (nebo abecedně či
  // chronologicky) s volbou sloupců, tiskem, PDF a uložením pro Excel.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "$lib/Modal.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import type { FeatureProps } from "../types";
  import { errorText, printPdf, savePdf, saveText, type Block, type PdfDocument } from "../anniversaries/calendar";

  interface ListPerson {
    id: number;
    name: string;
    sex: string;
    ident: string;
    birth: string;
    birth_place: string;
    death: string;
    death_place: string;
    residence: string;
    education: string;
    occupation: string;
  }
  interface ListGroup {
    label: string;
    generation: number | null;
    persons: ListPerson[];
  }
  interface PersonList {
    root: string | null;
    groups: ListGroup[];
  }
  type ColumnKey = Exclude<keyof ListPerson, "id" | "sex" | "name">;

  const COLUMNS: { key: ColumnKey; readonly label: string; width: number }[] = (
    [
      ["ident", 0.6],
      ["birth", 1.2],
      ["birth_place", 1.4],
      ["death", 1.2],
      ["death_place", 1.4],
      ["residence", 1.4],
      ["education", 1.4],
      ["occupation", 1.4],
    ] as [ColumnKey, number][]
  ).map(([key, width]) => ({
    key,
    width,
    get label() {
      return tx().columns[key];
    },
  }));

  let { app, onclose }: FeatureProps = $props();

  const prefs = (() => {
    try {
      return JSON.parse(localStorage.getItem("personList") ?? "{}");
    } catch {
      return {};
    }
  })();
  let order = $state<"generations" | "alphabetical" | "chronological">(prefs.order ?? "generations");
  let shown = $state<ColumnKey[]>(prefs.columns ?? ["birth", "birth_place", "death", "death_place"]);
  $effect(() => localStorage.setItem("personList", JSON.stringify({ order, columns: shown })));

  // výchozí hlavní osoba je vybraná osoba v okně (jen při otevření)
  // po přechodu na osobu se okno zavře; při dalším otevření je seznam jako předtím
  const initial = (() => remembered?.root ?? app.selected ?? app.people[0]?.id ?? null)();
  let root = $state<number | null>(initial);
  let picking = $state(false);
  let list = $state<PersonList | null>(null);
  let error = $state("");

  $effect(() => {
    void app.version;
    const r = root;
    const o = order;
    invoke<PersonList>("calendar_person_list", { root: r, order: o })
      .then((l) => (list = l))
      .catch((e) => (error = errorText(e)));
  });

  const cols = $derived(COLUMNS.filter((c) => shown.includes(c.key)));
  const count = $derived(list?.groups.reduce((n, g) => n + g.persons.length, 0) ?? 0);
  const rootName = $derived(app.people.find((p) => p.id === root));

  function toggle(key: ColumnKey) {
    shown = shown.includes(key) ? shown.filter((k) => k !== key) : COLUMNS.map((c) => c.key).filter((k) => k === key || shown.includes(k));
  }

  function title(): string {
    const base = tx().titles[order];
    return `${base} – ${app.tree?.name ?? ""}`;
  }

  function doc(): PdfDocument {
    const blocks: Block[] = [];
    for (const g of list?.groups ?? []) {
      if (g.label) blocks.push({ type: "heading", text: `${g.label} (${g.persons.length})` });
      blocks.push({
        type: "table",
        columns: [{ title: tx().name, width: 2.6 }, ...cols.map((c) => ({ title: c.label, width: c.width }))],
        rows: g.persons.map((p) => [p.name, ...cols.map((c) => p[c.key])]),
      });
    }
    return {
      title: title(),
      subtitle: order === "generations" && list?.root ? tx().mainPerson(list.root) : tx().personCount(count),
      landscape: cols.length > 4,
      blocks,
    };
  }

  function tsv(): string {
    const head = [...(order === "generations" ? [tx().generation] : []), tx().name, ...cols.map((c) => c.label)];
    const clean = (s: string) => s.replace(/[\t\r\n]+/g, " ");
    const rows = (list?.groups ?? []).flatMap((g) =>
      g.persons.map((p) => [...(order === "generations" ? [g.label] : []), p.name, ...cols.map((c) => p[c.key])].map(clean).join("\t")),
    );
    return [head.join("\t"), ...rows].join("\n") + "\n";
  }

  let scroller = $state<HTMLDivElement | null>(null);
  let restore = remembered?.scroll ?? null;
  $effect(() => {
    if (!list || !scroller || restore === null) return;
    scroller.scrollTop = restore;
    restore = null;
  });

  function go(id: number) {
    remembered = { root, scroll: scroller?.scrollTop ?? 0 };
    app.go(id);
    onclose();
  }
</script>

<Modal title={tx().title} {onclose} wide>
  <div class="controls">
    <select bind:value={order} aria-label={tx().sortLabel}>
      <option value="generations">{tx().orders.generations}</option>
      <option value="alphabetical">{tx().orders.alphabetical}</option>
      <option value="chronological">{tx().orders.chronological}</option>
    </select>
    {#if order === "generations"}
      <span>{tx().relativeTo}</span>
      <button onclick={() => (picking = !picking)}>{rootName ? `${rootName.given} ${shownSurname(rootName)}` : tx().pick} ▾</button>
    {/if}
  </div>
  {#if picking}
    <div class="picker">
      <PersonPicker people={app.people} bind:selected={root} />
      <button onclick={() => (picking = false)}>{tx().done}</button>
    </div>
  {/if}
  <div class="columns">
    <span class="muted">{tx().columnsLabel}</span>
    {#each COLUMNS as c (c.key)}
      <label><input type="checkbox" checked={shown.includes(c.key)} onchange={() => toggle(c.key)} /> {c.label}</label>
    {/each}
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  {#if !list}
    <p class="muted">{tx().loading}</p>
  {:else}
    <div class="scroll" bind:this={scroller}>
      <table>
        <thead><tr><th>{tx().name}</th>{#each cols as c (c.key)}<th>{c.label}</th>{/each}</tr></thead>
        {#each list.groups as g, gi (gi)}
          <tbody>
            {#if g.label}<tr class="group"><th colspan={cols.length + 1}>{g.label} <span class="muted">({g.persons.length})</span></th></tr>{/if}
            {#each g.persons as p (p.id)}
              <tr>
                <td><button class="person {p.sex}" onclick={() => go(p.id)}>{p.name}</button></td>
                {#each cols as c (c.key)}<td>{p[c.key]}</td>{/each}
              </tr>
            {/each}
          </tbody>
        {/each}
      </table>
    </div>
    <p class="muted small">{tx().persons(count)}</p>
  {/if}
  {#snippet footer()}
    <button onclick={() => saveText(app, tsv(), title(), "tsv")} disabled={!list}>{tx().saveExcel}</button>
    <button onclick={() => savePdf(app, doc())} disabled={!list}>{tx().savePdf}</button>
    <button onclick={() => printPdf(app, doc())} disabled={!list}>{tx().print}</button>
    <button class="primary" onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .controls, .columns { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin-bottom: 0.5rem; }
  .columns label { font-size: 0.85rem; }
  .picker { border: 1px solid var(--border); border-radius: 0.4rem; padding: 0.5rem; margin-bottom: 0.5rem; max-height: 16rem; overflow: auto; }
  .scroll { max-height: 55vh; overflow: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  table { border-collapse: collapse; width: 100%; font-size: 0.85rem; }
  th, td { text-align: left; padding: 0.2rem 0.45rem; border-bottom: 1px solid var(--border); vertical-align: top; }
  thead th { position: sticky; top: 0; background: var(--panel); z-index: 1; }
  .group th { background: color-mix(in srgb, var(--accent) 10%, var(--panel)); font-weight: 600; }
  .person { border: none; background: transparent; padding: 0; color: var(--accent); text-align: left; }
  .person:hover { text-decoration: underline; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error { color: var(--danger); }
</style>
