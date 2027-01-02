<script lang="ts">
  import { tx } from "./texts";
  // Filtr seznamu osob v hlavním okně: všechny osoby, naposledy upravené, nepřipojené osoby nebo členové skupiny
  // (v Ancestry 1 výběr skupiny nad seznamem, „_VŠICHNI“).
  import { invoke } from "@tauri-apps/api/core";
  import type { GroupInfo } from "../search/api";
  import { listFilter } from "./state.svelte";

  let { version }: { version: number } = $props();
  let groups = $state<GroupInfo[]>([]);

  $effect(() => {
    void version;
    const value = listFilter.value;
    invoke<GroupInfo[]>("list_groups")
      .then(async (g) => {
        groups = g;
        if (value === null) listFilter.ids = null;
        else if (value === "unconnected") listFilter.ids = new Set(await invoke<number[]>("unconnected_persons"));
        else if (value === "recent") listFilter.ids = new Set(await invoke<number[]>("recently_edited"));
        else if (g.some((x) => x.id === value)) listFilter.ids = new Set(await invoke<number[]>("group_members", { id: value }));
        else {
          // skupina mezitím zanikla
          listFilter.value = null;
          listFilter.ids = null;
        }
      })
      .catch(() => (groups = []));
  });

  let selectValue = $derived(listFilter.value === null ? "" : String(listFilter.value));
</script>

<div class="row">
<span class="muted small">{tx().show}</span>
<select
  class="filter"
  value={selectValue}
  title={tx().filterTitle}
  aria-label={tx().filterLabel}
  onchange={(e) => {
    const v = (e.currentTarget as HTMLSelectElement).value;
    listFilter.value = v === "" ? null : v === "unconnected" || v === "recent" ? v : Number(v);
    listFilter.inOrder = v === "recent";
  }}
>
  <option value="">{tx().allPeople}</option>
  <option value="recent">{tx().recent}</option>
  <option value="unconnected">{tx().unconnected}</option>
  {#if groups.length}
    <optgroup label={tx().groups}>
      {#each groups as g (g.id)}<option value={String(g.id)}>{g.name} ({g.members})</option>{/each}
    </optgroup>
  {/if}
</select>
</div>

<style>
  .row { display: flex; align-items: center; gap: 0.4rem; padding: 0 0.5rem 0.3rem 0.75rem; }
  .filter { flex: 1; min-width: 0; font-size: 0.8rem; padding: 0.1rem 0.2rem; }
  .muted { color: var(--muted); }
  .small { font-size: 0.8rem; }
</style>
