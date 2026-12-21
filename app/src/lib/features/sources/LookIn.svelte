<script lang="ts">
  // Událost bez pramene na kartě osoby: „Hledej v: Matrika Z 1784–1860, Mirotice“ podle
  // druhu, roku a obce události (rozsah pramene nebo jeho citace). Tlačítkem se pramen
  // k události rovnou přidá, odkazem ↗ se otevře sken.
  import { openUrl } from "@tauri-apps/plugin-opener";
  import type { CardEvent } from "$lib/types";
  import { safeUrl, sourceById, sourceLabel, sourcesState, suggest } from "./state.svelte";
  import { tx } from "./texts";

  let {
    event,
    locked = false,
    onadd,
    onerror,
  }: {
    event: CardEvent;
    locked?: boolean;
    onadd: (source: number) => void;
    onerror: (message: string) => void;
  } = $props();

  /** Druhy událostí, které se zapisují do matrik. */
  const KINDS = ["birth", "baptism", "marriage", "death", "burial"];

  let found: number | null = $state(null);

  $effect(() => {
    const q = { kind: event.kind, date: event.date, place: event.place };
    void sourcesState.list;
    found = null;
    if (!KINDS.includes(q.kind) || !sourcesState.list.length) return;
    let alive = true;
    suggest([q]).then(([s]) => {
      if (alive) found = s.fits[0] ?? null;
    });
    return () => {
      alive = false;
    };
  });

  const source = $derived(found === null ? undefined : sourceById(found));
  const url = $derived(safeUrl(source?.url ?? ""));
</script>

{#if source}
  <span class="look" title={tx().lookInTitle}>
    🔎 {tx().lookIn} <b>{sourceLabel(source)}</b>
    {#if url}<button class="link" title={tx().openLink} onclick={() => openUrl(url).catch((e) => onerror(String(e)))}>↗</button>{/if}
    <button class="link" disabled={locked} onclick={() => onadd(source.id)}>{tx().lookInAdd}</button>
  </span>
{/if}

<style>
  .look { display: block; font-size: 0.82rem; color: var(--muted); margin: 0.1rem 0; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0 0.25rem; font-size: 0.82rem; }
</style>
