<script lang="ts">
  // Portrét v záhlaví karty osoby: kliknutím na portrét (nebo iniciály) se otevře malá
  // nabídka Změnit / Z fotek v rodokmenu / Udělat výřez / Odebrat / Uložit na disk / Kopírovat do schránky. Při najetí
  // myší se přes portrét ukáže, že jde změnit. Po výběru fotky se okno výřezu zeptá, zda použít
  // celou fotku, nebo jen její část. Změna se uloží hned
  // jako samostatný krok, který jde vrátit tlačítkem Zpět.
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import Modal from "$lib/Modal.svelte";
  import type { Edited, PortraitChange } from "$lib/types";
  import CropDialog, { type CropSource } from "./CropDialog.svelte";
  import MediaThumb from "./MediaThumb.svelte";
  import { api, caption, errorText, isViewable, pickFiles, imageUrl, pickSavePath, type MediaItem } from "./api";
  import { copyPhotoItem } from "./photoCopy.svelte";
  import { tx } from "./texts";

  let {
    person,
    portrait,
    disabled = false,
    title,
    onchanged,
    onerror,
    children,
  }: {
    person: number;
    portrait: number | null;
    /** Uzamčená osoba: portrét nejde měnit. */
    disabled?: boolean;
    title?: string;
    onchanged: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
    children: Snippet;
  } = $props();

  let menu = $state<{ x: number; y: number } | null>(null);
  let choosing = $state<MediaItem[] | null>(null);
  let cropping = $state<{ source: CropSource; whole: boolean } | null>(null);

  async function apply(change: PortraitChange) {
    try {
      onchanged(await api.setPortrait(person, change));
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function pick() {
    const [path] = await pickFiles(true, false);
    if (path) cropping = { source: { path }, whole: true };
  }

  async function chooseFromTree() {
    try {
      const own = await api.ofPerson(person);
      const all = await api.all();
      const ownIds = new Set(own.map((m) => m.id));
      // nejdřív fotky osoby, pak ostatní obrázky v rodokmenu
      choosing = [...own, ...all.filter((m) => !ownIds.has(m.id))].filter(isViewable);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function saveToDisk() {
    if (portrait === null) return;
    const id = portrait;
    const path = await pickSavePath(tx().portraitFile, "jpg");
    if (path) await api.save(id, path).catch((e) => onerror(errorText(e)));
  }

  function items(): MenuItem[] {
    const list: MenuItem[] = [
      { label: portrait === null ? tx().pickImage : tx().change, action: pick, disabled },
      { label: tx().fromTreePhotos, action: chooseFromTree, disabled },
    ];
    if (portrait !== null) {
      const id = portrait;
      list.push({ label: tx().cropAgain, action: () => (cropping = { source: { media: id, title: "" }, whole: false }), disabled });
      list.push({ label: tx().remove, action: () => apply("remove"), disabled });
      list.push({ label: tx().saveToDisk, action: saveToDisk, separator: true });
      list.push(copyPhotoItem(imageUrl(id)));
    }
    return list;
  }

  function open(e: MouseEvent) {
    e.preventDefault();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: r.left, y: r.bottom + 4 };
  }
</script>

<button class="portrait-button" {title} aria-label={title ?? tx().portrait} aria-haspopup="menu" aria-expanded={menu !== null} onclick={open} oncontextmenu={open}>
  {@render children()}
  {#if !disabled}
    <span class="overlay" aria-hidden="true">
      <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
        <path d="M4 8h3.2l1.6-2.5h6.4L16.8 8H20a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1z" />
        <circle cx="12" cy="13" r="3.4" />
      </svg>
      <span>{portrait === null ? tx().overlayAdd : tx().overlayChange}</span>
    </span>
  {/if}
</button>
{#if menu}<ContextMenu {...menu} items={items()} onclose={() => (menu = null)} />{/if}

{#if choosing}
  <Modal title={tx().choosePortrait} onclose={() => (choosing = null)}>
    {#if !choosing.length}
      <p class="muted">{tx().noImages}</p>
    {:else}
      <div class="grid">
        {#each choosing as m (m.id)}
          <button
            class="tile"
            title={caption(m)}
            onclick={() => {
              choosing = null;
              cropping = { source: { media: m.id, title: m.title }, whole: true };
            }}><MediaThumb item={m} /></button
          >
        {/each}
      </div>
    {/if}
    {#snippet footer()}
      <button onclick={() => (choosing = null)}>{t().common.close}</button>
    {/snippet}
  </Modal>
{/if}

{#if cropping}
  <CropDialog
    {person}
    source={cropping.source}
    whole={cropping.whole}
    onpick={(change) => {
      cropping = null;
      if (typeof change === "object" && "media" in change && change.media === portrait) return;
      apply(change);
    }}
    onclose={() => (cropping = null)}
  />
{/if}

<style>
  .portrait-button {
    all: unset; box-sizing: border-box; width: 100%; height: 100%; display: grid; place-items: center; cursor: pointer;
  }
  /* že jde portrét změnit, se ukáže při najetí myší, výběru klávesnicí a otevřené nabídce */
  .overlay {
    position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center;
    gap: 0.3rem; padding: 0.3rem; text-align: center; font-size: 0.8rem; font-weight: 600; line-height: 1.15;
    color: #fff; background: rgb(0 0 0 / 0.62); opacity: 0; transition: opacity 0.12s; pointer-events: none;
  }
  .portrait-button:hover .overlay, .portrait-button:focus-visible .overlay, .portrait-button[aria-expanded="true"] .overlay { opacity: 1; }
  .portrait-button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(5rem, 1fr)); gap: 0.5rem; max-height: 60vh; overflow-y: auto; min-width: 22rem; }
  .tile { padding: 0; aspect-ratio: 4 / 5; overflow: hidden; }
  .muted { color: var(--muted); }
</style>
