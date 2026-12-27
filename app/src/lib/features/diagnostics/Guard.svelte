<script lang="ts">
  // Ohraničí část okna: když se nepodaří vykreslit, ukáže se místo ní hláška a zbytek programu
  // běží dál. Bez toho Svelte po první chybě přestane překreslovat celé okno.
  import { untrack, type Snippet } from "svelte";
  import { fillPanel, showPanel } from "./panel";
  import type { Part } from "./report";
  import { renderFailed } from "./watch";

  let {
    part = "other",
    where,
    key,
    float = false,
    onclose,
    children,
  }: {
    part?: Part;
    /** Název části pro popis chyby (z kódu, bez údajů z rodokmenu). */
    where: string;
    /** Po změně (jiná osoba, úprava rodokmenu) se část zkusí vykreslit znovu. */
    key?: unknown;
    /** Část nemá v okně své místo (dialog): hláška se ukáže nad oknem. */
    float?: boolean;
    /** Tlačítko Zavřít v hlášce. */
    onclose?: () => void;
    children: Snippet;
  } = $props();

  let again: (() => void) | null = null;
  let hide: (() => void) | null = null;

  function retry() {
    const reset = again;
    again = null;
    hide?.();
    hide = null;
    reset?.();
  }

  function onerror(error: unknown, reset: () => void) {
    again = reset;
    renderFailed(part, where, error);
    if (float) hide = showPanel({ kind: "render", part, where, error }, { retry, close: onclose });
  }

  let first = true;
  $effect(() => {
    void key;
    if (first) first = false;
    else untrack(retry);
  });
</script>

<svelte:boundary {onerror}>
  {@render children()}
  {#snippet failed(error)}
    {#if !float}
      <div class="problem inline" {@attach (e) => untrack(() => fillPanel(e, { kind: "render", part, where, error }, { retry, close: onclose }))}></div>
    {/if}
  {/snippet}
</svelte:boundary>
