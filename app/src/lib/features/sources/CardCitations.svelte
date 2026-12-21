<script lang="ts">
  // Prameny na kartě osoby: název pramene, strana, odkaz na snímek nebo pramen,
  // náhledy výřezů z matriky a přepis zápisu (první řádek, kliknutím celý).
  import { openUrl } from "@tauri-apps/plugin-opener";
  import type { Citation } from "$lib/types";
  import { safeUrl, sourceById, sourceLabel } from "./state.svelte";
  import CitationImages from "./CitationImages.svelte";
  import { tx } from "./texts";

  let { citations, onerror }: { citations: Citation[]; onerror: (m: string) => void } = $props();

  let expanded = $state(new Set<number>());

  function open(url: string | null) {
    if (url) openUrl(url).catch((e) => onerror(String(e)));
  }

  function toggle(i: number) {
    const next = new Set(expanded);
    if (next.has(i)) next.delete(i);
    else next.add(i);
    expanded = next;
  }
</script>

{#each citations as c, i (i)}
  {@const s = sourceById(c.source)}
  {@const url = safeUrl(c.url) ?? safeUrl(s?.url ?? "")}
  {@const lines = c.note.trim() ? c.note.trim().split("\n") : []}
  <span class="citation" title={[s?.author, s?.note].filter(Boolean).join("\n")}>
    📜 {sourceLabel(s)}{#if c.page}, {c.page}{/if}
    {#if url}<button class="link" title={tx().openLink} onclick={() => open(url)}>↗</button>{/if}
    <CitationImages images={c.images} {onerror} />
    {#if lines.length}
      {#if expanded.has(i)}
        <span class="transcript">{c.note.trim()}</span>
        <button class="link" onclick={() => toggle(i)}>{tx().showLess}</button>
      {:else}
        <span class="transcript one" title={tx().transcript}>{lines[0]}</span>
        {#if lines.length > 1}<button class="link" onclick={() => toggle(i)}>{tx().showMore}</button>{/if}
      {/if}
    {/if}
  </span>
{/each}

<style>
  .citation { display: block; font-size: 0.85rem; color: var(--muted); margin: 0.1rem 0; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0 0.2rem; font-size: 0.85rem; }
  .transcript { display: block; white-space: pre-wrap; color: var(--fg); font-size: 0.82rem; margin: 0.1rem 0 0 1.2rem; }
  .transcript.one { display: inline-block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: calc(100% - 7rem); vertical-align: bottom; }
</style>
