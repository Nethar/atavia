<script lang="ts">
  // Jeden zápis z pramene na jednom řádku: náhled označené části, pramen, strana a kde ještě
  // tentýž zápis je. Klepnutím se otevře okno zápisu.
  import { rowKeys } from "$lib/rowKeys";
  import type { Citation } from "$lib/types";
  import RecordThumb from "./RecordThumb.svelte";
  import { realSource } from "./state.svelte";
  import { tx } from "./texts";

  let {
    record,
    also = "",
    onopen,
    onremove,
  }: {
    record: Citation;
    also?: string;
    onopen: () => void;
    onremove?: () => void;
  } = $props();

  const source = $derived(realSource(record.source));
  const line = $derived(record.note.split("\n").find((l) => l.trim())?.trim() ?? "");
  const title = $derived(source?.title ?? (line || record.url.trim() || tx().noBook));
  const details = $derived(
    [record.page.trim(), (record.images?.length ?? 0) > 1 ? tx().photosCount(record.images!.length) : "", also].filter(Boolean).join(" · "),
  );
</script>

<div class="record" class:loose={!source} use:rowKeys>
  <button type="button" class="open" title={tx().openRecord} onclick={onopen}>
    {#if record.images?.length}<RecordThumb media={record.images[0]} frames={record.frames} />{/if}
    <span class="text">
      <span class="title">{title}</span>
      {#if details}<span class="details">{details}</span>{/if}
      {#if source && line}<span class="line">{line}</span>{/if}
    </span>
  </button>
  {#if onremove}<button type="button" class="remove" tabindex="-1" data-row-remove title={tx().removeCitation} aria-label={tx().removeCitation} onclick={onremove}>✕</button>{/if}
</div>

<style>
  .record { display: flex; align-items: center; border: 1px solid var(--border); border-radius: 0.5rem; background: var(--panel-2); }
  .record:hover { border-color: var(--accent); }
  .open { flex: 1; min-width: 0; display: flex; align-items: center; gap: 0.7rem; border: none; background: transparent; color: inherit; text-align: left; padding: 0.4rem 0.55rem; font: inherit; }
  .text { display: flex; flex-direction: column; min-width: 0; }
  .title, .details, .line { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .title { white-space: normal; overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .details, .line { font-size: 0.8rem; color: var(--muted); }
  .line { font-style: italic; }
  .remove { flex: none; border: none; background: transparent; color: var(--muted); padding: 0.3rem 0.6rem; }
</style>
