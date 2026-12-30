<script lang="ts">
  import { t } from "$lib/i18n";
  // Jednoduché modální okno. Escape, křížek nebo klik mimo okno ho zavře.
  // Má-li okno rozepsané změny (`dirty`), nejdřív se zeptá, zda je zahodit.
  // Před zavřením nebo výměnou rodokmenu a před koncem programu se okno zavře stejně jako
  // křížkem, takže si uloží své úpravy (`$lib/leave`). Okno, které výměnu samo provádí
  // (import, obnova zálohy), má `keepOnLeave`.
  import { onMount, type Snippet } from "svelte";
  import { onLeave } from "$lib/leave";
  import Guard from "$lib/features/diagnostics/Guard.svelte";

  let {
    title,
    onclose,
    children,
    footer,
    wide = false,
    huge = false,
    full = false,
    dirty,
    keepOnLeave = false,
    keepOnBackdrop = false,
    page,
  }: {
    title: string;
    onclose: () => void;
    children: Snippet;
    footer?: Snippet;
    wide?: boolean;
    /** Okno s fotkou: co nejširší. */
    huge?: boolean;
    /** Okno s mapou nebo osou: téměř přes celou obrazovku, obsah vyplní celou výšku. */
    full?: boolean;
    /** Vrací true, když jsou v okně neuložené změny. */
    dirty?: () => boolean;
    /** Okno při výměně rodokmenu nezavírat (výměnu provádí samo). */
    keepOnLeave?: boolean;
    /** Klik mimo okno ho nezavře (okno s běžící prací). */
    keepOnBackdrop?: boolean;
    /** Krok průvodce: každý další se ukáže odshora, ne posunutý jako předchozí. */
    page?: string;
  } = $props();

  onMount(() => onLeave(() => (keepOnLeave ? undefined : onclose())));

  let dialog = $state<HTMLDivElement | null>(null);
  let body = $state<HTMLDivElement | null>(null);
  let asking = $state(false);

  $effect(() => {
    void page;
    if (body) body.scrollTop = 0;
  });

  function requestClose() {
    if (dirty?.()) asking = true;
    else onclose();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || e.defaultPrevented) return;
    // Escape zavře jen nejvrchnější okno, ne i okna pod ním.
    const open = document.querySelectorAll('[role="dialog"][aria-modal="true"]');
    if (open[open.length - 1] !== dialog) return;
    e.preventDefault();
    if (asking) asking = false;
    else requestClose();
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop" role="presentation" onmousedown={(e) => e.target === e.currentTarget && !keepOnBackdrop && requestClose()}>
  <div class="modal" class:wide class:huge class:full role="dialog" aria-modal="true" aria-label={title} bind:this={dialog}>
    <header><h2>{title}</h2><button class="close" onclick={requestClose} aria-label={t().common.close}>✕</button></header>
    <div class="body" bind:this={body}><Guard part="window" where="obsah okna">{@render children()}</Guard></div>
    {#if asking}
      <div class="discard" role="alertdialog" aria-label={t().common.discardQuestion}>
        <span>{t().common.discardQuestion}</span>
        <button onclick={() => (asking = false)}>{t().common.keepEditing}</button>
        <button class="danger" onclick={onclose}>{t().common.discard}</button>
      </div>
    {:else if footer}<footer>{@render footer()}</footer>{/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed; inset: 0; z-index: 20; display: grid; place-items: center;
    background: var(--backdrop);
  }
  .modal {
    width: min(34rem, 94vw); max-height: 90vh; display: flex; flex-direction: column;
    background: var(--panel); border: 1px solid var(--border); border-radius: calc(var(--radius-lg) + 2px);
    box-shadow: var(--shadow-lg);
  }
  .modal.wide { width: min(52rem, 96vw); }
  .modal.huge { width: min(70rem, 96vw); }
  .modal.full { width: 96vw; height: 92vh; max-height: none; }
  .modal.full .body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; padding: 0.9rem 1.1rem 0.7rem; border-bottom: 1px solid var(--border); }
  h2 { margin: 0; font-size: 1.1rem; flex: 1; font-family: var(--font-name); }
  .close { border: none; background: transparent; font-size: 1rem; color: var(--muted); }
  .body { padding: 1rem; overflow-y: auto; }
  .discard {
    display: flex; gap: 0.5rem; align-items: center; padding: 0.75rem 1.1rem;
    border-top: 1px solid var(--border); background: color-mix(in srgb, var(--danger, #c0392b) 10%, var(--panel-2));
    border-radius: 0 0 calc(var(--radius-lg) + 1px) calc(var(--radius-lg) + 1px);
  }
  .discard span { flex: 1; }
  footer {
    display: flex; gap: 0.5rem; justify-content: flex-end; padding: 0.75rem 1.1rem;
    border-top: 1px solid var(--border); background: var(--panel-2);
    border-radius: 0 0 calc(var(--radius-lg) + 1px) calc(var(--radius-lg) + 1px);
  }
</style>
