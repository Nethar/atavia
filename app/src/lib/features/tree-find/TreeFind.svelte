<script lang="ts">
  // Hledání osoby ve zobrazeném stromu: nabízí jen boxy na ploše, po výběru se
  // plocha posune k boxu (rozvržení stromu se nemění).
  import { onMount } from "svelte";
  import { years, type NodeBox } from "$lib/treeLayout";
  import { withKeys } from "$lib/keys";
  import { findNodes } from "./find";
  import { tx } from "./texts";

  let {
    nodes,
    onpick,
    onclose,
    top = 12,
  }: {
    nodes: NodeBox[];
    /** Odsazení od horního okraje plochy v bodech (pod lištou nástrojů). */
    top?: number;
    onpick: (n: NodeBox) => void;
    onclose: () => void;
  } = $props();

  let query = $state("");
  let active = $state(0);
  let input = $state<HTMLInputElement | null>(null);
  const found = $derived(findNodes(nodes, query));
  $effect(() => {
    void query;
    active = 0;
  });

  onMount(() => input?.focus());

  function pick(n: NodeBox | undefined) {
    if (!n) return;
    onpick(n);
    onclose();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    } else if (e.key === "ArrowDown" && found.length) {
      e.preventDefault();
      active = (active + 1) % found.length;
    } else if (e.key === "ArrowUp" && found.length) {
      e.preventDefault();
      active = (active - 1 + found.length) % found.length;
    } else if (e.key === "Enter") {
      e.preventDefault();
      pick(found[active]);
    }
  }
</script>

<div class="find" role="search" data-tree-find style:top="{top}px">
  <div class="row">
    <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
    <input
      bind:this={input}
      bind:value={query}
      onkeydown={onKey}
      placeholder={tx().placeholder}
      aria-label={withKeys(tx().title)}
      role="combobox"
      aria-expanded={found.length > 0}
      aria-controls="tree-find-list"
      autocomplete="off"
      spellcheck="false"
    />
    <button class="x" onclick={onclose} title={tx().close} aria-label={tx().close}>×</button>
  </div>
  {#if query.trim()}
    {#if found.length}
      <ul id="tree-find-list" role="listbox">
        {#each found as n, i (n.key)}
          <li role="option" aria-selected={i === active}>
            <button class:on={i === active} onmousedown={(e) => e.preventDefault()} onclick={() => pick(n)} onpointerenter={() => (active = i)}>
              <span class="name">{n.person.name}</span>
              <span class="years">{years(n.person)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="none">{tx().none}</p>
    {/if}
  {/if}
</div>

<style>
  .find {
    position: absolute; left: 50%; transform: translateX(-50%); z-index: 6;
    width: min(26rem, calc(100% - 1.5rem));
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow);
    padding: 0.3rem;
  }
  .row { display: flex; align-items: center; gap: 0.35rem; }
  svg { width: 1rem; height: 1rem; margin-left: 0.35rem; fill: none; stroke: var(--muted); stroke-width: 2; flex: none; }
  input { flex: 1; min-width: 0; border-color: transparent; background: transparent; }
  input:focus { outline: none; }
  .x { border-color: transparent; background: transparent; padding: 0.1rem 0.5rem; font-size: 1.1rem; color: var(--muted); }
  .x:hover { background: var(--panel-2); }
  ul { list-style: none; margin: 0.25rem 0 0; padding: 0.25rem 0 0; border-top: 1px solid var(--border); max-height: 20rem; overflow: auto; }
  li button {
    display: flex; width: 100%; justify-content: space-between; gap: 1rem; text-align: left;
    border-color: transparent; background: transparent; padding: 0.3rem 0.5rem;
  }
  li button.on { background: var(--selected); }
  .years { color: var(--muted); font-variant-numeric: tabular-nums; white-space: nowrap; }
  .none { margin: 0.35rem 0.5rem 0.2rem; color: var(--muted); font-size: 0.9rem; }
</style>
