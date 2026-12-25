<script lang="ts">
  // „Kde už jsem hledal“ jen ke čtení (karta bez úprav).
  import type { SourceSearch } from "$lib/types";
  import { sourceById, sourceLabel } from "../sources/state.svelte";
  import { tx } from "./texts";

  let { searches }: { searches: SourceSearch[] } = $props();
</script>

<ul>
  {#each searches as s}
    <li>{sourceLabel(sourceById(s.source))}{#if s.extent}, {s.extent}{/if} <span class={s.state}>{tx().states[s.state]}</span></li>
  {/each}
</ul>

<style>
  ul { list-style: none; margin: 0 0 0.5rem; padding: 0; display: flex; flex-direction: column; gap: 0.2rem; }
  li { overflow-wrap: anywhere; }
  span { white-space: nowrap; font-size: 0.85rem; }
  .not_found { color: var(--danger-ink); }
  .todo { color: var(--warn-ink); }
</style>
