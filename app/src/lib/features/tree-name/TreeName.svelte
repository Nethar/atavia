<script lang="ts">
  // Název rodokmenu v horní liště: vypadá jako text, kliknutím otevře Údaje o rodokmenu.
  import { treeFile } from "$lib/readOnly.svelte";
  import { fileName } from "$lib/recent";
  import type { TreeOverview } from "$lib/types";
  import { tx } from "./texts";

  let { tree, onopen }: { tree: TreeOverview; onopen: () => void } = $props();

  const file = $derived(tree.path ? fileName(tree.path) : null);
</script>

<button class="tree-name" onclick={onopen} title={treeFile.readOnly ? tx().hintReadOnly(file) : tx().hint(file)}>{tree.name}</button>

<style>
  /* okraj zleva s vnitřním okrajem tlačítka dá dohromady stejné místo, jaké měl samotný text */
  /* v užším okně se dlouhý název zkrátí (celý je v bublině), aby se kvůli němu lišta nezalomila */
  .tree-name { margin-left: 0.05rem; font-weight: 600; font-family: var(--font-name); max-width: clamp(11rem, 100vw - 74rem, 19.1rem); overflow: hidden; text-overflow: ellipsis; }
</style>
