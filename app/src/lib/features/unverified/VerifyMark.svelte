<script lang="ts">
  // Slovo „neověřené“ u události, která ještě není ověřená v prameni; bublina řekne, co ověřit.
  import { tx } from "./texts";

  let { note = "" }: { note?: string } = $props();
</script>

<span class="verify-mark" title={note.trim() ? `${tx().what} ${note}` : tx().markTitle}>{tx().mark}</span>

<style>
  .verify-mark {
    display: inline-block;
    margin-left: 0.3em;
    padding: 0 0.4em;
    border-radius: 0.3em;
    background: var(--warn-bg);
    color: var(--warn-ink);
    font-size: 0.8em;
    font-weight: normal;
    line-height: 1.3;
    white-space: nowrap;
    cursor: help;
  }
</style>
