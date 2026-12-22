<script lang="ts">
  // Tlačítko „Strom odsud“ u označené osoby: strom (nebo vějíř) se přestaví, až když si o to
  // uživatel řekne. Leží nad plochou, takže se s přiblížením nezmenšuje.
  import { t } from "$lib/i18n";

  let { x, y, onclick }: {
    /** Střed horního okraje tlačítka v ploše (px). */
    x: number;
    y: number;
    onclick: () => void;
  } = $props();
</script>

<button class="primary" style:left="{x}px" style:top="{y}px" title={t().tree.treeFrom} data-tree-from {onclick}>{t().tree.treeFromHere}</button>

<style>
  button { position: absolute; z-index: 3; transform: translateX(-50%); padding: 0.25rem 0.7rem; font-size: 0.85rem; font-weight: 600; white-space: nowrap; box-shadow: var(--shadow-sm); }
</style>
