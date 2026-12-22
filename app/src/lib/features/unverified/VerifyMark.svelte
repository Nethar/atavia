<script lang="ts">
  // Nenápadný otazník u data, které ještě není ověřené v prameni.
  import { tx } from "./texts";
</script>

<span class="verify-mark" role="img" title={tx().markTitle} aria-label={tx().mark}>?</span>

<style>
  .verify-mark {
    display: inline-block;
    min-width: 1.05em;
    margin-left: 0.3em;
    padding: 0 0.2em;
    border-radius: 0.6em;
    background: var(--warn-bg);
    color: var(--warn-ink);
    font-size: 0.8em;
    font-weight: 600;
    line-height: 1.3;
    text-align: center;
    cursor: help;
  }
</style>
