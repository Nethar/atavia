<script lang="ts">
  // Svislý pruh vlevo: nahoře přepínání Karta / Strom, pod ním vlastní tlačítka, dole seznam osob
  // a Nastavení. Jde zúžit na samotné ikony.
  import { onDestroy, tick, untrack } from "svelte";
  import ContextMenu from "$lib/ContextMenu.svelte";
  import Icon from "$lib/Icon.svelte";
  import { t } from "$lib/i18n";
  import { withKeys } from "$lib/keys";
  import type { TopMenu } from "$lib/menu/types";
  import { tx as pinsTx } from "$lib/features/pins/texts";
  import type { MenuItem } from "$lib/ContextMenu.svelte";
  import { tx as fieldsTx } from "$lib/features/person-fields/texts";
  import { ACTIONS, MAX_ACTIONS, menuItem, type ActionId } from "./actions";
  import MoreActions from "./MoreActions.svelte";
  import PickActions from "./PickActions.svelte";
  import { reorder } from "./reorder.svelte";
  import { sideBar } from "./state.svelte";
  import { tx } from "./texts";

  let {
    active,
    empty,
    listShown,
    pinned,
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
    /** Připnuté osoby; při skrytém seznamu jsou pod tlačítkem Připnuté. */
    pinned: MenuItem[];
    menus: TopMenu[];
    onview: (view: "card" | "tree") => void;
    onlist: () => void;
    onadd: () => void;
    onsettings: () => void;
  } = $props();

  const own = $derived(sideBar.actions.map((id) => ({ ...ACTIONS.find((a) => a.id === id)!, item: menuItem(menus, id) })));
  const full = $derived(own.length >= MAX_ACTIONS);
  const listTitle = $derived(withKeys(listShown ? fieldsTx().hideList : fieldsTx().showList));

  // Co se do výšky okna nevejde, je pod „Další“. Názvy tlačítek zůstanou, dokud je s nimi vidět
  // aspoň NAMED vlastních; v nižším okně zůstanou u malých tlačítek jen ikony. Měří se skutečná výška,
  // protože ji mění i velikost písma a hustota.
  const NAMED = 5;
  let bar = $state<HTMLElement | null>(null);
  let height = $state(0);
  let unit = $state(0);
  let low = $state(false);
  let limit = $state(MAX_ACTIONS);
  const hidden = $derived(own.slice(limit));
  let fitting = 0;
  async function fit(count: number) {
    const run = ++fitting;
    const over = () => bar!.scrollHeight - bar!.clientHeight;
    for (const small of [false, true]) {
      low = small;
      limit = count;
      await tick();
      if (run !== fitting || !bar) return;
      const least = small ? 0 : Math.min(NAMED, count);
      while (over() > 0 && limit > least) {
        limit--;
        await tick();
        if (run !== fitting || !bar) return;
      }
      if (over() <= 0) return;
    }
  }
  $effect(() => {
    void [height, unit, listShown, pinned.length > 0, sideBar.thin];
    const count = own.length;
    untrack(() => fit(count));
  });

  let pinsAt = $state<{ x: number; y: number } | null>(null);
  function showPins(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    pinsAt = { x: r.right + 10, y: r.top };
  }

  let picking = $state<{ x: number; y: number } | null>(null);
  let menu = $state<{ x: number; y: number; id: ActionId } | null>(null);
  let pickButton = $state<HTMLElement | null>(null);
  function pick() {
    if (picking) return void (picking = null);
    const r = pickButton!.getBoundingClientRect();
    more = null;
    picking = { x: r.right + 10, y: r.top };
  }
  let more = $state<{ x: number; y: number } | null>(null);
  let moreButton = $state<HTMLElement | null>(null);
  function showMore() {
    if (more) return void (more = null);
    const r = moreButton!.getBoundingClientRect();
    picking = null;
    more = { x: r.right + 10, y: r.top };
  }
  // jiné pořadí nebo výběr, nebo se po zvětšení okna schovaná tlačítka vrátila do pruhu
  $effect(() => {
    void [sideBar.actions, hidden.length];
    more = null;
  });
  function run(e: MouseEvent, id: ActionId) {
    if (order.isDrop(e)) return void (more = null);
    picking = more = null;
    own.find((a) => a.id === id)?.item?.action?.();
  }
  function showMenu(e: MouseEvent, id: ActionId) {
    e.preventDefault();
    more = null;
    menu = { x: e.clientX, y: e.clientY, id };
  }
  const order = reorder();
  onDestroy(order.cancel);
  /** Kliknutí do pruhu výběr i Další zavře jako kliknutí kamkoli jinam; jen vlastní tlačítka jdou při něm řadit. */
  function closePicking(e: PointerEvent) {
    const on = e.target as HTMLElement;
    if (!on.closest("[data-action], [data-pick-actions]")) picking = null;
    if (!on.closest("[data-more-actions]")) more = null;
  }
  const menuFor = (id: ActionId) => [
    { label: tx().up, disabled: sideBar.actions[0] === id, action: () => sideBar.moveAction(id, sideBar.actions.indexOf(id) - 1) },
    { label: tx().down, disabled: sideBar.actions.at(-1) === id, action: () => sideBar.moveAction(id, sideBar.actions.indexOf(id) + 1) },
    { label: tx().remove, separator: true, action: () => sideBar.toggleAction(id) },
    { label: tx().change, action: pick },
  ];
</script>

<nav class="bar" class:thin={sideBar.thin} class:low class:picking={picking || more} bind:this={bar} style:width="{sideBar.width}px" aria-label={tx().bar} bind:clientHeight={height} onpointerdown={closePicking} data-side-bar data-list={listShown ? "shown" : "hidden"}>
  <button class="view" class:on={active === "card"} aria-pressed={active === "card"} title={t().tabs.card} aria-label={t().tabs.card} bind:offsetHeight={unit} onclick={() => onview("card")} data-view="card">
    <Icon name="card" size={sideBar.thin ? 21 : 26} /><span>{tx().card}</span>
  </button>
  <button class="view" class:on={active === "tree"} aria-pressed={active === "tree"} title={t().tabs.tree} aria-label={t().tabs.tree} disabled={empty} onclick={() => onview("tree")} data-view="tree">
    <Icon name="tree" size={sideBar.thin ? 21 : 26} /><span>{t().tabs.tree}</span>
  </button>
  <hr />
  {#each own as a, i (a.id)}
    <button
      title={tx().long[a.id]}
      aria-label={tx().long[a.id]}
      disabled={!a.item?.action || a.item.disabled}
      class:over={i >= limit}
      class:dragged={order.drag?.id === a.id}
      onpointerdown={(e) => order.down(e, a.id, bar!)}
      onclick={(e) => run(e, a.id)}
      oncontextmenu={(e) => showMenu(e, a.id)}
      data-action={a.id}
    >
      <Icon name={a.icon} size={sideBar.thin ? 19 : 20} /><span>{tx().short[a.id]}</span>
    </button>
  {/each}
  {#if hidden.length}
    <button bind:this={moreButton} title={tx().moreTitle} aria-label={tx().moreTitle} aria-haspopup="menu" aria-expanded={!!more} onclick={showMore} data-more-actions>
      <Icon name="more" size={sideBar.thin ? 19 : 20} /><span>{tx().more}</span>
    </button>
  {/if}
  <button class="pick" bind:this={pickButton} title={full ? tx().editTitle : tx().addTitle} aria-label={full ? tx().editTitle : tx().addTitle} aria-haspopup="dialog" onclick={pick} data-pick-actions>
    <Icon name={full ? "pencil" : "plus"} size={16} />
  </button>
  <div class="space"></div>
  {#if !listShown && pinned.length}
    <button title={pinsTx().title} aria-label={pinsTx().title} aria-haspopup="menu" aria-expanded={!!pinsAt} onclick={showPins} data-pinned-button>
      <Icon name="pin" size={19} /><span>{pinsTx().heading}</span>
    </button>
  {/if}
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
{#if more}
  <MoreActions
    {...more}
    items={hidden.map((a) => ({ id: a.id, icon: a.icon, disabled: !a.item?.action || !!a.item.disabled }))}
    dragged={order.drag?.id ?? null}
    onpick={run}
    ondown={(e, id) => order.down(e, id, bar!)}
    onmenu={showMenu}
    onclose={() => ((more = null), moreButton?.focus())}
  />
{/if}
{#if pinsAt}<ContextMenu {...pinsAt} items={pinned} onclose={() => (pinsAt = null)} />{/if}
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
  .over { display: none; }
  .dragged { opacity: 0.4; }
  .line { position: fixed; z-index: 42; height: 4px; margin-top: -2px; border-radius: 2px; background: var(--accent); pointer-events: none; }
  .ghost {
    position: fixed; z-index: 43; transform: translate(14px, 10px); padding: 0.3rem 0.7rem; pointer-events: none; white-space: nowrap; font-size: 0.85rem;
    border: 1px solid var(--accent); border-radius: var(--radius); background: var(--panel); color: var(--accent); box-shadow: var(--shadow-lg);
  }
  :global(html.action-dragging) { user-select: none; -webkit-user-select: none; }
</style>
