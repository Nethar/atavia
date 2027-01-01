<script lang="ts">
  // Text se zvýrazněnými hledanými slovy.
  import { highlight } from "$lib/peopleList";

  let { text, words }: { text: string; words: string[] } = $props();
</script>

{#each highlight(text, words) as piece, i (i)}{#if piece.hit}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}

<style>
  mark { background: var(--warn-bg, #ffe28a); color: inherit; border-radius: 2px; }
</style>
