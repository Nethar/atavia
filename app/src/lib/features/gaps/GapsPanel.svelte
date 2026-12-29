<script lang="ts">
  // Co mi v rodokmenu chybí: úplnost vývodu vybrané osoby po generacích, kde
  // linie předků končí (s archivem, kde hledat rodiče) a komu chybí datum, místo
  // nebo pramen (i zvlášť u narození, svatby a úmrtí). Přehled je v levém sloupci, klik na osobu ukáže její kartu.
  // Výchozí osoba se pamatuje, takže klikání na předky přehled nepřepočítá.
  import { t } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Panel from "$lib/Panel.svelte";
  import { displayName, eventLabel, lifespan } from "$lib/labels";
  import type { FeatureProps } from "../types";
  import { homeOf } from "../home-person/home";
  import { tx as searchTx } from "../search-log/texts";
  import { tx } from "./texts";
  import { GAP_LISTS, PERSON_LISTS, SOURCE_LISTS, type GapList, type PersonList, type SourceList, type TreeGaps } from "./types";
  import { coveragePercent } from "../coverage/coverage";
  import { missingRequest, type MissingFilter } from "../coverage/request.svelte";
  import { tx as coverageTx } from "../coverage/texts";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  // vybraná osoba, jinak domovská
  let root = $state<number | null>(untrack(() => app.selected ?? homeOf(app.tree)));
  let gaps = $state<TreeGaps | null>(null);
  let list = $state<GapList>("ends");
  let error = $state("");

  $effect(() => {
    const person = root;
    void app.version;
    if (person === null) {
      gaps = null;
      return;
    }
    invoke<TreeGaps | null>("tree_gaps", { person })
      .then((g) => (gaps = g))
      .catch((e) => (error = errorText(e)));
  });

  /** Jen předci chybějící v některé generaci (klik na „zbývá“ tady nebo v Pokrytí). */
  let only = $state<MissingFilter | null>(null);
  $effect(() => {
    if (!missingRequest.filter) return;
    only = missingRequest.filter;
    missingRequest.filter = null;
    root = only.person;
    list = "ends";
  });
  function showMissing(generation: number) {
    only = { person: root!, from: generation, to: generation };
    list = "ends";
  }
  const filter = $derived(only && only.person === root ? only : null);
  // rodiče chybějící v generaci g chybí předkům z generace g − 1
  const ends = $derived(
    (gaps?.ends ?? []).filter((e) => !filter || e.generations.some((g) => g + 1 >= filter.from && (filter.to === null || g + 1 <= filter.to))),
  );

  const count = (g: TreeGaps, l: GapList) => g[l].length;
  const isPersonList = (l: GapList): l is PersonList => (PERSON_LISTS as readonly string[]).includes(l);
  const isSourceList = (l: GapList): l is SourceList => (SOURCE_LISTS as readonly string[]).includes(l);
  const people = $derived(gaps && isPersonList(list) ? gaps[list] : []);
  const sourceGaps = $derived(gaps && isSourceList(list) ? gaps[list] : []);
  const recordName = (kind: string) => (kind ? eventLabel(kind) : tx().wholePerson);
  // ztráta předků: kolik známých míst ve vývodu obsadili opakovaní předci
  const slotsKnown = $derived(gaps ? gaps.generations.reduce((n, g) => n + g.known, 0) : 0);
  const slotsRepeated = $derived(gaps ? gaps.generations.reduce((n, g) => n + g.repeated, 0) : 0);
  const percent = (known: number, expected: number) => (known / expected) * 100;
</script>

{#snippet searched(id: number)}
  {@const s = gaps?.searches[id]}
  {#if s}<span class="tip small" data-searched>{searchTx().summary(s.done, s.todo)}</span>{/if}
{/snippet}

<Panel title={tx().title} {onclose}>
  {#if root === null}
    <p class="muted">{tx().noPerson}</p>
  {:else if error}
    <p class="error">{error}</p>
  {:else if gaps}
    <div class="row">
      <span>{tx().rootLine(displayName(gaps.root), gaps.ancestors)}</span>
      <span class="spacer"></span>
      {#if app.selected !== null && app.selected !== root}
        <button class="small-btn" onclick={() => (root = app.selected)} title={tx().useSelectedTitle}>{tx().useSelected}</button>
      {/if}
    </div>

    <table class="gens">
      <tbody>
        {#each gaps.generations as g (g.generation)}
          <tr>
            <td class="gen">{tx().generation(g.generation)}</td>
            <td class="num">{g.known} / {g.expected}</td>
            {#if slotsRepeated}
              <td class="num rep" title={tx().repeatedTitle(g.repeated)}>{g.repeated ? `↻ ${g.repeated}` : ""}</td>
            {/if}
            <td class="bar"><span style="width: {percent(g.known, g.expected)}%"></span></td>
            <td class="num pct">{coveragePercent(g.known, g.expected)}</td>
            <td class="num left">{#if g.remaining}<button class="link" onclick={() => showMissing(g.generation)} title={coverageTx().remainingTitle}>{coverageTx().remaining(String(g.remaining))}</button>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if slotsRepeated}
      <p class="collapse small">{tx().collapse(Math.round((slotsRepeated / slotsKnown) * 100), slotsRepeated, slotsKnown)}</p>
    {/if}

    <div class="row">
      <select bind:value={list} aria-label={tx().listLabel}>
        {#each GAP_LISTS as l (l)}
          <option value={l}>{tx().lists[l]} ({count(gaps, l)})</option>
        {/each}
      </select>
    </div>

    {#if list === "ends"}
      {#if filter}
        <p class="only" data-only>
          <span>{filter.to === null ? coverageTx().onlyOlder(filter.from) : coverageTx().onlyGeneration(filter.from)}</span>
          <button class="link" onclick={() => (only = null)}>{coverageTx().showAll}</button>
        </p>
      {/if}
      {#if filter && ends.length === 0}
        <p class="ok">{coverageTx().noneHere}</p>
      {:else if gaps.ends.length === 0}
        <p class="ok">{tx().noEnds}</p>
      {:else}
        <ul class="items">
          {#each ends as e (e.person.id)}
            <li>
              <button onclick={() => app.go(e.person.id)} title={tx().showCard}>
                <span class="who">
                  <span class="sex {e.person.sex}"></span>
                  {displayName(e.person)} <span class="muted small">{lifespan(e.person)}</span>
                </span>
                <span class="msg">
                  <span class="kind small">{e.missing_father && e.missing_mother ? tx().missingBoth : e.missing_father ? tx().missingFather : tx().missingMother}</span>
                  {tx().generationShort(e.generation)}
                </span>
                <span class="tip small">{tx().tip(e.birth_year, e.place, e.archive?.name ?? null)}</span>
                {@render searched(e.person.id)}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {:else if list === "repeated"}
      {#if gaps.repeated.length === 0}
        <p class="ok">{tx().noRepeated}</p>
      {:else}
        <ul class="items">
          {#each gaps.repeated as r (r.person.id)}
            <li>
              <button onclick={() => app.go(r.person.id)} title={tx().showCard}>
                <span class="who">
                  <span class="sex {r.person.sex}"></span>
                  {displayName(r.person)} <span class="muted small">{lifespan(r.person)}</span>
                </span>
                <span class="msg">{tx().repeatedItem(r.slots, r.generation)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {:else if isSourceList(list)}
      {#if sourceGaps.length === 0}
        <p class="ok">{list === "no_source_image" ? tx().allImages : tx().allSourced}</p>
      {:else}
        <ul class="items">
          {#each sourceGaps as g (g.family === null ? `p${g.person.id}` : `f${g.family}`)}
            <li>
              <button onclick={() => app.go(g.person.id)} title={tx().showCard}>
                <span class="who">
                  <span class="sex {g.person.sex}"></span>
                  <span>{displayName(g.person)}{#if g.partner}{" ⚭ "}{displayName(g.partner)}{:else}{" "}<span class="muted small">{lifespan(g.person)}</span>{/if}</span>
                </span>
                {#if g.records.length}
                  <span class="msg small">{g.records.map(recordName).join(", ")}</span>
                {:else if g.general}
                  <span class="tip small">{tx().generalSource}</span>
                {/if}
                {#if g.family === null}{@render searched(g.person.id)}{/if}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {:else if people.length === 0}
      <p class="ok">{tx().allFilled}</p>
    {:else}
      <ul class="items">
        {#each people as p (p.id)}
          <li>
            <button onclick={() => app.go(p.id)} title={tx().showCard}>
              <span class="who">
                <span class="sex {p.sex}"></span>
                {displayName(p)} <span class="muted small">{lifespan(p)}</span>
              </span>
              {@render searched(p.id)}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <p class="muted small">{tx().hint}</p>
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Panel>

<style>
  .row { display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.5rem; }
  .spacer { flex: 1; }
  .small-btn { font-size: 0.8rem; padding: 0.15rem 0.5rem; }
  .gens { width: 100%; border-collapse: collapse; margin-bottom: 0.75rem; font-size: 0.88rem; }
  .gens td { padding: 0.15rem 0.3rem; }
  .gen { white-space: nowrap; }
  .num { text-align: right; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .pct { width: 3.2rem; color: var(--muted); }
  .rep { width: 2.6rem; color: var(--muted); }
  .collapse { margin: -0.4rem 0 0.75rem; }
  .bar { width: 28%; }
  .left { width: 4.8rem; }
  .link { border: none; background: none; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; }
  .only { display: flex; justify-content: space-between; gap: 0.5rem; margin: 0 0 0.5rem; padding: 0.35rem 0.6rem; border-radius: 0.4rem; background: var(--selected); font-size: 0.88rem; }
  .bar span { display: block; height: 0.55rem; border-radius: 0.3rem; background: var(--accent); min-width: 1px; }
  .items { list-style: none; margin: 0; padding: 0; max-height: 26rem; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  .items button {
    width: 100%; text-align: left; border: none; border-radius: 0; background: transparent; padding: 0.4rem 0.6rem;
    display: flex; flex-direction: column; gap: 0.1rem;
  }
  .items li + li button { border-top: 1px solid var(--border); }
  .items button:hover { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .who { display: flex; align-items: center; gap: 0.4rem; font-weight: 600; }
  .msg { font-size: 0.9rem; }
  .tip { color: var(--muted); }
  .kind { display: inline-block; padding: 0 0.35rem; margin-right: 0.3rem; border-radius: 0.3rem; background: var(--warn-bg); color: var(--warn-ink); }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .muted { color: var(--muted); font-weight: normal; }
  .small { font-size: 0.8rem; }
  .ok { color: var(--ok); }
  .error { color: var(--danger); }
</style>
