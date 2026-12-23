<script lang="ts">
  // Výběr fotek do videa Životní příběh: mřížka náhledů se zaškrtávátky, nejvýš MAX_PHOTOS.
  // Každá změna platí hned, náhled videa se překreslí pod oknem.
  import Modal from "$lib/Modal.svelte";
  import { t } from "$lib/i18n";
  import { mediaUrl } from "$lib/labels";
  import { MAX_PHOTOS, shownPhotos, togglePhoto } from "./photos";
  import { tx } from "./texts";
  import type { LifePhoto } from "./types";

  let {
    photos,
    picked,
    onpick,
    onclose,
  }: {
    photos: LifePhoto[];
    /** Vybrané fotky, null = automaticky. */
    picked: number[] | null;
    onpick: (ids: number[] | null) => void;
    onclose: () => void;
  } = $props();

  const on = $derived(shownPhotos(photos, picked).map((p) => p.id));
  /** Rok a název; rok obsažený už v názvu se neopakuje. */
  const caption = (p: LifePhoto) =>
    [p.year && !p.title.includes(String(p.year)) ? p.year : null, p.title].filter(Boolean).join(" · ") || tx().photoNoYear;
  const full = $derived(on.length >= MAX_PHOTOS);
</script>

<Modal title={tx().photosTitle} {onclose} wide>
  <p class="hint">{tx().photosHint(MAX_PHOTOS)} <b>{tx().photosChosen(on.length, MAX_PHOTOS)}</b></p>
  <div class="grid">
    {#each photos as p (p.id)}
      {@const checked = on.includes(p.id)}
      <label class="tile" class:on={checked} class:off={!checked && full} title={p.title}>
        <img src={mediaUrl(p.id)} alt="" loading="lazy" />
        <span class="name">
          <input type="checkbox" {checked} disabled={!checked && full} onchange={() => onpick(togglePhoto(photos, picked, p.id))} />
          <span>{caption(p)}</span>
        </span>
      </label>
    {/each}
  </div>
  {#snippet footer()}
    <button class="auto" onclick={() => onpick(null)} disabled={picked === null} title={tx().photosAutoHint(MAX_PHOTOS)}>{tx().photosAuto}</button>
    <button class="primary" onclick={onclose}>{t().common.done}</button>
  {/snippet}
</Modal>

<style>
  .hint { margin: 0 0 0.75rem; color: var(--muted); }
  .hint b { color: var(--ink, inherit); white-space: nowrap; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(8.5rem, 1fr)); gap: 0.6rem; }
  .tile {
    display: flex; flex-direction: column; gap: 0.3rem; padding: 0.3rem; min-width: 0; cursor: pointer; font-size: 0.85rem;
    border: 1px solid var(--border); border-radius: var(--radius, 0.5rem);
  }
  .tile.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .tile.off { opacity: 0.5; cursor: default; }
  .tile img { width: 100%; aspect-ratio: 4 / 3; object-fit: contain; border-radius: 0.25rem; background: var(--panel-2); }
  .name { display: flex; align-items: center; gap: 0.35rem; min-width: 0; }
  .name input { flex: none; margin: 0; }
  .name span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .auto { margin-right: auto; }
</style>
