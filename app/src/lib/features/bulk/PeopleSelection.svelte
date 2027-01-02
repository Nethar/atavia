<script lang="ts">
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  import { tx as stx } from "../search/texts";
  // Výběr osob se zaškrtáváním a pomocníky (vše, nic, obrátit, přidat předky, potomky,
  // partnery, sourozence, skupinu), jako v hromadném mazání v Ancestry 1.
  import { invoke } from "@tauri-apps/api/core";
  import type { Snippet } from "svelte";
  import { lifespan } from "$lib/labels";
  import type { PersonSummary } from "$lib/types";
  import { VirtualRows } from "$lib/virtualRows.svelte";
  import { EXPANDS, errorText, fold, type Expand, type GroupInfo } from "../search/api";

  let {
    people,
    selected = $bindable(),
    onerror,
    picks,
    above,
    head,
    cells,
    only = null,
  }: {
    people: PersonSummary[];
    selected: Set<number>;
    onerror: (m: string) => void;
    /** Další tlačítka pro výběr. */
    picks?: Snippet;
    /** Řádek těsně nad seznamem (souhrn). */
    above?: Snippet;
    /** Záhlaví a obsah dalších sloupců seznamu. */
    head?: Snippet;
    cells?: Snippet<[PersonSummary]>;
    /** Zúžení seznamu (náhled změn). */
    only?: ((p: PersonSummary) => boolean) | null;
  } = $props();

  let groups = $state<GroupInfo[]>([]);
  let group = $state<number | "">("");
  let query = $state("");
  let onlySelected = $state(false);
  invoke<GroupInfo[]>("list_groups").then((g) => (groups = g)).catch(() => null);

  async function expand(how: Expand) {
    try {
      selected = new Set(await invoke<number[]>("expand_selection", { ids: [...selected], how }));
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function addGroup() {
    if (group === "") return;
    try {
      const ids = await invoke<number[]>("group_members", { id: group });
      selected = new Set([...selected, ...ids]);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  function toggle(id: number, on: boolean) {
    const s = new Set(selected);
    if (on) s.add(id);
    else s.delete(id);
    selected = s;
  }

  const name = (p: PersonSummary) => [shownSurname(p), p.given].filter(Boolean).join(" ") || t().common.noName;
  const list = $derived.by(() => {
    const q = fold(query.trim());
    return people
      .filter((p) => (!onlySelected || selected.has(p.id)) && (!only || only(p)))
      .filter((p) => !q || fold(`${p.given} ${p.surname} ${p.birth_surname} ${p.birth ?? ""} ${p.ident}`).includes(q))
      .map((p) => ({ person: p, key: `p${p.id}` }));
  });
  // u velkého rodokmenu se kreslí jen viditelné řádky
  const virt = new VirtualRows(() => list, () => false);
  let listEl = $state<HTMLElement | null>(null);

  /** Po změně hledání nebo zúžení začíná seznam znovu nahoře. */
  $effect(() => {
    void [query, onlySelected, only];
    listEl?.scrollTo({ top: 0 });
    virt.scrollTop = 0;
  });
</script>

<div class="tools">
  <button onclick={() => (selected = new Set(people.map((p) => p.id)))}>{tx().selectAll}</button>
  <button onclick={() => (selected = new Set())}>{tx().selectNone}</button>
  <button onclick={() => (selected = new Set(people.filter((p) => !selected.has(p.id)).map((p) => p.id)))}>{tx().invert}</button>
  {@render picks?.()}
</div>
<div class="tools">
  <span class="muted small">{tx().addRelatives}</span>
  {#each EXPANDS as how}
    <button disabled={!selected.size} onclick={() => expand(how)}>{stx().expands[how]}</button>
  {/each}
  {#if groups.length}
    <span class="muted small">{tx().orGroup}</span>
    <select bind:value={group} aria-label={tx().group}>
      <option value="">…</option>
      {#each groups as g (g.id)}<option value={g.id}>{g.name} ({g.members})</option>{/each}
    </select>
    <button disabled={group === ""} onclick={addGroup}>{tx().addGroup}</button>
  {/if}
</div>
<div class="tools">
  <input class="grow" type="search" bind:value={query} placeholder={tx().searchPerson} aria-label={tx().searchPersonLabel} />
  <label class="small"><input type="checkbox" bind:checked={onlySelected} /> {tx().onlySelected}</label>
  <strong class="small">{tx().selected(selected.size, people.length)}</strong>
</div>
{@render above?.()}
<div class="table" class:columns={!!cells}>
  {#if head}<div class="head muted small">{@render head()}</div>{/if}
  <ul aria-label={tx().people} bind:this={listEl} use:virt.attach>
    {#if virt.range.top}<li aria-hidden="true" style:height="{virt.range.top}px"></li>{/if}
    {#each virt.visible as { person: p, key } (key)}
      <li use:virt.measure={key}>
        <label>
          <input type="checkbox" checked={selected.has(p.id)} onchange={(e) => toggle(p.id, e.currentTarget.checked)} />
          <span class="sex {p.sex}"></span>
          <span class="who"><span>{name(p)}</span> <span class="muted small">{lifespan(p)}</span></span>
          {@render cells?.(p)}
        </label>
      </li>
    {:else}
      <li class="muted small empty">{tx().nobody}</li>
    {/each}
    {#if virt.range.bottom}<li aria-hidden="true" style:height="{virt.range.bottom}px"></li>{/if}
  </ul>
</div>

<style>
  .tools { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; margin-bottom: 0.5rem; }
  .grow { flex: 1; }
  .table { border: 1px solid var(--border); border-radius: 0.4rem; overflow: hidden; }
  ul { list-style: none; margin: 0; padding: 0; height: 20rem; overflow-y: auto; scrollbar-gutter: stable; }
  label { display: grid; grid-template-columns: auto 0.6rem 1fr; gap: 0.5rem; align-items: center; padding: 0.25rem 0.6rem; }
  /* okno se souhrnem a seznamem se má vejít na obrazovku bez dvojího posouvání */
  .columns ul { height: clamp(9rem, 90vh - 33rem, 24rem); }
  .who { display: flex; justify-content: space-between; gap: 0.5rem; min-width: 0; }
  /* sloupce navíc (Dnes, Potom) musí sedět se záhlavím; šířka vlevo = políčko a tečka */
  .columns label, .head { display: grid; grid-template-columns: 1rem 0.6rem minmax(0, 5fr) minmax(0, 4fr) minmax(0, 4fr); gap: 0.5rem; }
  .columns label { align-items: baseline; }
  .columns label > input { margin: 0; align-self: center; }
  .columns .sex { align-self: center; }
  .columns li:nth-child(even) { background: var(--panel-2); }
  .head { padding: 0.3rem 0.6rem; background: var(--panel-2); border-bottom: 1px solid var(--border); scrollbar-gutter: stable; overflow: hidden; }
  .head > :global(:first-child) { grid-column: 3; }
  .tools label { display: inline-flex; padding: 0; gap: 0.3rem; }
  .empty { padding: 0.5rem; }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
</style>
