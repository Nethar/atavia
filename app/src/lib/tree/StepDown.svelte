<script lang="ts" module>
  import type { PersonRef } from "$lib/types";

  /** Děti hlavní osoby pro skok o generaci dolů (příkaz `tree_step_down`). */
  export interface StepDownInfo {
    children: PersonRef[];
    /** Dítě, které se nabídne jménem; null, když má uživatel vybrat sám. */
    pick: number | null;
    /** Osoba, od které uživatel nahoru přišel. */
    from: number | null;
  }

  /** Strana hlavní osoby, na které jsou mladší generace. */
  export type Side = "below" | "above" | "left" | "right";
  const ARROWS: Record<Side, string> = { below: "↓", above: "↑", left: "←", right: "→" };
</script>

<script lang="ts">
  // Tlačítko „↓ jméno dítěte ▾“ u hlavní osoby stromu předků: strom přejde na její dítě, takže
  // doroste o generaci dolů. Leží nad plochou, s přiblížením se nezmenšuje.
  import { t } from "$lib/i18n";

  let { x, y, side, info, width = $bindable(0), onstep, onmenu }: {
    /** Bod na hraně boxu, u kterého tlačítko začíná (px plochy). */
    x: number;
    y: number;
    side: Side;
    info: StepDownInfo;
    /** Šířka tlačítka, aby se na něj u „Celý strom“ nechalo místo. */
    width?: number;
    onstep: (id: number) => void;
    /** Otevře nabídku všech dětí v daném místě okna. */
    onmenu: (x: number, y: number) => void;
  } = $props();

  const child = $derived(info.children.find((c) => c.id === info.pick));
  const label = $derived(child ? child.name || t().common.noName : t().tree.stepDownChoose);
  function openMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    onmenu(r.left, r.bottom + 4);
  }
</script>

<div class="step {side}" style:left="{x}px" style:top="{y}px" bind:offsetWidth={width} data-step-down>
  <button class="go" title={child ? t().tree.stepDownTitle : t().tree.stepDownOthers} aria-haspopup={child ? undefined : "menu"} onclick={(e) => (child ? onstep(child.id) : openMenu(e))}>
    <span aria-hidden="true">{ARROWS[side]}</span><span class="name">{label}</span>{#if !child}<span aria-hidden="true">▾</span>{/if}
  </button>
  {#if child && info.children.length > 1}
    <button class="others" title={t().tree.stepDownOthers} aria-label={t().tree.stepDownOthers} aria-haspopup="menu" onclick={openMenu}>▾</button>
  {/if}
</div>

<style>
  .step { position: absolute; z-index: 2; display: flex; }
  .below { transform: translateX(-50%); }
  .above { transform: translate(-50%, -100%); }
  .left { transform: translate(-100%, -50%); }
  .right { transform: translateY(-50%); }
  button {
    display: inline-flex; align-items: center; gap: 0.35rem; white-space: nowrap; font-size: 0.85rem; color: var(--accent);
    background: var(--panel); border: 1px dashed var(--border-strong); box-shadow: var(--shadow-sm);
  }
  .name { max-width: 16rem; overflow: hidden; text-overflow: ellipsis; }
  .go:not(:last-child) { border-top-right-radius: 0; border-bottom-right-radius: 0; }
  .others { margin-left: -1px; padding-inline: 0.45rem; border-top-left-radius: 0; border-bottom-left-radius: 0; }
</style>
