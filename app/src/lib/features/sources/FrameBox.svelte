<script lang="ts">
  // Fotka zápisu s červeným rámečkem: tažením myši se označí důležitá část, za rohy se
  // zvětší nebo zmenší, za vnitřek posune. Klepnutí mimo rámeček fotku zvětší přes celé okno.
  import { imageUrl } from "../media/api";
  import { UNIT, between, byKey, drag, type Grip, type Rect } from "./frames";
  import { tx } from "./texts";

  let {
    media,
    frame,
    locked = false,
    marking = false,
    onframe,
    onzoom,
  }: {
    media: number;
    frame: Rect | null;
    locked?: boolean;
    /** Výzva „táhněte přes zápis“: klepnutí fotku nezvětší, čeká se na tažení. */
    marking?: boolean;
    onframe: (frame: Rect) => void;
    onzoom: () => void;
  } = $props();

  let photo = $state<HTMLImageElement | null>(null);
  let start: { x: number; y: number; grip: Grip | "new"; rect: Rect | null; moved: boolean } | null = null;
  let active = $state(false);

  /** Poloha ukazatele v podílech fotky. */
  function at(e: PointerEvent) {
    const r = photo!.getBoundingClientRect();
    return { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height };
  }

  function down(e: PointerEvent, grip: Grip | "new") {
    if (e.button !== 0 || !photo) return;
    e.stopPropagation();
    start = { ...at(e), grip, rect: frame, moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    if (!start || !photo || locked) return;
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
    const click = start && !start.moved;
    start = null;
    active = false;
    if (click && !marking) onzoom();
  }

  function onkeydown(e: KeyboardEvent) {
    const next = frame && !locked ? byKey(frame, e.key, e.shiftKey) : null;
    if (!next) return;
    e.preventDefault();
    onframe(next);
  }

  function cancel() {
    start = null;
    active = false;
  }

  const pct = (v: number) => `${(v / UNIT) * 100}%`;
  const GRIPS: Grip[] = ["lt", "rt", "lb", "rb"];
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="photo" class:locked onpointerdown={(e) => down(e, "new")} onpointermove={move} onpointerup={up} onpointercancel={cancel}>
  <img bind:this={photo} src={imageUrl(media)} alt={tx().imageAlt} draggable="false" />
  {#if marking && !active}<span class="call"><b>{tx().frameHint}</b></span>{/if}
  {#if frame}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="frame"
      class:active
      data-frame
      tabindex={locked ? -1 : 0}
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
      {#if !locked}
        {#each GRIPS as g (g)}
          <span class="grip {g}" onpointerdown={(e) => down(e, g)} onpointermove={(e) => (e.stopPropagation(), move(e))} onpointerup={(e) => (e.stopPropagation(), start && (start.moved = true), up())} onpointercancel={cancel}></span>
        {/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  /* bez -webkit- by WebKit při tažení fotku označil jako text (na Macu i text rozpoznaný v ní) */
  .photo { position: relative; overflow: hidden; width: fit-content; max-width: 100%; margin: 0 auto; cursor: crosshair; touch-action: none; user-select: none; -webkit-user-select: none; border-radius: 0.35rem; background: var(--panel-2); }
  .photo.locked { cursor: zoom-in; }
  .photo > img { display: block; max-width: 100%; max-height: min(52vh, 40rem); min-height: 3rem; }
  /* co je mimo rámeček, ztmavne */
  .frame { position: absolute; box-sizing: border-box; border: 3px solid #ff3b30; border-radius: 2px; box-shadow: 0 0 0 200rem rgb(0 0 0 / 0.42); cursor: move; }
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
