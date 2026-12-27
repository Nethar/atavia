<script lang="ts">
  // Upozornění z načtení souboru. První řádek je věta, další řádky jsou příklady k ní
  // (skládá je jádro, `gedcom::with_examples`).
  let { warnings }: { warnings: string[] } = $props();
</script>

<ul>
  {#each warnings as warning}
    {@const [text, ...examples] = warning.split("\n")}
    <li>{text}{#each examples as example}<div class="example">{example}</div>{/each}</li>
  {/each}
</ul>

<style>
  ul { max-height: 16rem; overflow-y: auto; margin: 0.3rem 0 0; padding-left: 1.2rem; }
  /* cesta k souboru nemá mezery, zalomí se kdekoli */
  .example { margin-left: 0.8rem; color: var(--muted); overflow-wrap: anywhere; }
</style>
