<script lang="ts">
  // Slovo „neověřené“ u data, které ještě není ověřené v prameni.
  import { tx } from "./texts";
</script>

<span class="verify-mark" title={tx().markTitle}>{tx().mark}</span>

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
