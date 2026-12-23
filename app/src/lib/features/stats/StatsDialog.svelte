<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Statistika rodokmenu a tabulky četností jmen a příjmení s grafy.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "$lib/Modal.svelte";
  import YearGrid from "./YearGrid.svelte";
  import Rankings from "./Rankings.svelte";
  import FamilyRecords from "./FamilyRecords.svelte";
  import ChildMortality from "./ChildMortality.svelte";
  import BirthsChart from "./BirthsChart.svelte";
  import PedigreeFillView from "./PedigreeFill.svelte";
  import { homeOf } from "../home-person/home";
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { calendarBlocks } from "./highlights";
  import type { FeatureProps } from "../types";
  import { errorText, months, printPdf, savePdf, saveText, today, weekdays, type Block, type PdfDocument } from "../anniversaries/calendar";
  import {
    ageText,
    blocksToText,
    fillBlocks,
    NAME_FIELDS,
    percent,
    SEXES,
    statsBlocks,
    years,
    type NameField,
    type NameFrequencies,
    type PedigreeFill,
    type PersonAge,
    type SexFilter,
    type TreeStatistics,
  } from "./stats";

  let { app, onclose }: FeatureProps = $props();

  type Tab = "overview" | "year" | "calendar" | "rankings" | "pedigree" | "names";
  let tab = $state<Tab>((localStorage.getItem("statsTab") as Tab) ?? "overview");
  $effect(() => localStorage.setItem("statsTab", tab));
  let error = $state("");

  let stats = $state<TreeStatistics | null>(null);
  $effect(() => {
    void app.version;
    invoke<TreeStatistics>("calendar_statistics", { today: today() })
      .then((s) => (stats = s))
      .catch((e) => (error = errorText(e)));
  });

  // zaplněnost vývodu: hlavní osoba, nebo osoba vybraná v seznamu
  const home = $derived(homeOf(app.tree));
  let useSelected = $state(false);
  const root = $derived(useSelected ? (app.selected ?? home) : (home ?? app.selected));
  const nameOf = (id: number | null) => {
    const p = app.people.find((x) => x.id === id);
    return p ? [p.given, shownSurname(p)].filter(Boolean).join(" ") || t().common.noName : "";
  };
  let fill = $state<PedigreeFill | null>(null);
  $effect(() => {
    void app.version;
    const person = root;
    fill = null;
    if (tab !== "pedigree" || person === null) return;
    invoke<PedigreeFill>("calendar_pedigree_fill", { person })
      .then((f) => {
        if (person === root) fill = f;
      })
      .catch((e) => (error = errorText(e)));
  });

  // četnosti jmen
  const prefs = (() => {
    try {
      return JSON.parse(localStorage.getItem("nameFrequency") ?? "{}");
    } catch {
      return {};
    }
  })();
  let field = $state<NameField>(prefs.field ?? "given");
  let sex = $state<SexFilter>(prefs.sex ?? "all");
  let splitGiven = $state<boolean>(prefs.splitGiven ?? false);
  let mergeFemale = $state<boolean>(prefs.mergeFemale ?? true);
  let limit = $state<number>(prefs.limit ?? 30);
  let names = $state<NameFrequencies | null>(null);
  $effect(() => {
    localStorage.setItem("nameFrequency", JSON.stringify({ field, sex, splitGiven, mergeFemale, limit }));
  });
  $effect(() => {
    void app.version;
    const options = { field, sex, split_given: splitGiven, merge_female_forms: mergeFemale };
    invoke<NameFrequencies>("calendar_name_frequencies", { options })
      .then((n) => (names = n))
      .catch((e) => (error = errorText(e)));
  });
  const shown = $derived(names ? (limit ? names.rows.slice(0, limit) : names.rows) : []);
  const maxCount = $derived(Math.max(1, ...shown.map((r) => r.count)));

  function go(id: number) {
    app.go(id);
    onclose();
  }

  const title = $derived(tx().docTitle(app.tree?.name ?? ""));
  function namesTitle() {
    return tx().namesTitle(tx().fields[field], tx().sexes[sex], app.tree?.name ?? "");
  }
  function namesBlocks(): Block[] {
    if (!names) return [];
    return [
      { type: "text", text: tx().namesSummary(names.total, names.distinct) },
      {
        type: "bars",
        bars: shown.map((r) => ({ label: r.name, value: r.count, text: `${r.count} (${percent(r.percent)})` })),
      },
    ];
  }
  function currentDoc(): PdfDocument | null {
    if (tab === "names") return names ? { title: namesTitle(), blocks: namesBlocks() } : null;
    if (tab === "pedigree") return fill ? { title: tx().fillTitle(nameOf(root)), blocks: fillBlocks(fill) } : null;
    if (!stats) return null;
    const subtitle = tx().stateAt(t().dates.numeric(today().day, today().month, today().year));
    if (tab === "year") return { title: tx().yearTitle(app.tree?.name ?? ""), subtitle, landscape: true, blocks: calendarBlocks(stats.highlights) };
    return { title, subtitle, blocks: statsBlocks(stats) };
  }
  function exportPdf(print: boolean) {
    const doc = currentDoc();
    if (doc) (print ? printPdf : savePdf)(app, doc);
  }
  function exportText() {
    const doc = currentDoc();
    if (!doc) return;
    if (tab === "names" && names) {
      const rows = (limit ? names.rows.slice(0, limit) : names.rows).map((r) => `${r.name}\t${r.count}\t${r.men}\t${r.women}\t${r.percent.toFixed(1)}`);
      saveText(app, [tx().tableHeader, ...rows].join("\n") + "\n", doc.title, "tsv");
    } else saveText(app, blocksToText(doc.title, doc.blocks), doc.title);
  }
</script>

{#snippet who(a: PersonAge | null)}
  {#if a}<button class="person" onclick={() => go(a.person.id)}>{a.person.name}</button> <span class="muted">({a.age})</span>{:else}<span class="muted">–</span>{/if}
{/snippet}

{#snippet bars(rows: [number, number, number][], labels: string[], col: number, heading: string)}
  {@const max = Math.max(1, ...rows.map((r) => r[col]))}
  <div class="chart">
    <h4>{heading}</h4>
    {#each rows as r, i (i)}
      <div class="bar-row" title="{labels[i]}: {r[col]}">
        <span class="bar-label">{labels[i]}</span>
        <span class="bar-track"><span class="bar" style:width="{(r[col] / max) * 100}%"></span></span>
        <span class="bar-value">{r[col]}</span>
      </div>
    {/each}
  </div>
{/snippet}

<Modal title={tx().title} {onclose} wide>
  <div class="tabs" role="tablist">
    <button role="tab" class:active={tab === "overview"} onclick={() => (tab = "overview")}>{tx().tabOverview}</button>
    <button role="tab" class:active={tab === "year"} onclick={() => (tab = "year")}>{tx().tabYear}</button>
    <button role="tab" class:active={tab === "calendar"} onclick={() => (tab = "calendar")}>{tx().tabCalendar}</button>
    <button role="tab" class:active={tab === "rankings"} onclick={() => (tab = "rankings")}>{tx().tabRankings}</button>
    <button role="tab" class:active={tab === "pedigree"} onclick={() => (tab = "pedigree")}>{tx().tabPedigree}</button>
    <button role="tab" class:active={tab === "names"} onclick={() => (tab = "names")}>{tx().tabNames}</button>
  </div>
  {#if error}<p class="error">{error}</p>{/if}

  {#if tab !== "names" && tab !== "pedigree" && !stats}
    <p class="muted">{tx().computing}</p>
  {:else if tab === "overview" && stats}
    <div class="tiles">
      <div class="tile"><strong>{stats.people}</strong><span>{tx().tilePeople(stats.living)}</span></div>
      <div class="tile"><strong>{stats.men}</strong><span>{tx().tileMen(stats.men_living)}</span></div>
      <div class="tile"><strong>{stats.women}</strong><span>{tx().tileWomen(stats.women_living)}</span></div>
      <div class="tile"><strong>{stats.generations}</strong><span>{tx().tileGenerations}</span></div>
      <div class="tile"><strong>{stats.marriages}</strong><span>{tx().tileMarriages(stats.divorces)}</span></div>
      <div class="tile"><strong>{stats.places}</strong><span>{tx().tilePlaces}</span></div>
    </div>
    {#if stats.earliest_birth}
      <p class="small">
        {tx().earliest} {@render who(stats.earliest_birth)}, {tx().latest} {@render who(stats.latest_birth)}
      </p>
    {/if}
    <table class="grid">
      <thead><tr><th></th>{#each stats.groups as g (g.label)}<th>{g.label}</th>{/each}</tr></thead>
      <tbody>
        <tr><th>{tx().oldestDeceased}</th>{#each stats.groups as g (g.label)}<td>{@render who(g.oldest_deceased)}</td>{/each}</tr>
        <tr><th>{tx().youngestDeceased}</th>{#each stats.groups as g (g.label)}<td>{@render who(g.youngest_deceased)}</td>{/each}</tr>
        <tr><th>{tx().oldestLiving}</th>{#each stats.groups as g (g.label)}<td>{@render who(g.oldest_living)}</td>{/each}</tr>
        <tr><th>{tx().youngestLiving}</th>{#each stats.groups as g (g.label)}<td>{@render who(g.youngest_living)}</td>{/each}</tr>
        <tr><th>{tx().avgLifespan}</th>{#each stats.groups as g (g.label)}<td title={tx().fromPeople(g.lifespan_count)}>{years(g.avg_lifespan)}</td>{/each}</tr>
        <tr><th>{tx().avgFirstMarriage}</th>{#each stats.groups as g (g.label)}<td title={tx().fromPeople(g.first_marriage_count)}>{years(g.avg_first_marriage)}</td>{/each}</tr>
        <tr><th>{tx().avgFirstChild}</th>{#each stats.groups as g (g.label)}<td title={tx().fromPeople(g.first_child_count)}>{years(g.avg_first_child)}</td>{/each}</tr>
        <tr><th>{tx().commonName}</th>{#each stats.groups as g (g.label)}<td>{g.common_names.length ? `${g.common_names.join(", ")} (${g.common_name_count}×)` : "–"}</td>{/each}</tr>
      </tbody>
    </table>
    {#if stats.records.length}
      <h3>{tx().records}</h3>
      <table class="grid">
        <tbody>
          {#each stats.records as r (r.label)}
            <tr>
              <th>{r.label}</th>
              <td>{r.value}</td>
              <td>{#each r.persons as p, i (p.id)}{#if i > 0}{", "}{/if}<button class="person" onclick={() => go(p.id)}>{p.name}</button>{/each}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    {#if stats.highlights.family_records.length}
      <FamilyRecords groups={stats.highlights.family_records} {go} />
    {/if}
    {#if stats.highlights.child_mortality.total}
      <ChildMortality data={stats.highlights.child_mortality} {go} />
    {/if}
    {#if stats.births.total}
      <BirthsChart data={stats.births} />
    {/if}
    {#if stats.centuries.length > 1}
      <h3>{tx().centuries}</h3>
      <table class="grid narrow">
        <thead><tr><th>{tx().century}</th><th class="num">{tx().born}</th><th class="num">{tx().avgLifespan}</th></tr></thead>
        <tbody>
          {#each stats.centuries as c (c.label)}<tr><td>{c.label}</td><td class="num">{c.births}</td><td class="num">{years(c.avg_lifespan)}</td></tr>{/each}
        </tbody>
      </table>
    {/if}
    <p class="muted small">
      {tx().noteShort}
      {#if stats.ignored_old_living}
        {tx().ignoredOld(stats.ignored_old_living)}
      {/if}
    </p>
  {:else if tab === "year" && stats}
    <YearGrid data={stats.highlights} {go} />
  {:else if tab === "rankings" && stats}
    <Rankings data={stats.highlights} {go} />
  {:else if tab === "pedigree"}
    {#if root === null}
      <p class="muted">{tx().fillNoPerson}</p>
    {:else}
      {#if home !== null && app.selected !== null && app.selected !== home}
        <div class="controls" role="radiogroup" aria-label={tx().tabPedigree}>
          <label><input type="radio" bind:group={useSelected} value={false} /> {tx().fillHome(nameOf(home))}</label>
          <label><input type="radio" bind:group={useSelected} value={true} /> {tx().fillSelected(nameOf(app.selected))}</label>
        </div>
      {:else}
        <p><strong>{nameOf(root)}</strong></p>
      {/if}
      {#if fill}<PedigreeFillView data={fill} />{:else}<p class="muted">{tx().computing}</p>{/if}
    {/if}
  {:else if tab === "calendar" && stats}
    {#if stats.trivia.length}
      <ul class="trivia">{#each stats.trivia as t (t)}<li>{t}</li>{/each}</ul>
    {:else}
      <p class="muted">{tx().fewDates}</p>
    {/if}
    <div class="charts">
      {@render bars(stats.months, months(), 0, tx().birthsByMonth)}
      {@render bars(stats.months, months(), 1, tx().deathsByMonth)}
      {@render bars(stats.months, months(), 2, tx().weddingsByMonth)}
      {@render bars(stats.weekdays, weekdays(), 0, tx().birthsByDay)}
      {@render bars(stats.weekdays, weekdays(), 1, tx().deathsByDay)}
      {@render bars(stats.weekdays, weekdays(), 2, tx().weddingsByDay)}
    </div>
    <p class="muted small">{tx().exactOnly}</p>
  {:else if tab === "names"}
    <div class="controls">
      <select bind:value={field} aria-label={tx().whatLabel}>
        {#each NAME_FIELDS as k (k)}<option value={k}>{tx().fields[k]}</option>{/each}
      </select>
      <select bind:value={sex} aria-label={tx().who}>
        {#each SEXES as k (k)}<option value={k}>{tx().sexes[k]}</option>{/each}
      </select>
      <select bind:value={limit} aria-label={tx().howMany}>
        <option value={10}>{tx().top(10)}</option>
        <option value={30}>{tx().top(30)}</option>
        <option value={100}>{tx().top(100)}</option>
        <option value={0}>{tx().all}</option>
      </select>
      {#if field === "given"}
        <label><input type="checkbox" bind:checked={splitGiven} /> {tx().splitGiven}</label>
      {:else}
        <label title={tx().mergeFemaleTitle}><input type="checkbox" bind:checked={mergeFemale} /> {tx().mergeFemale}</label>
      {/if}
    </div>
    {#if names}
      <p class="muted small">{tx().namesSummaryShort(names.total, names.distinct)}</p>
      <table class="freq">
        <thead><tr><th>{tx().name}</th><th class="num">{tx().count}</th><th></th><th class="num">{tx().men}</th><th class="num">{tx().women}</th></tr></thead>
        <tbody>
          {#each shown as r (r.name)}
            <tr title="{r.name}: {r.count} ({percent(r.percent)})">
              <td>{r.name}</td>
              <td class="num">{r.count}</td>
              <td class="bar-cell"><span class="bar" style:width="{(r.count / maxCount) * 80}%"></span><span class="pct">{percent(r.percent)}</span></td>
              <td class="num muted">{r.men}</td>
              <td class="num muted">{r.women}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="muted">{tx().computing}</p>
    {/if}
  {/if}

  {#snippet footer()}
    <button onclick={exportText}>{tab === "names" ? tx().saveTable : tx().saveText}</button>
    <button onclick={() => exportPdf(false)}>{tx().savePdf}</button>
    <button onclick={() => exportPdf(true)}>{tx().print}</button>
    <button class="primary" onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  h3 { margin: 1rem 0 0.4rem; font-size: 0.95rem; }
  h4 { margin: 0 0 0.3rem; font-size: 0.85rem; font-weight: 600; }
  .tabs { display: flex; flex-wrap: wrap; gap: 0.25rem; margin-bottom: 0.75rem; border-bottom: 1px solid var(--border); }
  .tabs button { border: none; border-bottom: 2px solid transparent; border-radius: 0; background: transparent; }
  .tabs button.active { border-bottom-color: var(--accent); font-weight: 600; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(8rem, 1fr)); gap: 0.5rem; margin-bottom: 0.75rem; }
  .tile { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.7rem; display: flex; flex-direction: column; }
  .tile strong { font-size: 1.4rem; font-variant-numeric: tabular-nums; }
  .tile span { font-size: 0.8rem; color: var(--muted); }
  table { border-collapse: collapse; width: 100%; }
  .grid th, .grid td { text-align: left; vertical-align: top; padding: 0.3rem 0.4rem; border-bottom: 1px solid var(--border); font-size: 0.88rem; }
  .grid tbody th { font-weight: 500; color: var(--muted); width: 13rem; }
  .grid.narrow { width: auto; }
  .num { text-align: right !important; font-variant-numeric: tabular-nums; }
  .person { border: none; background: transparent; padding: 0; color: var(--accent); text-align: left; }
  .person:hover { text-decoration: underline; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error { color: var(--danger); }
  .trivia { margin: 0 0 0.75rem; padding-left: 1.2rem; }
  .charts { display: grid; grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr)); gap: 1rem 1.5rem; }
  .bar-row { display: grid; grid-template-columns: 5.5rem 1fr 2rem; gap: 0.4rem; align-items: center; font-size: 0.8rem; height: 1.15rem; }
  .bar-label { color: var(--muted); }
  .bar-track { height: 0.7rem; }
  .bar { display: block; height: 100%; min-width: 0; background: var(--accent); border-radius: 0 4px 4px 0; }
  .bar-value { text-align: right; font-variant-numeric: tabular-nums; }
  .controls { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin-bottom: 0.4rem; }
  .freq th, .freq td { padding: 0.2rem 0.4rem; border-bottom: 1px solid var(--border); font-size: 0.88rem; text-align: left; }
  .bar-cell { width: 45%; position: relative; }
  .bar-cell .bar { height: 0.7rem; display: inline-block; vertical-align: middle; }
  .pct { margin-left: 0.4rem; font-size: 0.75rem; color: var(--muted); }
</style>
