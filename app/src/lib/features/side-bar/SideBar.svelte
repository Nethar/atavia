<script lang="ts">
  // Svislý pruh vlevo: nahoře přepínání Karta / Strom, pod ním vlastní tlačítka, dole seznam osob
  // a Nastavení. Jde zúžit na samotné ikony.
  import { onDestroy } from "svelte";
  import ContextMenu from "$lib/ContextMenu.svelte";
  import Icon from "$lib/Icon.svelte";
  import { t } from "$lib/i18n";
  import { withKeys } from "$lib/keys";
  import type { TopMenu } from "$lib/menu/types";
  import { tx as fieldsTx } from "$lib/features/person-fields/texts";
  import { ACTIONS, MAX_ACTIONS, menuItem, type ActionId } from "./actions";
  import PickActions from "./PickActions.svelte";
  import { reorder } from "./reorder.svelte";
  import { sideBar } from "./state.svelte";
  import { tx } from "./texts";

  let {
    active,
    empty,
    listShown,
    menus,
    onview,
    onlist,
    onadd,
    onsettings,
  }: {
    /** Co je v hlavní ploše (null = něco jiného, třeba údaje o rodokmenu). */
    active: "card" | "tree" | null;
    /** Rodokmen bez osob: strom není z čeho postavit. */
    empty: boolean;
    listShown: boolean;
    menus: TopMenu[];
    onview: (view: "card" | "tree") => void;
    onlist: () => void;
    onadd: () => void;
    onsettings: () => void;
  } = $props();

  const own = $derived(sideBar.actions.map((id) => ({ ...ACTIONS.find((a) => a.id === id)!, item: menuItem(menus, id) })));
  const full = $derived(own.length >= MAX_ACTIONS);
  const listTitle = $derived(withKeys(listShown ? fieldsTx().hideList : fieldsTx().showList));

  // V nízkém okně by se všechna tlačítka s názvy nevešla: malá pak zůstanou bez názvů.
  let height = $state(0);
  const low = $derived(height > 0 && height < 240 + 56 * (own.length + (listShown ? 2 : 3)));

  let picking = $state<{ x: number; y: number } | null>(null);
  let menu = $state<{ x: number; y: number; id: ActionId } | null>(null);
  let pickButton = $state<HTMLElement | null>(null);
  function pick() {
    if (picking) return void (picking = null);
    const r = pickButton!.getBoundingClientRect();
    picking = { x: r.right + 10, y: r.top };
  }
  const order = reorder();
  onDestroy(order.cancel);
  /** Kliknutí do pruhu výběr zavře jako kliknutí kamkoli jinam; jen vlastní tlačítka jdou při něm řadit. */
  function closePicking(e: PointerEvent) {
    if (picking && !(e.target as HTMLElement).closest("[data-action], [data-pick-actions]")) picking = null;
  }
  const menuFor = (id: ActionId) => [
    { label: tx().up, disabled: sideBar.actions[0] === id, action: () => sideBar.moveAction(id, sideBar.actions.indexOf(id) - 1) },
    { label: tx().down, disabled: sideBar.actions.at(-1) === id, action: () => sideBar.moveAction(id, sideBar.actions.indexOf(id) + 1) },
    { label: tx().remove, separator: true, action: () => sideBar.toggleAction(id) },
    { label: tx().change, action: pick },
  ];
</script>

<nav class="bar" class:thin={sideBar.thin} class:low class:picking style:width="{sideBar.width}px" aria-label={tx().bar} bind:clientHeight={height} onpointerdown={closePicking} data-side-bar data-list={listShown ? "shown" : "hidden"}>
  <button class="view" class:on={active === "card"} aria-pressed={active === "card"} title={t().tabs.card} aria-label={t().tabs.card} onclick={() => onview("card")} data-view="card">
    <Icon name="card" size={sideBar.thin ? 21 : 26} /><span>{tx().card}</span>
  </button>
  <button class="view" class:on={active === "tree"} aria-pressed={active === "tree"} title={t().tabs.tree} aria-label={t().tabs.tree} disabled={empty} onclick={() => onview("tree")} data-view="tree">
    <Icon name="tree" size={sideBar.thin ? 21 : 26} /><span>{t().tabs.tree}</span>
  </button>
  <hr />
  {#each own as a (a.id)}
    <button
      title={tx().long[a.id]}
      aria-label={tx().long[a.id]}
      disabled={!a.item?.action || a.item.disabled}
      class:dragged={order.drag?.id === a.id}
      onpointerdown={(e) => order.down(e, a.id)}
      onclick={(e) => {
        if (order.isDrop(e)) return;
        picking = null;
        a.item?.action?.();
      }}
      oncontextmenu={(e) => {
        e.preventDefault();
        menu = { x: e.clientX, y: e.clientY, id: a.id };
      }}
      data-action={a.id}
    >
      <Icon name={a.icon} size={sideBar.thin ? 19 : 20} /><span>{tx().short[a.id]}</span>
    </button>
  {/each}
  <button class="pick" bind:this={pickButton} title={full ? tx().editTitle : tx().addTitle} aria-label={full ? tx().editTitle : tx().addTitle} aria-haspopup="dialog" onclick={pick} data-pick-actions>
    <Icon name={full ? "pencil" : "plus"} size={16} />
  </button>
  <div class="space"></div>
  {#if !listShown}
    <button class="add" title={t().list.addPersonTitle} aria-label={t().list.addPersonTitle} onclick={onadd} data-add-person>
      <Icon name="personAdd" size={20} /><span>{tx().person}</span>
    </button>
  {/if}
  <button title={listTitle} aria-label={listTitle} onclick={onlist} data-list-toggle>
    <Icon name={listShown ? "panelHide" : "panelShow"} size={19} /><span>{tx().list}</span>
  </button>
  <button title={t().toolbar.settings} aria-label={t().toolbar.settings} onclick={onsettings} data-settings>
    <Icon name="settings" size={19} /><span>{tx().settings}</span>
  </button>
  <button class="width" title={sideBar.thin ? tx().wide : tx().thin} aria-label={sideBar.thin ? tx().wide : tx().thin} onclick={sideBar.toggleThin} data-bar-width>
    <Icon name={sideBar.thin ? "wider" : "thinner"} size={15} />
  </button>
</nav>
{#if order.drag}
  {#if order.drag.line}
    <div class="line" style:left="{order.drag.line.x}px" style:top="{order.drag.line.y}px" style:width="{order.drag.line.w}px" data-action-line></div>
  {/if}
  <div class="ghost" style:left="{order.drag.x}px" style:top="{order.drag.y}px">{tx().long[order.drag.id]}</div>
{/if}
{#if picking}<PickActions {...picking} onclose={() => ((picking = null), pickButton?.focus())} />{/if}
{#if menu}<ContextMenu x={menu.x} y={menu.y} items={menuFor(menu.id)} onclose={() => (menu = null)} />{/if}

<style>
  .bar {
    flex: none; box-sizing: border-box; display: flex; flex-direction: column; gap: 0.2rem; padding: 0.4rem 0.1rem;
    overflow: hidden auto; scrollbar-width: none; background: var(--panel-2); border-right: 1px solid var(--border);
  }
  /* při výběru tlačítek jde pruh dál používat, hlavně tlačítka seřadit */
  .picking { position: relative; z-index: 41; }
  button {
    flex: none; display: flex; flex-direction: column; align-items: center; gap: 0.2rem; padding: 0.45rem 0 0.35rem;
    border-color: transparent; background: transparent; box-shadow: none; color: var(--muted); font-size: 0.7rem;
  }
  button:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  span { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; line-height: 1.2; }
  .view { margin: 0 0.15rem; padding: 0.6rem 0 0.5rem; font-size: 0.82rem; font-weight: 600; }
  .view.on, .view.on:hover:not(:disabled) { background: var(--accent); color: var(--accent-ink); }
  hr { width: 70%; margin: 0.3rem auto; border: none; border-top: 1px solid var(--border); }
  .pick { margin: 0.15rem 0.6rem; padding: 0.3rem 0; border: 1px dashed var(--border-strong); }
  .space { flex: 1; }
  .width { padding: 0.25rem 0; }
  .low button:not(.view) span, .thin span { display: none; }
  .low button:not(.view, .width), .thin button { padding: 0.4rem 0; }
  .thin .pick { margin: 0.15rem 0.2rem; padding: 0.2rem 0; }
  .thin .width { padding: 0.25rem 0; }
  .dragged { opacity: 0.4; }
  .line { position: fixed; z-index: 42; height: 4px; margin-top: -2px; border-radius: 2px; background: var(--accent); pointer-events: none; }
  .ghost {
    position: fixed; z-index: 43; transform: translate(14px, 10px); padding: 0.3rem 0.7rem; pointer-events: none; white-space: nowrap; font-size: 0.85rem;
    border: 1px solid var(--accent); border-radius: var(--radius); background: var(--panel); color: var(--accent); box-shadow: var(--shadow-lg);
  }
  :global(html.action-dragging) { user-select: none; -webkit-user-select: none; }
</style>
