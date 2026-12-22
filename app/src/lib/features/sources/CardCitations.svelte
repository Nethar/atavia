<script lang="ts">
  // Prameny na kartě osoby: název pramene, strana, odkaz na snímek nebo pramen,
  // náhledy výřezů z matriky a přepis zápisu (první řádek, kliknutím celý).
  import { openUrl } from "@tauri-apps/plugin-opener";
  import type { Citation } from "$lib/types";
  import { manageSource, safeUrl, sourceById, sourceLabel } from "./state.svelte";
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
    {#if s}<button class="link manage" title={tx().manageSource} aria-label={tx().manageSource} onclick={() => manageSource(s.id)}>🗂</button>{/if}
    <CitationImages images={c.images} {onerror} />
    {#if lines.length > 1}
      <!-- přepis se rozbalí i sbalí šipkou vlevo, stejně jako události v úpravách -->
      <button class="transcript toggle" class:one={!expanded.has(i)} aria-expanded={expanded.has(i)} title={expanded.has(i) ? tx().showLess : tx().showMore} onclick={() => toggle(i)}>{expanded.has(i) ? c.note.trim() : lines[0]}</button>
    {:else if lines.length}
      <span class="transcript" title={tx().transcript}>{lines[0]}</span>
    {/if}
  </span>
{/each}

<style>
  .manage { font-size: 0.8rem; opacity: 0.7; }
  .manage:hover { opacity: 1; }
  .citation { display: block; font-size: 0.85rem; color: var(--muted); margin: 0.1rem 0; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0 0.2rem; font-size: 0.85rem; }
  .transcript { display: block; white-space: pre-wrap; color: var(--fg); font-size: 0.82rem; margin: 0.1rem 0 0 1.2rem; }
  .transcript.one { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .toggle { border: none; background: transparent; margin-left: 0.2rem; padding: 0 0 0 1rem; text-align: left; font-family: inherit; position: relative; max-width: calc(100% - 0.2rem); }
  /* šipka je uvnitř odsazení, aby ji zkrácený řádek (overflow: hidden) neořízl */
  .toggle::before { content: "▾"; position: absolute; left: 0; color: var(--muted); }
  .toggle.one::before { content: "▸"; }
  .toggle:hover::before { color: var(--accent); }
</style>
