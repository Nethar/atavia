<script lang="ts">
  // Vlastní tlačítka, která se do výšky okna nevešla. Jdou odsud spustit i přetáhnout výš do pruhu.
  import Icon, { type IconName } from "$lib/Icon.svelte";
  import type { ActionId } from "./actions";
  import { tx } from "./texts";

  let {
    x,
    y,
    items,
    dragged,
    onpick,
    ondown,
    onmenu,
    onclose,
  }: {
    x: number;
    y: number;
    items: { id: ActionId; icon: IconName; disabled: boolean }[];
    dragged: ActionId | null;
    onpick: (e: MouseEvent, id: ActionId) => void;
    ondown: (e: PointerEvent, id: ActionId) => void;
    onmenu: (e: MouseEvent, id: ActionId) => void;
    onclose: () => void;
  } = $props();

  let box = $state<HTMLElement | null>(null);
  let height = $state(0);
  const top = $derived(Math.max(4, Math.min(y, window.innerHeight - height - 8)));
  $effect(() => box?.querySelector<HTMLElement>("button:not(:disabled)")?.focus());
</script>

<svelte:window
  onkeydowncapture={(e) => {
    // Esc při tažení ruší jen tažení
    if (e.key !== "Escape" || dragged) return;
    e.preventDefault();
    e.stopPropagation();
    onclose();
  }}
/>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="backdrop" onpointerdown={onclose} oncontextmenu={(e) => (e.preventDefault(), onclose())}></div>
<div class="menu" role="menu" aria-label={tx().moreTitle} bind:this={box} bind:offsetHeight={height} style:left="{x}px" style:top="{top}px" data-more-list>
  {#each items as a (a.id)}
    <button
      role="menuitem"
      disabled={a.disabled}
      class:dragged={dragged === a.id}
      onpointerdown={(e) => ondown(e, a.id)}
      onclick={(e) => onpick(e, a.id)}
      oncontextmenu={(e) => onmenu(e, a.id)}
      data-more-action={a.id}
    >
      <Icon name={a.icon} size={18} />{tx().long[a.id]}
    </button>
  {/each}
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 40; }
  .menu {
    position: fixed; z-index: 41; box-sizing: border-box; max-height: calc(100vh - 8px); overflow: auto; display: flex; flex-direction: column; padding: 0.3rem;
    background: var(--panel); border: 1px solid var(--border-strong); border-radius: var(--radius-lg); box-shadow: var(--shadow-lg);
  }
  button { flex: none; display: flex; align-items: center; gap: 0.6rem; padding: 0.45rem 0.8rem; border: none; background: transparent; box-shadow: none; text-align: left; }
  button:hover:not(:disabled) { background: var(--hover); }
  button :global(svg) { flex: none; color: var(--muted); }
  .dragged { opacity: 0.4; }
</style>
