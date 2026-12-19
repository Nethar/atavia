<script lang="ts">
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  import { tx as stx } from "../search/texts";
  // Výběr osob se zaškrtáváním a pomocníky (vše, nic, obrátit, přidat předky, potomky,
  // partnery, sourozence, skupinu), jako v hromadném mazání v Ancestry 1.
  import { invoke } from "@tauri-apps/api/core";
  import { lifespan } from "$lib/labels";
  import type { PersonSummary } from "$lib/types";
  import { EXPANDS, errorText, fold, type Expand, type GroupInfo } from "../search/api";

  let {
    people,
    selected = $bindable(),
    onerror,
  }: { people: PersonSummary[]; selected: Set<number>; onerror: (m: string) => void } = $props();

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
      .filter((p) => !onlySelected || selected.has(p.id))
      .filter((p) => !q || fold(`${p.given} ${p.surname} ${p.birth_surname} ${p.birth ?? ""} ${p.ident}`).includes(q));
  });
</script>

<div class="tools">
  <button onclick={() => (selected = new Set(people.map((p) => p.id)))}>{tx().selectAll}</button>
  <button onclick={() => (selected = new Set())}>{tx().selectNone}</button>
  <button onclick={() => (selected = new Set(people.filter((p) => !selected.has(p.id)).map((p) => p.id)))}>{tx().invert}</button>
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
<ul aria-label={tx().people}>
  {#each list as p (p.id)}
    <li>
      <label>
        <input type="checkbox" checked={selected.has(p.id)} onchange={(e) => toggle(p.id, e.currentTarget.checked)} />
        <span class="sex {p.sex}"></span>
        <span>{name(p)}</span>
        <span class="muted small">{lifespan(p)}</span>
      </label>
    </li>
  {:else}
    <li class="muted small empty">{tx().nobody}</li>
  {/each}
</ul>

<style>
  .tools { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; margin-bottom: 0.5rem; }
  .grow { flex: 1; }
  ul { list-style: none; margin: 0; padding: 0; height: 20rem; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  label { display: grid; grid-template-columns: auto 0.6rem auto 1fr; gap: 0.5rem; align-items: center; padding: 0.25rem 0.6rem; }
  .tools label { display: inline-flex; padding: 0; gap: 0.3rem; }
  li .muted { justify-self: end; }
  .empty { padding: 0.5rem; }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
</style>
