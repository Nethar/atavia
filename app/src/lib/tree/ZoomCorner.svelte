<script lang="ts">
  import { withKeys } from "$lib/keys";
  // Lupa v rohu plochy stromu jako v mapách: − 100 % + · Celý · Na osobu, a „?“ s nápovědou.
  import { t } from "$lib/i18n";
  import Tip from "$lib/tips/Tip.svelte";

  let {
    scale,
    onzoom,
    onreset,
    onfit,
    oncenter,
    help,
    tip,
  }: {
    scale: number;
    /** Zvětší (factor > 1) či zmenší kolem středu plochy. */
    onzoom: (factor: number) => void;
    /** Skutečná velikost (100 %). */
    onreset: () => void;
    onfit: () => void;
    oncenter?: () => void;
    /** Jak se strom ovládá myší (ukáže se po najetí na „?“). */
    help: string;
    /** Klíč tipu: poprvé se nápověda ukáže v bublině nad lupou. */
    tip?: string;
  } = $props();
</script>

{#if tip}<Tip id={tip} text="{withKeys(help)} {t().common.tipLater}" arrow="down-right" style="right: 0.75rem; bottom: 3.6rem" />{/if}
<div class="zoom">
  <button onclick={() => onzoom(1 / 1.25)} title={t().tree.zoomOut} aria-label={t().tree.zoomOut}>−</button>
  <button class="pct" onclick={onreset} title={t().tree.zoomReset}>{Math.round(scale * 100)} %</button>
  <button onclick={() => onzoom(1.25)} title={t().tree.zoomIn} aria-label={t().tree.zoomIn}>+</button>
  <span class="sep"></span>
  <button onclick={onfit}>{t().tree.fitAll}</button>
  {#if oncenter}<button onclick={oncenter}>{t().tree.centerPerson}</button>{/if}
  <span class="help" title={withKeys(help)} aria-label={withKeys(help)} role="note">?</span>
</div>

<style>
  .zoom {
    position: absolute; right: 0.75rem; bottom: 0.75rem; z-index: 5;
    display: flex; align-items: center; gap: 2px; padding: 3px;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow);
  }
  button { border-color: transparent; background: transparent; padding: 0.2rem 0.55rem; min-width: 2rem; }
  button:hover { background: var(--panel-2); }
  .pct { min-width: 3.8rem; font-variant-numeric: tabular-nums; color: var(--muted); }
  .sep { width: 1px; align-self: stretch; margin: 0.2rem 0.2rem; background: var(--border); }
  .help {
    display: inline-grid; place-items: center; width: 1.4rem; height: 1.4rem; margin: 0 0.25rem;
    border-radius: 50%; border: 1px solid var(--border-strong); color: var(--muted); font-size: 0.8rem; cursor: help;
  }
</style>
