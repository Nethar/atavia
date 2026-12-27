<script lang="ts">
  // Okno při zavírání programu nebo rodokmenu: že se ještě ukládá, nebo co se uložit nepodařilo.
  import { locale } from "$lib/i18n";
  import { closing, decide } from "./closing.svelte";
  import { tx } from "./texts";

  const failed = $derived(closing.failed);
  const time = $derived(failed?.at.toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit", second: "2-digit" }) ?? "");

  let again = $state<HTMLButtonElement>();
  $effect(() => {
    if (failed && !closing.retrying) again?.focus();
  });

  // klávesy nepatří oknům ani zkratkám pod tímto oknem
  function keydown(e: KeyboardEvent) {
    if (!closing.on || (!failed && !closing.slow)) return;
    e.stopPropagation();
    if (!["Tab", "Enter", " "].includes(e.key)) e.preventDefault();
  }
</script>

<svelte:window onkeydowncapture={keydown} />

{#if failed}
  <div class="backdrop">
    <div class="box" role="dialog" aria-modal="true" aria-label={tx().title} data-closing="failed">
      <h2>{tx().title}</h2>
      <p class="what"><strong>{failed.title}</strong></p>
      {#if failed.lines.length}
        <ul>{#each failed.lines as line, i (i)}<li>{line}</li>{/each}</ul>
      {/if}
      <p>{tx().why(failed.reason)}</p>
      <p class="muted">{tx().rest} {tx().tried(time)}</p>
      <footer>
        {#if closing.done}
          <span class="state" role="status">✓ {tx().saved}</span>
        {:else if closing.retrying}
          <span class="state" role="status">{tx().saving}</span>
        {/if}
        <button disabled={closing.retrying} onclick={() => decide(false)}>{closing.closes === "program" ? tx().closeAnyway : tx().leaveAnyway}</button>
        <button class="primary" bind:this={again} disabled={closing.retrying} onclick={() => decide(true)}>{tx().again}</button>
      </footer>
    </div>
  </div>
{:else if closing.slow}
  <div class="backdrop">
    <div class="box small" role="status" data-closing="saving">{tx().saving}</div>
  </div>
{/if}

<style>
  .backdrop { position: fixed; inset: 0; z-index: 1000; display: grid; place-items: center; background: var(--backdrop); }
  .box {
    width: min(32rem, 94vw); max-height: 90vh; overflow-y: auto; box-sizing: border-box; padding: 1rem 1.1rem;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--shadow-lg);
  }
  .box.small { width: auto; }
  h2 { margin: 0 0 0.6rem; font-size: 1.1rem; font-family: var(--font-name); }
  p { margin: 0.5rem 0; }
  ul { margin: 0.3rem 0 0.8rem; padding-left: 1.2rem; }
  li { overflow-wrap: anywhere; }
  .muted { color: var(--muted); }
  footer { display: flex; flex-wrap: wrap; gap: 0.5rem; justify-content: flex-end; align-items: center; margin-top: 1rem; }
  .state { margin-right: auto; }
</style>
