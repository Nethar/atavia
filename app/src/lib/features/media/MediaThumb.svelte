<script lang="ts">
  import { hoverPreview } from "$lib/features/media/hoverPreview";
  import { tx } from "./texts";
  // Náhled média: obrázek, nebo ikona s příponou souboru. Chybějící soubor je zřetelně označený.
  import { imageUrl, isAudio, isVideo, isViewable, type MediaItem } from "./api";

  let {
    item,
    version = 0,
    fit = "cover",
    preview = false,
  }: {
    item: MediaItem;
    version?: number;
    fit?: "cover" | "contain";
    /** Podržení myši ukáže obrázek zvětšený (malé náhledy, ne velká mřížka). */
    preview?: boolean;
  } =
    $props();
  let failed = $state(false);
  $effect(() => {
    void item.id;
    void version;
    failed = false;
  });
</script>

{#if item.missing}
  <span class="icon missing" title={tx().missingTitle(item.linked_path ?? "")}>
    <b>?</b><small>{tx().missingShort}</small>
  </span>
{:else if isViewable(item) && !failed}
  <img src={imageUrl(item.id, version)} alt={item.title} loading="lazy" style:object-fit={fit} onerror={() => (failed = true)} use:hoverPreview={preview ? imageUrl(item.id, version) : null} />
{:else}
  <span class="icon">
    <b>
      {isAudio(item)
        ? "🔊"
        : isVideo(item)
          ? "🎬"
          : item.kind === "document"
            ? "📄"
            : item.kind === "photo" || item.kind === "portrait"
              ? "🖼"
              : "📎"}
    </b>
    <small>{item.file_type.toUpperCase() || tx().fileShort}</small>
  </span>
{/if}

<style>
  img { width: 100%; height: 100%; display: block; }
  .icon {
    width: 100%; height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center;
    gap: 0.2rem; background: color-mix(in srgb, var(--muted) 14%, transparent); color: var(--muted);
  }
  .icon b { font-size: 1.6rem; font-weight: 400; }
  .icon small { font-size: 0.7rem; letter-spacing: 0.03em; }
  .missing { background: color-mix(in srgb, var(--danger) 12%, transparent); color: var(--danger); }
</style>
