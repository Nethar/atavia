<script lang="ts">
  // Výběr vlastních tlačítek do levého pruhu. Zaškrtnutí platí hned.
  import Icon from "$lib/Icon.svelte";
  import { ACTIONS, GROUPS, MAX_ACTIONS } from "./actions";
  import { sideBar } from "./state.svelte";
  import { tx } from "./texts";

  let { x, y, onclose }: { x: number; y: number; onclose: () => void } = $props();

  let box = $state<HTMLElement | null>(null);
  let width = $state(0);
  let height = $state(0);
  const left = $derived(Math.max(4, Math.min(x, window.innerWidth - width - 8)));
  const top = $derived(Math.max(4, Math.min(y - 60, window.innerHeight - height - 8)));
  $effect(() => box?.querySelector<HTMLInputElement>("input")?.focus());
</script>

<svelte:window
  onkeydowncapture={(e) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    onclose();
  }}
/>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="backdrop" onpointerdown={onclose}></div>
<div class="picker" role="dialog" aria-label={tx().title} bind:this={box} bind:offsetWidth={width} bind:offsetHeight={height} style:left="{left}px" style:top="{top}px" data-action-picker>
  <h3>{tx().title} <small>{tx().chosen(sideBar.actions.length, MAX_ACTIONS)}</small></h3>
  <div class="groups">
    {#each GROUPS as group (group)}
      <section>
        <h4>{tx().groups[group]}</h4>
        {#each ACTIONS.filter((a) => a.group === group) as a (a.id)}
          {@const on = sideBar.actions.includes(a.id)}
          <label class:on class:off={!on && sideBar.actions.length >= MAX_ACTIONS}>
            <input type="checkbox" checked={on} disabled={!on && sideBar.actions.length >= MAX_ACTIONS} onchange={() => sideBar.toggleAction(a.id)} data-pick={a.id} />
            <Icon name={a.icon} size={18} />
            {tx().long[a.id]}
          </label>
        {/each}
      </section>
    {/each}
  </div>
  <p>{tx().order}</p>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 40; }
  .picker {
    position: fixed; z-index: 41; box-sizing: border-box; max-width: calc(100vw - 8px); max-height: calc(100vh - 8px); overflow: auto;
    padding: 0.9rem 1.1rem 1rem; background: var(--panel); border: 1px solid var(--border-strong); border-radius: var(--radius-lg); box-shadow: var(--shadow-lg);
  }
  h3 { margin: 0 0 0.6rem; font-size: 1rem; }
  small { margin-left: 0.5rem; font-weight: 400; color: var(--muted); }
  .groups { display: grid; grid-template-columns: auto auto; gap: 0.8rem 1.4rem; }
  h4 { margin: 0 0 0.25rem; font-size: 0.8rem; color: var(--muted); }
  p { margin: 0.8rem 0 0; font-size: 0.85rem; color: var(--muted); }
  label { display: flex; align-items: center; gap: 0.5rem; padding: 0.25rem 0.4rem; border-radius: var(--radius); }
  label:hover { background: var(--hover); }
  label :global(svg) { flex: none; color: var(--muted); }
  label.on :global(svg) { color: var(--accent); }
  label.off { opacity: 0.55; }
</style>
