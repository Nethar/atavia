<script lang="ts">
  // Portrét v záhlaví karty osoby: kliknutím na portrét (nebo iniciály) se otevře malá
  // nabídka Změnit / Z fotek v rodokmenu / Odebrat / Uložit na disk. Změna se uloží hned
  // jako samostatný krok, který jde vrátit tlačítkem Zpět.
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import Modal from "$lib/Modal.svelte";
  import type { Edited, PortraitChange } from "$lib/types";
  import MediaThumb from "./MediaThumb.svelte";
  import { api, caption, errorText, isViewable, pickFiles, pickSavePath, prefs, type MediaItem } from "./api";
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

  async function apply(change: PortraitChange) {
    try {
      onchanged(await api.setPortrait(person, change));
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function pick() {
    const [path] = await pickFiles(true, false);
    if (path) await apply({ file: { path, link: prefs().link } });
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
      list.push({ label: tx().remove, action: () => apply("remove"), disabled });
      list.push({ label: tx().saveToDisk, action: saveToDisk, separator: true });
    }
    return list;
  }

  function open(e: MouseEvent) {
    e.preventDefault();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: r.left, y: r.bottom + 4 };
  }
</script>

<button class="portrait-button" {title} aria-label={title ?? tx().portrait} aria-haspopup="menu" onclick={open} oncontextmenu={open}>
  {@render children()}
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
              const id = m.id;
              choosing = null;
              if (id !== portrait) apply({ media: id });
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

<style>
  .portrait-button {
    all: unset; box-sizing: border-box; width: 100%; height: 100%; display: grid; place-items: center; cursor: pointer;
  }
  .portrait-button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(5rem, 1fr)); gap: 0.5rem; max-height: 60vh; overflow-y: auto; min-width: 22rem; }
  .tile { padding: 0; aspect-ratio: 4 / 5; overflow: hidden; }
  .muted { color: var(--muted); }
</style>
