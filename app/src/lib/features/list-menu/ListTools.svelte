<script lang="ts" generics="S extends string">
  // Řádek nad seznamem osob: počet, rozbalení a sbalení rodin a plovoucí nabídka s řazením
  // a zobrazovanými údaji. Nabídka leží nad seznamem, takže se pod ní nic neposouvá.
  import { kinHighlight, saveKinHighlight } from "../highlight/kin.svelte";
  import { tx as kinTx } from "../highlight/texts";
  import { listFilter } from "../groups/state.svelte";
  import { tx as groupsTx } from "../groups/texts";
  import { t } from "$lib/i18n";
  import { dismiss } from "./dismiss";
  import { tx } from "./texts";

  let {
    count,
    sorts,
    sortBy = $bindable(),
    sortDesc = $bindable(),
    showId = $bindable(),
    showFilled = $bindable(),
    headings = $bindable(),
    compact = $bindable(),
    folded,
    onfold,
    onsettings,
  }: {
    count: string;
    sorts: { id: S; label: () => string }[];
    sortBy: S;
    sortDesc: boolean;
    showId: boolean;
    showFilled: boolean;
    headings: boolean;
    compact: boolean;
    /** Rodiny jsou sbalené; `null` = seznam teď rodiny ke sbalení nemá. */
    folded: boolean | null;
    onfold: (on: boolean) => void;
    /** Otevře Nastavení na daném oddílu. */
    onsettings: (section: string) => void;
  } = $props();

  let open = $state(false);
  const short = $derived(t().list.sortShort as Record<string, string>);

  function sort(id: S) {
    // z pořadí podle poslední úpravy se zvolené řazení jen zapne, neobrací
    if (sortBy === id && !listFilter.inOrder) sortDesc = !sortDesc;
    else (sortBy = id), (sortDesc = false);
    listFilter.inOrder = false;
  }
  function settings(section: string) {
    open = false;
    onsettings(section);
  }
</script>

<div class="list-tools muted small">
  <span class="count">{count}</span>
  <span class="buttons">
  {#if folded !== null}
    <button class="fold" onclick={() => onfold(!folded)} title={folded ? tx().openAllTitle : tx().closeAllTitle} data-fold={folded ? "closed" : "open"}>
      {folded ? tx().openAll : tx().closeAll}
    </button>
  {/if}
  <button class="sort-button" onclick={() => (open = !open)} title={t().list.sortTitle} aria-expanded={open}>
    {#if listFilter.inOrder}{groupsTx().recentSort}{:else}{short[sortBy]} {sortDesc ? "↓" : "↑"}{/if} ▾
  </button>
  </span>
  {#if open}
    <div class="list-menu" use:dismiss={{ onclose: () => (open = false), opener: ".sort-button" }}>
      <div class="menu-head first">
        {t().list.sortTitle}
        <button class="close" onclick={() => (open = false)} aria-label={t().common.close} title={t().common.close}>✕</button>
      </div>
      {#each sorts as s (s.id)}
        {@const on = sortBy === s.id && !listFilter.inOrder}
        <button class="sort-option" class:on onclick={() => sort(s.id)}>
          {s.label()}{#if on}<span class="dir" title={sortDesc ? t().list.descending : t().list.ascending}>{sortDesc ? "↓" : "↑"}</span>{/if}
        </button>
      {/each}
      <div class="menu-head part">{t().list.columnsTitle}</div>
      <label><input type="checkbox" bind:checked={showId} /> {t().list.id}</label>
      <label><input type="checkbox" bind:checked={showFilled} /> {t().list.filled}</label>
      <label><input type="checkbox" bind:checked={headings} data-headings /> {t().list.headings}</label>
      <label><input type="checkbox" bind:checked={compact} data-compact /> {t().list.compact}</label>
      <label><input type="checkbox" bind:checked={kinHighlight.on} onchange={saveKinHighlight} data-kin /> {kinTx().toggle}</label>
      <div class="links">
        <button class="link" onclick={() => settings("name-mode")}>{tx().namesLink}</button>
        <button class="link" onclick={() => settings("highlight")}>{tx().colorsLink}</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .list-tools { position: relative; display: flex; flex-wrap: wrap; align-items: center; gap: 0.3rem; padding: 0 0.5rem 0.3rem 0.75rem; }
  /* v úzkém seznamu je počet na vlastním řádku a obě tlačítka zůstanou vedle sebe */
  .count { flex: 1 0 auto; white-space: nowrap; }
  .buttons { display: flex; gap: 0.3rem; margin-left: auto; }
  .sort-button, .fold { font-size: 0.8rem; padding: 0.1rem 0.5rem; border: 1px solid var(--border); background: transparent; color: inherit; border-radius: var(--radius); white-space: nowrap; }
  .sort-button:hover, .fold:hover { background: var(--hover); }
  .list-menu {
    position: absolute; z-index: 20; top: 100%; right: 0.5rem; box-sizing: border-box; width: 17rem; max-width: calc(100% - 1rem); max-height: calc(100vh - 14rem); overflow-y: auto;
    display: flex; flex-direction: column; gap: 0.15rem; padding: 0.45rem 0.6rem 0.55rem;
    color: var(--ink); background: var(--panel); border: 1px solid var(--border-strong, var(--border)); border-radius: var(--radius-lg); box-shadow: var(--shadow-lg);
  }
  .menu-head { font-weight: 600; color: var(--muted); }
  .menu-head.first { display: flex; align-items: center; justify-content: space-between; }
  .menu-head.part { margin-top: 0.4rem; padding-top: 0.45rem; border-top: 1px solid var(--border); }
  .close { border: none; background: transparent; font-size: 1rem; line-height: 1; padding: 0.2rem 0.4rem; margin-right: -0.3rem; color: var(--muted); }
  .sort-option { text-align: left; border: none; background: transparent; padding: 0.2rem 0.3rem; border-radius: var(--radius); display: flex; justify-content: space-between; color: inherit; font-size: inherit; }
  .sort-option:hover { background: var(--hover); }
  .sort-option.on { color: var(--accent); font-weight: 600; }
  label { display: flex; align-items: baseline; gap: 0.45rem; padding: 0.12rem 0.3rem; }
  label input { flex: none; margin: 0; }
  .links { display: flex; flex-wrap: wrap; gap: 0.2rem 0.9rem; margin-top: 0.4rem; padding: 0.45rem 0.3rem 0; border-top: 1px solid var(--border); }
  .link { border: none; background: transparent; text-decoration: underline; color: inherit; padding: 0; font-size: inherit; }
</style>
