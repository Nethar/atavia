<script module lang="ts">
  import type { NewsItem } from "./items";

  export interface ShownNews extends NewsItem {
    title: string;
    text: string;
    /** Adresa obrázku. */
    image: string;
  }
</script>

<script lang="ts">
  // Velké novinky po aktualizaci: nejnovější první, šipkami ke starším.
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import { openHelp } from "../help/help";
  import { tx } from "./texts";

  let { items, onclose }: { items: ShownNews[]; onclose: () => void } = $props();

  let index = $state(0);
  const item = $derived(items[index]);

  function move(step: number) {
    index = Math.min(items.length - 1, Math.max(0, index + step));
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === "ArrowLeft") move(-1);
    else if (e.key === "ArrowRight") move(1);
  }
</script>

<svelte:window {onkeydown} />

<Modal title={tx().title} {onclose}>
  <img class="whats-new" src={item.image} alt="" decoding="sync" />
  <div class="text">
    <p class="version">{tx().inVersion(item.version)}</p>
    <h3>{item.title}</h3>
    <p>{item.text}</p>
  </div>
  {#snippet footer()}
    {#if items.length > 1}
      <div class="arrows">
        <button onclick={() => move(-1)} disabled={index === 0} title={tx().newer} aria-label={tx().newer}>‹</button>
        <span>{tx().counter(index + 1, items.length)}</span>
        <button onclick={() => move(1)} disabled={index === items.length - 1} title={tx().older} aria-label={tx().older}>›</button>
      </div>
    {/if}
    <button class="link" onclick={() => openHelp(item.help)}>{tx().details}</button>
    <button class="primary" onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  :global(.modal:has(> .body img.whats-new)) { width: min(42rem, 94vw); }
  /* obrázek až k okrajům okna (Modal má v těle odsazení 1rem) */
  img {
    display: block; width: calc(100% + 2rem); margin: -1rem -1rem 0; aspect-ratio: 2 / 1; object-fit: cover;
    border-bottom: 1px solid var(--border);
  }
  /* pevné místo pro tři řádky, aby šipky při listování neposkakovaly */
  .text { padding: 1rem 0.4rem 0.2rem; min-height: 8.6rem; }
  p { margin: 0; line-height: 1.5; font-size: 1.05rem; }
  .version { color: var(--accent); font-weight: 600; font-size: 0.9rem; }
  h3 { margin: 0.2rem 0 0.4rem; font-size: 1.45rem; font-family: var(--font-name); }
  .arrows { display: flex; align-items: center; gap: 0.6rem; margin-right: auto; color: var(--muted); }
  .arrows button { width: 2.2rem; padding-inline: 0; }
  .link { border: none; background: transparent; color: var(--accent); text-decoration: underline; cursor: pointer; }
  .link:hover { background: transparent; }
</style>
