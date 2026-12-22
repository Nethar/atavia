<script lang="ts">
  // Horní lišta s nabídkami jako v běžných programech: klik otevře nabídku, po otevření
  // stačí najet na sousední; šipky, Enter a Esc fungují z klávesnice.
  import { tick } from "svelte";
  import type { MenuEntry, TopMenu } from "./types";

  let { menus }: { menus: TopMenu[] } = $props();

  /** Otevřená nabídka (index) a v ní otevřená podnabídka (index položky). */
  let open = $state<number | null>(null);
  let sub = $state<number | null>(null);
  /** Svislá poloha otevřené podnabídky (u její položky). */
  let subTop = $state(0);
  let bar = $state<HTMLDivElement | null>(null);

  function close() {
    open = null;
    sub = null;
  }

  async function show(i: number, focusFirst = false) {
    open = i;
    sub = null;
    if (focusFirst) {
      await tick();
      items(bar?.querySelector(".drop"))[0]?.focus();
    }
  }

  function items(root: Element | null | undefined): HTMLButtonElement[] {
    return root ? [...root.querySelectorAll<HTMLButtonElement>(":scope > button[role=menuitem]:not(:disabled)")] : [];
  }

  function run(item: MenuEntry) {
    if (item.separator || item.disabled || !item.action) return;
    close();
    item.action();
  }

  async function openSub(idx: number, focus = false) {
    sub = idx;
    subTop = bar?.querySelector<HTMLElement>(`.drop > button[data-idx="${idx}"]`)?.offsetTop ?? 0;
    if (focus) {
      await tick();
      items(bar?.querySelector(".sub"))[0]?.focus();
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (open === null) return;
    const target = e.target as HTMLElement;
    const inSub = !!target.closest(".sub");
    const list = items(target.closest(".drop, .sub"));
    const pos = list.indexOf(target as HTMLButtonElement);
    const move = (d: number) => list[(pos + d + list.length) % list.length]?.focus();
    switch (e.key) {
      case "Escape":
        if (inSub) {
          sub = null;
          bar?.querySelector<HTMLButtonElement>(".drop > button.has-sub.on")?.focus();
        } else {
          const i = open;
          close();
          bar?.querySelectorAll<HTMLButtonElement>(".top")[i]?.focus();
        }
        break;
      case "ArrowDown":
        if (target.classList.contains("top")) items(bar?.querySelector(".drop"))[0]?.focus();
        else move(1);
        break;
      case "ArrowUp":
        move(-1);
        break;
      case "ArrowRight":
        if (target.classList.contains("has-sub")) openSub(Number(target.dataset.idx), true);
        else show((open + 1) % menus.length, true);
        break;
      case "ArrowLeft":
        if (inSub) {
          sub = null;
          bar?.querySelector<HTMLButtonElement>(".drop > button.has-sub.on")?.focus();
        } else show((open - 1 + menus.length) % menus.length, true);
        break;
      default:
        return;
    }
    e.preventDefault();
    e.stopPropagation();
  }
</script>

{#snippet entry(item: MenuEntry, idx: number, nested: boolean)}
  {#if item.separator}
    {#if idx > 0}<hr />{/if}
    {#if item.heading}<div class="heading">{item.heading}</div>{/if}
  {:else}
    <button
      role="menuitem"
      class:has-sub={!!item.submenu}
      class:on={!nested && sub === idx}
      data-idx={idx}
      data-feature={item.feature}
      aria-haspopup={item.submenu ? "menu" : undefined}
      aria-expanded={item.submenu ? !nested && sub === idx : undefined}
      disabled={item.disabled}
      title={item.title}
      onpointerenter={() => {
        if (nested) return;
        if (item.submenu) openSub(idx);
        else sub = null;
      }}
      onclick={() => (item.submenu ? openSub(idx) : run(item))}
    >
      <span class="label">{item.label}{#if item.detail}<span class="detail">{item.detail}</span>{/if}</span>
      {#if item.badge}<span class="count-badge">{item.badge}</span>{/if}
      {#if item.submenu}<span class="key">›</span>{:else if item.shortcut}<span class="key">{item.shortcut}</span>{/if}
    </button>
    {#if item.submenu && !nested && sub === idx}
      <div class="sub" role="menu" aria-label={item.label} style:top="{subTop - 5}px">
        {#each item.submenu as s, j (j)}{@render entry(s, j, true)}{/each}
      </div>
    {/if}
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="menubar" role="menubar" tabindex="-1" bind:this={bar} {onkeydown}>
  {#each menus as m, i (m.id)}
    <div class="slot">
      <button
        class="top"
        class:on={open === i}
        aria-haspopup="menu"
        aria-expanded={open === i}
        onclick={() => (open === i ? close() : show(i))}
        onpointerenter={() => open !== null && open !== i && show(i)}
        onkeydown={(e) => {
          if (e.key === "ArrowDown" || e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            e.stopPropagation();
            show(i, true);
          }
        }}
        >{m.label}{#if m.badge}<span class="count-badge">{m.badge}</span>{/if}</button
      >
      {#if open === i}
        <div class="drop" role="menu" aria-label={m.label}>
          {#each m.items as item, j (j)}{@render entry(item, j, false)}{/each}
        </div>
      {/if}
    </div>
  {/each}
</div>
{#if open !== null}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="backdrop" onpointerdown={close} oncontextmenu={(e) => (e.preventDefault(), close())}></div>
{/if}
<svelte:window
  onblur={close}
  onkeydown={(e) => {
    if (open !== null && e.key === "Escape") close();
    // Ctrl+Q = Soubor › Ukončit (lišta v okně je jen na Windows a Linuxu)
    if (e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey && e.key.toLowerCase() === "q") {
      const quit = menus.flatMap((m) => m.items).find((i) => !i.separator && i.id === "quit");
      if (quit && !quit.separator) {
        e.preventDefault();
        run(quit);
      }
    }
  }}
/>

<style>
  .menubar { display: flex; align-items: center; gap: 0.1rem; }
  .slot { position: relative; }
  .top.on { background: var(--hover); }
  .backdrop { position: fixed; inset: 0; z-index: 40; }
  .drop, .sub {
    position: absolute; z-index: 41; min-width: 15rem; padding: 0.3rem; display: flex; flex-direction: column;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius);
    box-shadow: var(--shadow-lg);
  }
  .drop { top: calc(100% + 0.2rem); left: 0; }
  .sub { left: calc(100% - 0.4rem); }
  .drop > button, .sub > button {
    display: flex; align-items: center; gap: 1.2rem; width: 100%; text-align: left;
    border: none; background: transparent; padding: 0.38rem 0.7rem; border-radius: calc(var(--radius) - 3px);
    white-space: nowrap; color: var(--ink);
  }
  .drop > button:not(:disabled):hover, .sub > button:not(:disabled):hover,
  .drop > button:focus-visible, .sub > button:focus-visible, .drop > button.on {
    background: var(--hover); outline: none;
  }
  button:disabled { color: var(--muted); opacity: 0.6; }
  .label { flex: 1; }
  .key { color: var(--muted); font-size: 0.85em; }
  .detail { color: var(--muted); font-size: 0.85em; margin-left: 0.5rem; }
  .heading { padding: 0.25rem 0.7rem 0.1rem; font-size: 0.8em; color: var(--muted); }
  hr { border: 0; border-top: 1px solid var(--border); margin: 0.3rem 0.4rem; }
  .count-badge {
    margin-left: 0.35rem; font-size: 0.72rem; padding: 0 0.4rem; border-radius: 1rem;
    background: var(--warn-bg); color: var(--warn-ink);
  }
</style>
