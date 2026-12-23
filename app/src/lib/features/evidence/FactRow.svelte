<svelte:options namespace="svg" />

<script lang="ts">
  // Jeden barevný řádek (N, O, Z) ve stromu. Kliknutí má vlastní, box pod ním jen označuje osobu.
  import { EXTRA_ICONS, ROW_BASE, ROW_H, ROW_TEXT, type FactRow } from "./rows";

  let { row, onpick }: { row: FactRow; onpick?: (e: MouseEvent) => void } = $props();
</script>

{#snippet content()}
  {#if row.tone !== "plain"}<rect width={row.w} height={ROW_H} rx="5" />{/if}
  {#if row.extra}
    <!-- <g> kolem: <title> přímo ve větvi by Svelte vytvořil jako HTML a řádek by nebyl vidět -->
    <g>
      <!-- průhledná plocha, aby bublina naskočila i mezi písmeny -->
      <rect width={row.w} height={ROW_H} class="hover" />
      <path d={EXTRA_ICONS[row.extra.kind]} class="icon" />
      <text x={ROW_TEXT} y={ROW_BASE}>{row.text}</text>
      <title>{row.extra.hint}</title>
    </g>
  {:else if row.letter}
    <text x="7" y={ROW_BASE} class="letter">{row.letter}</text>
    <text x={ROW_TEXT} y={ROW_BASE}>{row.text}</text>
  {:else}
    <text x={row.w / 2} y={ROW_BASE} text-anchor="middle">{row.text}</text>
  {/if}
  {#if row.tone === "record"}<path d="M{row.w - 15} 10.5l3 3l5.5 -7" />{/if}
{/snippet}

{#if row.tip && onpick}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <g class="fact {row.tone} active" transform="translate({row.x} {row.y})" data-fact={row.key} role="button" tabindex="-1" onclick={(e) => { e.stopPropagation(); onpick(e); }} ondblclick={(e) => e.stopPropagation()}>
    {@render content()}
    <title>{row.tip}</title>
  </g>
{:else}
  <g class="fact {row.tone}" transform="translate({row.x} {row.y})">{@render content()}</g>
{/if}

<style>
  .active { cursor: pointer; }
  .active:hover rect { stroke: var(--accent); stroke-width: 1.5; }
  text { fill: var(--muted); font-size: 11.5px; }
  .letter { font-weight: 700; }
  path { fill: none; stroke: var(--record-ink); stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .icon { stroke: var(--muted); stroke-width: 1.2; }
  .hover { fill: transparent; }
  .record rect { fill: var(--record); }
  .record text { fill: var(--record-ink); }
  .known rect { fill: var(--known); }
  .known text { fill: var(--known-ink); }
  .unknown rect { fill: var(--nothing); }
  .unknown text { fill: var(--nothing-ink); }
</style>
