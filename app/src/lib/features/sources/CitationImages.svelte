<script lang="ts">
  import { isMac, withKeys } from "$lib/keys";
  // Obrázky u citace (výřezy z matriky, zápis přes víc stránek). V editoru je pod citací
  // rámeček „Sem vlož výřez z matriky“: klik a ⌘V / Ctrl+V, přetažení souboru nebo výběr
  // souboru. Každé vložení přidá další obrázek; křížkem se obrázek od citace odebere
  // (nepoužitý snímek vložený tady jádro samo smaže, fotka odjinud v rodokmenu zůstane). Kliknutím na náhled se otevře prohlížeč, šipkami
  // se přepíná mezi stránkami. Obrázek, který už v rodokmenu je, se podruhé neuloží; hláška o tom
  // zůstane pod rámečkem, dokud se formulář nezavře nebo se obrázek neodebere.
  import { hoverPreview } from "$lib/features/media/hoverPreview";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount } from "svelte";
  import type { Edited } from "$lib/types";
  import { errorText } from "$lib/util";
  import ImageViewer from "../media/ImageViewer.svelte";
  import { imageUrl, pickFiles, sameKind, sameWhere } from "../media/api";
  import { tx as mediaTx } from "../media/texts";
  import { type AddedImage, addImageFile, clipboardImages } from "./state.svelte";
  import { tx } from "./texts";

  let {
    images = $bindable(),
    editable = false,
    name = "",
    onfile,
    onerror,
  }: {
    images: number[] | undefined;
    /** Rámeček pro vkládání a křížky (formulář); jinak jen náhledy (karta osoby). */
    editable?: boolean;
    /** Název nového obrázku (pramen a strana). */
    name?: string;
    /** Zavolá se před vložením souboru: pramen a strana se můžou doplnit z jeho názvu. */
    onfile?: (path: string) => Promise<void>;
    onerror: (message: string) => void;
  } = $props();

  const keys = isMac ? ["⌘", "V"] : ["Ctrl", "V"];

  let zone = $state<HTMLDivElement | null>(null);
  let focused = $state(false);
  let dropping = $state(false);
  let busy = $state(false);
  let viewing = $state<number | null>(null);
  let message = $state("");

  /** Hlášky o obrázcích, které už v rodokmenu byly, podle čísla obrázku. */
  let notes = $state<Record<number, string>>({});

  /** Hláška o vloženém obrázku; `here` = tento zápis už ho měl. Volá ji i editor citací,
   *  když zápis se snímky zakládá sám („Snímek z archivu…“). */
  export function noteSame({ id, same }: AddedImage, here: boolean) {
    if (here) notes[id] = mediaTx().sameHere(same ? sameKind(same) : "photo");
    else if (same) notes[id] = mediaTx().sameUsed(sameKind(same), sameWhere(same));
    else delete notes[id];
  }

  function added(image: AddedImage) {
    // tentýž soubor vložený podruhé (i do ještě neuloženého zápisu) má stejné číslo
    const here = !!images?.includes(image.id);
    if (!here) images = [...(images ?? []), image.id];
    noteSame(image, here);
    message = "";
  }

  async function upload(file: Blob) {
    busy = true;
    try {
      const type = (file.type.split("/")[1] ?? "png").replace("jpeg", "jpg");
      const bytes = new Uint8Array(await file.arrayBuffer());
      const edited = await invoke<Edited<AddedImage>>("source_add_image", bytes, {
        headers: { "file-type": type, title: encodeURIComponent(name) },
      });
      added(edited.value);
    } catch (e) {
      onerror(errorText(e));
    } finally {
      busy = false;
    }
  }

  async function addFile(path: string) {
    busy = true;
    try {
      await onfile?.(path);
      added(await addImageFile(path, name));
    } catch (e) {
      onerror(errorText(e));
    } finally {
      busy = false;
    }
  }

  /** Vloží obrázky ze schránky (i z jiného políčka citace, třeba ze Strany). */
  export async function pasteFiles(files: File[]) {
    for (const f of files) await upload(f);
  }

  async function onpaste(e: ClipboardEvent) {
    const files = clipboardImages(e);
    e.preventDefault();
    if (!files.length) {
      message = withKeys(tx().pasteNoImage);
      return;
    }
    for (const f of files) await upload(f);
  }

  async function pick() {
    const paths = await pickFiles(true).catch(() => [] as string[]);
    for (const p of paths) await addFile(p);
  }

  /** Je bod (v bodech okna) nad tímto rámečkem? */
  function over(x: number, y: number): boolean {
    if (!zone) return false;
    const r = zone.getBoundingClientRect();
    return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
  }

  onMount(() => {
    if (!editable) return;
    // Soubory přetažené na rámeček (Tauri přetahování souborů zachytává sám).
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent(async (e) => {
        const p = e.payload;
        if (p.type === "leave") {
          dropping = false;
          return;
        }
        const ratio = window.devicePixelRatio || 1;
        const inside = over(p.position.x / ratio, p.position.y / ratio);
        if (p.type === "enter" || p.type === "over") dropping = inside;
        else if (p.type === "drop") {
          dropping = false;
          if (inside) for (const path of p.paths) await addFile(path);
        }
      })
      .then((u) => (unlisten = u))
      .catch(() => {});
    return () => unlisten?.();
  });
</script>

{#snippet kbd()}{#each keys as k, i (i)}<kbd>{k}</kbd>{#if i < keys.length - 1}&nbsp;{/if}{/each}{/snippet}

{#if editable}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    bind:this={zone}
    class="zone"
    class:focused
    class:dropping
    class:has={images?.length}
    data-drop-target="citation"
    tabindex="0"
    role="group"
    aria-label={tx().imagesTitle}
    onfocus={() => (focused = true)}
    onblur={() => (focused = false)}
    {onpaste}
  >
    {#each images ?? [] as id, i (id)}
      <span class="thumb">
        <button type="button" class="img" title={tx().imageTitle} onclick={() => (viewing = id)}>
          <img src={imageUrl(id)} alt={tx().imageAlt} use:hoverPreview={imageUrl(id)} />
          {#if (images?.length ?? 0) > 1}<span class="no">{i + 1}</span>{/if}
        </button>
        <button type="button" class="x" title={tx().imageRemove} aria-label={tx().imageRemove} onclick={() => (images = (images ?? []).filter((x) => x !== id))}>✕</button>
      </span>
    {/each}
    {#if images?.length}
      <button type="button" class="more" title={tx().addImage} onclick={pick}>+</button>
    {/if}
    <span class="txt">
      {#if busy}
        {tx().pasteBusy}
      {:else if message}
        {message}
      {:else if focused}
        <b>{tx().pasteNow} {@render kbd()}</b> {tx().pasteNowEnd}
      {:else if images?.length}
        {tx().pasteMore} {@render kbd()}. {tx().pasteMoreEnd}
      {:else}
        <span class="icon" aria-hidden="true">📋</span> <b>{tx().pasteLead}</b> {tx().pasteHow} {@render kbd()} · {tx().pasteOr} ·
        <button type="button" class="link" onclick={pick}>{tx().pickFile}</button>
      {/if}
    </span>
  </div>
  {#each images ?? [] as id, i (id)}
    {#if notes[id]}
      <p class="same" role="status">{#if (images?.length ?? 0) > 1}<b>{i + 1}</b> · {/if}{notes[id]}</p>
    {/if}
  {/each}
{:else if images?.length}
  <span class="thumbs">
    {#each images as id (id)}
      <button type="button" class="img small" title={tx().imageTitle} onclick={() => (viewing = id)}>
        <img src={imageUrl(id)} alt={tx().imageAlt} use:hoverPreview={imageUrl(id)} />
      </button>
    {/each}
  </span>
{/if}

{#if viewing !== null}
  <ImageViewer id={viewing} ids={images ?? []} {onerror} onclose={() => (viewing = null)} />
{/if}

<style>
  .zone {
    display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem;
    border: 2px dashed color-mix(in srgb, var(--accent) 45%, var(--border)); border-radius: 0.45rem;
    padding: 0.4rem 0.6rem; font-size: 0.85rem; color: var(--muted); cursor: text; outline: none;
  }
  .zone.focused, .zone.dropping { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, transparent); color: var(--fg); }
  .same {
    margin: 0.3rem 0 0; padding: 0.35rem 0.6rem; border-radius: 0.35rem; font-size: 0.85rem;
    border-left: 3px solid var(--accent); background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .txt { flex: 1; min-width: 12rem; }
  .icon { font-size: 1.05rem; }
  kbd { border: 1px solid var(--border); border-bottom-width: 2px; border-radius: 0.25rem; padding: 0 0.3rem; font-family: inherit; font-size: 0.8rem; background: var(--panel, transparent); }
  .thumb { position: relative; display: inline-block; }
  .img { padding: 0; border: 1px solid var(--border); border-radius: 0.3rem; overflow: hidden; background: var(--panel-2); position: relative; display: block; cursor: zoom-in; }
  .img img { height: 3.6rem; width: auto; max-width: 14rem; object-fit: contain; display: block; }
  .img.small img { height: 2.4rem; max-width: 9rem; }
  .no { position: absolute; left: 0.15rem; bottom: 0.15rem; background: #000a; color: #fff; font-size: 0.7rem; padding: 0 0.25rem; border-radius: 0.2rem; }
  .x { position: absolute; top: -0.45rem; right: -0.45rem; width: 1.1rem; height: 1.1rem; padding: 0; border-radius: 50%; font-size: 0.65rem; line-height: 1; background: var(--muted); color: var(--bg, #fff); border: none; }
  .more { width: 3.6rem; height: 3.6rem; border: 2px dashed color-mix(in srgb, var(--accent) 45%, var(--border)); border-radius: 0.4rem; background: transparent; color: var(--accent); font-size: 1.4rem; }
  .thumbs { display: flex; gap: 0.3rem; flex-wrap: wrap; margin: 0.15rem 0; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: inherit; }
</style>
