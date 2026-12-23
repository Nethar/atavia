<script lang="ts">
  // Tlačítko „Strom odsud“ u označené osoby: strom (nebo vějíř) se přestaví, až když si o to
  // uživatel řekne. Leží nad plochou, takže se s přiblížením nezmenšuje.
  import { t } from "$lib/i18n";

  let { x, y, above = false, align = "center", onclick }: {
    /** Bod na horním okraji tlačítka v ploše (px), s `above` na dolním: jeho střed, začátek, nebo konec. */
    x: number;
    y: number;
    above?: boolean;
    align?: "center" | "start" | "end";
    onclick: () => void;
  } = $props();
  const SHIFT = { center: "-50%", start: "0", end: "-100%" };
</script>

<button class="primary" style:left="{x}px" style:top="{y}px" style:transform="translate({SHIFT[align]}, {above ? "-100%" : "0"})" title={t().tree.treeFrom} data-tree-from {onclick}>{t().tree.treeFromHere}</button>

<style>
  button { position: absolute; z-index: 3; padding: 0.25rem 0.7rem; font-size: 0.85rem; font-weight: 600; white-space: nowrap; box-shadow: var(--shadow-sm); }
</style>
