<script lang="ts">
  // Prameny na kartě osoby: název pramene, strana, odkaz na snímek nebo pramen, náhled
  // označené části fotky a přepis zápisu (první řádek, kliknutím celý). Klepnutí na název nebo
  // náhled otevře okno zápisu.
  import { openUrl } from "@tauri-apps/plugin-opener";
  import type { Citation } from "$lib/types";
  import RecordThumb from "./RecordThumb.svelte";
  import { openRecord, realSource, safeUrl, sourceLabel } from "./state.svelte";
  import { tx } from "./texts";

  let {
    citations,
    person,
    locked = false,
    onerror,
  }: { citations: Citation[]; person: number; locked?: boolean; onerror: (m: string) => void } = $props();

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

  const show = (c: Citation) => openRecord({ record: $state.snapshot(c) as Citation, isNew: false, people: [person], locked });
</script>

{#each citations as c, i (i)}
  {@const s = realSource(c.source)}
  {@const url = safeUrl(c.url) ?? safeUrl(s?.url ?? "")}
  {@const lines = c.note.trim() ? c.note.trim().split("\n") : []}
  <span class="citation" title={[s?.author, s?.note].filter(Boolean).join("\n")}>
    <button class="open" title={tx().openRecord} onclick={() => show(c)}>📜 {s ? sourceLabel(s) : tx().noBook}{#if c.page}, {c.page}{/if}</button>
    {#if url}<button class="link" title={tx().openLink} onclick={() => open(url)}>↗</button>{/if}
    {#if c.images?.length}
      <span class="thumbs">
        {#each c.images as m (m)}
          <button class="img" title={tx().openRecord} onclick={() => show(c)}><RecordThumb media={m} frames={c.frames} width={9} height={2.8} /></button>
        {/each}
      </span>
    {/if}
    {#if lines.length > 1}
      <!-- text se rozbalí i sbalí šipkou vlevo, stejně jako události v úpravách -->
      <button class="transcript toggle" class:one={!expanded.has(i)} aria-expanded={expanded.has(i)} title={expanded.has(i) ? tx().showLess : tx().showMore} onclick={() => toggle(i)}>{expanded.has(i) ? c.note.trim() : lines[0]}</button>
    {:else if lines.length}
      <span class="transcript" title={tx().recordText}>{lines[0]}</span>
    {/if}
  </span>
{/each}

<style>
  .citation { display: block; font-size: 0.85rem; color: var(--muted); margin: 0.1rem 0; }
  .open { border: none; background: transparent; color: inherit; padding: 0; font: inherit; text-align: left; }
  .open:hover { color: var(--accent); }
  .img { border: none; background: transparent; padding: 0; }
  .thumbs { display: flex; gap: 0.3rem; flex-wrap: wrap; margin: 0.15rem 0; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0 0.2rem; font-size: 0.85rem; }
  .transcript { display: block; white-space: pre-wrap; color: var(--fg); font-size: var(--font-size); margin: 0.1rem 0 0 1.2rem; }
  .transcript.one { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .toggle { border: none; background: transparent; margin-left: 0.2rem; padding: 0 0 0 1rem; text-align: left; font-family: inherit; position: relative; max-width: calc(100% - 0.2rem); }
  /* šipka je uvnitř odsazení, aby ji zkrácený řádek (overflow: hidden) neořízl */
  .toggle::before { content: "▾"; position: absolute; left: 0; color: var(--muted); }
  .toggle.one::before { content: "▸"; }
  .toggle:hover::before { color: var(--accent); }
</style>
