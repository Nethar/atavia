<script lang="ts">
  // Fotka zápisu s červeným rámečkem má dva režimy, aby kurzor vždy říkal, co se stane.
  // Běžně klepnutí kamkoli (i do rámečku) fotku zvětší. Při úpravě rámečku (`editing`) se
  // fotka nezvětšuje: tažení nakreslí nový rámeček, za rohy se zvětší nebo zmenší a za
  // vnitřek posune. Po nakreslení nového rámečku úprava sama skončí.
  import { imageUrl } from "../media/api";
  import { UNIT, between, byKey, drag, type Grip, type Rect } from "./frames";
  import { tx } from "./texts";

  let {
    media,
    frame,
    editing = false,
    onframe,
    ondone,
    onzoom,
  }: {
    media: number;
    frame: Rect | null;
    editing?: boolean;
    onframe: (frame: Rect) => void;
    /** Úprava rámečku skončila (nakreslený nový, Enter). */
    ondone: () => void;
    onzoom: () => void;
  } = $props();

  let photo = $state<HTMLImageElement | null>(null);
  let start: { x: number; y: number; grip: Grip | "new"; rect: Rect | null; moved: boolean } | null = null;
  let active = $state(false);
  /** Prohlížeč po puštění myši pošle ještě klepnutí; to po nakreslení fotku nezvětší. */
  let justDrawn = false;

  /** Poloha ukazatele v podílech fotky. */
  function at(e: PointerEvent) {
    const r = photo!.getBoundingClientRect();
    return { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height };
  }

  function down(e: PointerEvent, grip: Grip | "new") {
    if (!editing || e.button !== 0 || !photo) return;
    e.stopPropagation();
    start = { ...at(e), grip, rect: frame, moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    if (!start || !photo) return;
    const p = at(e);
    const r = photo.getBoundingClientRect();
    // nepatrný pohyb při klepnutí ještě není označení
    if (!start.moved && Math.hypot((p.x - start.x) * r.width, (p.y - start.y) * r.height) < 5) return;
    start.moved = true;
    active = true;
    if (start.grip === "new") onframe(between(start, p));
    else if (start.rect) onframe(drag(start.rect, start.grip, p.x - start.x, p.y - start.y));
  }

  function up() {
    const drawn = start?.grip === "new" && start.moved;
    cancel();
    if (!drawn) return;
    justDrawn = true;
    setTimeout(() => (justDrawn = false));
    ondone();
  }

  function onkeydown(e: KeyboardEvent) {
    if (!frame || !editing) return;
    const next = byKey(frame, e.key, e.shiftKey);
    if (!next && e.key !== "Enter") return;
    e.preventDefault();
    if (next) onframe(next);
    else ondone();
  }

  function cancel() {
    start = null;
    active = false;
  }

  const pct = (v: number) => `${(v / UNIT) * 100}%`;
  const GRIPS: Grip[] = ["lt", "rt", "lb", "rb"];
</script>

<!-- klávesnicí se fotka zvětší tlačítkem Zvětšit -->
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div class="photo" class:editing onclick={() => !editing && !justDrawn && onzoom()} onpointerdown={(e) => down(e, "new")} onpointermove={move} onpointerup={up} onpointercancel={cancel}>
  <img bind:this={photo} src={imageUrl(media)} alt={tx().imageAlt} draggable="false" />
  {#if editing && !frame}<span class="call"><b>{tx().frameHint}</b></span>{/if}
  {#if frame}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="frame"
      class:active
      data-frame
      tabindex={editing ? 0 : -1}
      role="group"
      aria-label={tx().frameName}
      {onkeydown}
      style:left={pct(frame.left)}
      style:top={pct(frame.top)}
      style:width={pct(frame.width)}
      style:height={pct(frame.height)}
      onpointerdown={(e) => down(e, "move")}
      onpointermove={move}
      onpointerup={(e) => (e.stopPropagation(), up())}
      onpointercancel={cancel}
    >
      {#if editing}
        {#each GRIPS as g (g)}
          <span class="grip {g}" onpointerdown={(e) => down(e, g)} onpointermove={(e) => (e.stopPropagation(), move(e))} onpointerup={(e) => (e.stopPropagation(), up())} onpointercancel={cancel}></span>
        {/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  /* bez -webkit- by WebKit při tažení fotku označil jako text (na Macu i text rozpoznaný v ní) */
  .photo { position: relative; overflow: hidden; width: fit-content; max-width: 100%; margin: 0 auto; cursor: zoom-in; touch-action: none; user-select: none; -webkit-user-select: none; border-radius: 0.35rem; background: var(--panel-2); }
  .photo.editing { cursor: crosshair; }
  .photo > img { display: block; max-width: 100%; max-height: min(52vh, 40rem); min-height: 3rem; }
  /* co je mimo rámeček, ztmavne */
  .frame { position: absolute; box-sizing: border-box; border: 3px solid #ff3b30; border-radius: 2px; box-shadow: 0 0 0 200rem rgb(0 0 0 / 0.42); pointer-events: none; }
  .editing .frame { cursor: move; pointer-events: auto; }
  .frame:focus { outline: none; }
  .frame:focus-visible { outline: 3px solid var(--accent); outline-offset: 2px; }
  .call { position: absolute; inset: 0; display: grid; place-items: center; background: rgb(0 0 0 / 0.35); pointer-events: none; }
  .call b { padding: 0.55rem 1rem; border-radius: 0.6rem; background: rgb(0 0 0 / 0.8); color: #fff; font-weight: 600; text-align: center; }
  .grip { position: absolute; width: 1.5rem; height: 1.5rem; }
  .grip::after { content: ""; position: absolute; inset: 0.4rem; border-radius: 50%; background: #ff3b30; border: 2px solid #fff; box-sizing: border-box; }
  .lt { left: -0.8rem; top: -0.8rem; cursor: nwse-resize; }
  .rb { right: -0.8rem; bottom: -0.8rem; cursor: nwse-resize; }
  .rt { right: -0.8rem; top: -0.8rem; cursor: nesw-resize; }
  .lb { left: -0.8rem; bottom: -0.8rem; cursor: nesw-resize; }
</style>
