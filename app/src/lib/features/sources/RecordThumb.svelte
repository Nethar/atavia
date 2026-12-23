<script lang="ts">
  // Náhled zápisu: označená část fotky (bez rámečku celá fotka). Podržení myši ji zvětší.
  import { hoverPreview } from "../media/hoverPreview";
  import { imageUrl } from "../media/api";
  import type { ImageFrame } from "$lib/types";
  import { cover, frameOf } from "./frames";

  let {
    media,
    frames,
    width = 7.5,
    height = 2.6,
    alt = "",
  }: {
    media: number;
    frames?: ImageFrame[];
    /** Rozměry v rem. */
    width?: number;
    height?: number;
    alt?: string;
  } = $props();

  let natural = $state({ w: 0, h: 0 });
  let failed = $state(false);
  let box = $state({ w: 0, h: 0 });
  const frame = $derived(frameOf(frames, media));
  const url = $derived(imageUrl(media));
  const place = $derived(natural.w && box.w ? cover(natural, box, frame) : null);
</script>

{#if !failed}
  <span class="thumb" style:width="{width}rem" style:height="{height}rem" bind:clientWidth={box.w} bind:clientHeight={box.h} use:hoverPreview={{ url, frame }}>
    <img
      src={url}
      {alt}
      draggable="false"
      onload={(e) => {
        const i = e.currentTarget as HTMLImageElement;
        natural = { w: i.naturalWidth, h: i.naturalHeight };
      }}
      onerror={() => (failed = true)}
      style:width={place ? `${place.width}px` : "100%"}
      style:height={place ? `${place.height}px` : "100%"}
      style:left={place ? `${place.left}px` : "0"}
      style:top={place ? `${place.top}px` : "0"}
      style:visibility={place ? "visible" : "hidden"}
    />
  </span>
{/if}

<style>
  .thumb { position: relative; display: block; flex: none; overflow: hidden; border-radius: 0.3rem; border: 1px solid var(--border); background: var(--panel-2); }
  img { position: absolute; max-width: none; }
</style>
