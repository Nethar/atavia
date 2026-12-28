<script lang="ts">
  // Zápisy z pramenů u události nebo osoby ve formuláři: každý na jednom řádku a „+ Pramen“.
  // Fotka vložená ⌘V / Ctrl+V nebo přetažená k události otevře okno nového zápisu rovnou s ní.
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount } from "svelte";
  import { eventLabel } from "$lib/labels";
  import { isMac } from "$lib/keys";
  import type { Citation } from "$lib/types";
  import { isImagePath } from "../media/api";
  import { droppedOriginals } from "../media/photosDrop";
  import { tx as mediaTx } from "../media/texts";
  import RecordRow from "./RecordRow.svelte";
  import { recordHost } from "./recordHost.svelte";
  import { clipboardImages } from "./state.svelte";
  import { tx } from "./texts";

  let {
    citations = $bindable(),
    event,
  }: {
    citations: Citation[] | null | undefined;
    /** Pořadí události ve formuláři; null = osoba obecně. */
    event: number | null;
  } = $props();

  const host = recordHost();
  let root = $state<HTMLDivElement | null>(null);
  let waiting = $state(false);
  let dropping = $state(false);
  /** Čeká se na originály z aplikace Fotky. */
  let fetching = $state(false);

  /** Celá událost (nebo jen tyto řádky u osoby obecně): sem jde fotku vložit i přetáhnout. */
  const zone = () => (event === null ? root : (root?.closest<HTMLElement>("[data-record-zone]") ?? root));

  function also(c: Citation): string {
    const own = host?.also(event, c) ?? [];
    const rest = Math.max(0, (c.shared ?? 0) - own.length);
    const names = own.map((k) => (k === null ? tx().generalFact : (eventLabel(k) || k).toLocaleLowerCase()));
    return [names.length ? tx().sameRecord(names.join(", ")) : "", rest ? tx().elsewhere(rest) : ""].filter(Boolean).join(" · ");
  }

  async function drop(paths: string[]) {
    const files = await droppedOriginals(paths, (on) => (fetching = on));
    const images = files.paths.filter(isImagePath);
    if (images.length && root && !host?.request) host?.open(event, null, [], images);
  }

  function onpaste(e: ClipboardEvent) {
    if (e.defaultPrevented || !host || host.request) return;
    const files = clipboardImages(e);
    if (!files.length || e.clipboardData?.getData("text/plain")) return;
    e.preventDefault();
    host.open(event, null, files);
  }

  onMount(() => {
    const at = zone();
    at?.addEventListener("paste", onpaste);
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "leave" || !host || host.request) {
          dropping = false;
          return;
        }
        const ratio = window.devicePixelRatio || 1;
        // prvek pod myší: otevřené okno nad formulářem událost zakryje
        const under = document.elementFromPoint(p.position.x / ratio, p.position.y / ratio);
        const inside = !!under && !!zone()?.contains(under) && !root?.closest("fieldset:disabled");
        dropping = inside && p.type !== "drop";
        if (!inside || p.type !== "drop") return;
        const paths = p.paths.filter(isImagePath);
        if (paths.length && !fetching) drop(paths);
      })
      .then((u) => (unlisten = u))
      .catch(() => {});
    return () => {
      at?.removeEventListener("paste", onpaste);
      unlisten?.();
    };
  });
</script>

<div class="records" class:dropping bind:this={root} data-drop-target="citation-file">
  {#each citations ?? [] as c, i (i)}
    <RecordRow record={c} also={also(c)} onopen={() => host?.open(event, i)} onremove={() => (citations = (citations ?? []).filter((_, k) => k !== i))} />
  {/each}
  <span class="adds">
    <button type="button" class="link" title={tx().addRecordTitle} onclick={() => host?.open(event)}>{tx().addCitation}</button>
    {#if fetching}<span class="fetching" role="status">{mediaTx().fetchingPhotos}</span>{/if}
    <!-- klepnutí na nápovědu připraví vložení: kurzor pak není v žádném políčku. Tabulátor ji přeskočí,
         vložit jde i z kteréhokoli políčka události nebo z „+ Pramen“ -->
    <span class="paste" class:waiting tabindex="-1" role="note" onfocus={() => (waiting = true)} onblur={() => (waiting = false)}>
      {waiting ? tx().pasteNowHint : dropping ? tx().dropHint : tx().pasteHint} <kbd>{isMac ? "⌘ V" : "Ctrl V"}</kbd>
    </span>
  </span>
</div>

<style>
  .records { display: flex; flex-direction: column; gap: 0.35rem; border-radius: 0.4rem; }
  .fetching { font-size: 0.85rem; color: var(--accent); }
  .records.dropping { outline: 2px dashed var(--accent); outline-offset: 0.25rem; }
  .adds { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0.2rem 0.6rem; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; }
  .paste { font-size: 0.8rem; color: var(--muted); cursor: text; outline: none; border-radius: 0.3rem; padding: 0.05rem 0.3rem; }
  .paste.waiting { color: var(--ink); background: color-mix(in srgb, var(--accent) 14%, transparent); }
  kbd { border: 1px solid var(--border); border-radius: 0.25rem; padding: 0 0.25rem; font-family: inherit; font-size: 0.75rem; }
</style>
