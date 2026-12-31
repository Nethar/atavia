<script lang="ts">
  // Vlastní nabídka na pravém tlačítku (místo systémové nabídky prohlížeče).
  export interface MenuItem {
    label: string;
    action: () => void;
    disabled?: boolean;
    /** Vysvětlení pod textem položky (třeba proč zrovna nejde). */
    note?: string;
    /** Oddělovač před položkou. */
    separator?: boolean;
    /** Klávesová zkratka vpravo v položce (už v podobě pro tuto platformu). */
    shortcut?: string;
    /** Nadpis skupiny položek (nedá se zvolit). */
    heading?: string;
    /** Volba ze skupiny: ta platná má zatržítko. */
    checked?: boolean;
    /** Zatržítko, které se zapíná a vypíná samo, ne volba ze skupiny. */
    toggle?: boolean;
  }

  let { x, y, items, onclose }: { x: number; y: number; items: MenuItem[]; onclose: () => void } = $props();

  let menu = $state<HTMLDivElement | null>(null);
  // nabídka se nevejde-li dolů či doprava, otočí se
  const pos = $derived.by(() => {
    const w = menu?.offsetWidth ?? 200;
    const h = menu?.offsetHeight ?? 32 * items.length;
    return {
      left: Math.max(4, Math.min(x, window.innerWidth - w - 4)),
      top: Math.max(4, Math.min(y, window.innerHeight - h - 4)),
    };
  });
</script>

<!-- zachytávání: Esc zavře jen nabídku, ne i okno pod ní -->
<svelte:window
  onkeydowncapture={(e) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    onclose();
  }}
  onblur={onclose}
/>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="backdrop" onpointerdown={onclose} oncontextmenu={(e) => { e.preventDefault(); onclose(); }}></div>
<div class="menu" role="menu" bind:this={menu} style:left="{pos.left}px" style:top="{pos.top}px">
  {#each items as item, i (i)}
    {#if item.separator}<hr />{/if}
    {#if item.heading}<div class="heading">{item.heading}</div>{/if}
    <button
      role={item.checked === undefined ? "menuitem" : item.toggle ? "menuitemcheckbox" : "menuitemradio"}
      aria-checked={item.checked}
      class:choice={item.checked !== undefined}
      disabled={item.disabled}
      aria-describedby={item.note ? `menu-note-${i}` : undefined}
      onclick={() => {
        onclose();
        item.action();
      }}>{item.label}{#if item.shortcut}<span class="key">{item.shortcut}</span>{/if}</button
    >
    {#if item.note}<div class="note" id="menu-note-{i}">{item.note}</div>{/if}
  {/each}
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 40; }
  .menu {
    position: fixed; z-index: 41; box-sizing: border-box; min-width: 12rem; max-height: calc(100vh - 8px); overflow-y: auto; padding: 0.25rem; display: flex; flex-direction: column;
    background: var(--panel); border: 1px solid var(--border); border-radius: 0.45rem;
    box-shadow: 0 0.5rem 1.5rem rgb(0 0 0 / 0.18);
  }
  button { flex: none; border: none; background: transparent; text-align: left; padding: 0.35rem 0.7rem; border-radius: 0.3rem; }
  button:not(:disabled):hover { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .key { float: right; margin-left: 1.5rem; color: var(--muted); }
  .note { max-width: 19rem; padding: 0 0.7rem 0.35rem; font-size: 0.85rem; color: var(--ink); }
  .heading { padding: 0.25rem 0.7rem 0.1rem; font-size: 0.8rem; color: var(--muted); }
  .choice { padding-left: 1.7rem; position: relative; }
  .choice[aria-checked="true"]::before { content: "✓"; position: absolute; left: 0.7rem; }
  hr { border: none; border-top: 1px solid var(--border); margin: 0.25rem 0.3rem; }
</style>
