<script lang="ts">
  // Fotka zápisu s červeným rámečkem. Kurzor vždy říká, co se stane: nad rámečkem se tažením
  // posune, za okraj nebo roh se změní velikost, všude jinde klepnutí fotku zvětší. Při
  // označování (`drawing`) se tažením kdekoli nakreslí nový rámeček; dosavadní zmizí, až je
  // nový hotový, a označování tím samo skončí. Přes fotku se nic nepíše ani se nezatmívá,
  // aby byl zápis při označování vidět.
  import { imageUrl } from "../media/api";
  import { UNIT, between, byKey, drag, type Grip, type Rect } from "./frames";
  import { tx } from "./texts";

  let {
    media,
    frame,
    drawing = false,
    locked = false,
    onframe,
    ondone,
    onzoom,
  }: {
    media: number;
    frame: Rect | null;
    drawing?: boolean;
    /** Jen ke čtení: rámeček nejde měnit. */
    locked?: boolean;
    onframe: (frame: Rect) => void;
    /** Nový rámeček je nakreslený. */
    ondone: () => void;
    onzoom: () => void;
  } = $props();

  let photo = $state<HTMLImageElement | null>(null);
  let start: { x: number; y: number; grip: Grip | "new"; rect: Rect | null; moved: boolean } | null = null;
  let active = $state(false);
  /** Právě kreslený rámeček. */
  let draft = $state<Rect | null>(null);
  /** Prohlížeč po puštění myši pošle ještě klepnutí; to po tažení fotku nezvětší. */
  let justDragged = false;

  /** Poloha ukazatele v podílech fotky. */
  function at(e: PointerEvent) {
    const r = photo!.getBoundingClientRect();
    return { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height };
  }

  function down(e: PointerEvent, grip: Grip | "new") {
    if (drawing !== (grip === "new") || locked || e.button !== 0 || !photo) return;
    e.stopPropagation();
    start = { ...at(e), grip, rect: frame, moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    if (!start || !photo) return;
    const p = at(e);
    const r = photo.getBoundingClientRect();
    // nepatrný pohyb při klepnutí ještě není tažení
    if (!start.moved && Math.hypot((p.x - start.x) * r.width, (p.y - start.y) * r.height) < 5) return;
    start.moved = true;
    active = true;
    if (start.grip === "new") draft = between(start, p);
    else if (start.rect) onframe(drag(start.rect, start.grip, p.x - start.x, p.y - start.y));
  }

  function up() {
    const drawn = start?.grip === "new" && start.moved && drawing ? draft : null;
    if (start?.moved) {
      justDragged = true;
      setTimeout(() => (justDragged = false));
    }
    cancel();
    if (!drawn) return;
    onframe(drawn);
    ondone();
  }

  function onkeydown(e: KeyboardEvent) {
    const next = frame && byKey(frame, e.key, e.shiftKey);
    if (!next) return;
    e.preventDefault();
    onframe(next);
  }

  function cancel() {
    start = null;
    draft = null;
    active = false;
  }

  const pct = (v: number) => `${(v / UNIT) * 100}%`;
  const GRIPS: Grip[] = ["l", "r", "t", "b", "lt", "rt", "lb", "rb"];
  const live = $derived(!locked && !drawing);
</script>

<!-- klávesnicí se fotka zvětší tlačítkem Zvětšit -->
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div class="photo" class:drawing onclick={() => !drawing && !justDragged && onzoom()} onpointerdown={(e) => down(e, "new")} onpointermove={move} onpointerup={up} onpointercancel={cancel} oncontextmenu={cancel}>
  <img bind:this={photo} src={imageUrl(media)} alt={tx().imageAlt} draggable="false" />
  {#if frame}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="frame"
      class:live
      class:active
      data-frame
      tabindex={live ? 0 : -1}
      role="group"
      aria-label={tx().frameName}
      onkeydown={live ? onkeydown : undefined}
      style:left={pct(frame.left)}
      style:top={pct(frame.top)}
      style:width={pct(frame.width)}
      style:height={pct(frame.height)}
      onclick={(e) => e.stopPropagation()}
      onpointerdown={(e) => down(e, "move")}
    >
      {#if live}
        {#each GRIPS as g (g)}<span class="grip {g}" class:corner={g.length === 2} onpointerdown={(e) => down(e, g)}></span>{/each}
      {/if}
    </div>
  {/if}
  {#if drawing && draft}
    <div class="frame" style:left={pct(draft.left)} style:top={pct(draft.top)} style:width={pct(draft.width)} style:height={pct(draft.height)}></div>
  {/if}
</div>

<style>
  /* bez -webkit- by WebKit při tažení fotku označil jako text (na Macu i text rozpoznaný v ní) */
  .photo { position: relative; overflow: hidden; width: fit-content; max-width: 100%; margin: 0 auto; cursor: zoom-in; touch-action: none; user-select: none; -webkit-user-select: none; border-radius: 0.35rem; background: var(--panel-2); }
  .photo.drawing { cursor: crosshair; }
  .photo > img { display: block; max-width: 100%; max-height: min(52vh, 40rem); min-height: 3rem; }
  /* co je mimo rámeček, ztmavne; při označování a tažení je ale celá fotka jasná */
  .frame { position: absolute; box-sizing: border-box; border: 3px solid #ff3b30; border-radius: 2px; box-shadow: 0 0 0 200rem rgb(0 0 0 / 0.42); pointer-events: none; }
  .frame.live { cursor: move; pointer-events: auto; }
  .frame.active, .drawing .frame { box-shadow: none; }
  /* dosavadní rámeček, než je nový hotový */
  .drawing .frame[data-frame] { border: 2px dashed #ff3b30; opacity: 0.7; }
  .frame:focus { outline: none; }
  .frame:focus-visible { outline: 3px solid var(--accent); outline-offset: 2px; }
  /* úchyty leží hlavně vně, aby i v nízkém rámečku zbylo místo na posun */
  .grip { position: absolute; }
  .l, .r { top: 0; bottom: 0; width: 0.9rem; cursor: ew-resize; }
  .t, .b { left: 0; right: 0; height: 0.9rem; cursor: ns-resize; }
  .l { left: -0.75rem; }
  .r { right: -0.75rem; }
  .t { top: -0.75rem; }
  .b { bottom: -0.75rem; }
  .corner { width: 1.5rem; height: 1.5rem; }
  .corner::after { content: ""; position: absolute; inset: 0.4rem; border-radius: 50%; background: #ff3b30; border: 2px solid #fff; box-sizing: border-box; }
  .lt { left: -0.8rem; top: -0.8rem; cursor: nwse-resize; }
  .rb { right: -0.8rem; bottom: -0.8rem; cursor: nwse-resize; }
  .rt { right: -0.8rem; top: -0.8rem; cursor: nesw-resize; }
  .lb { left: -0.8rem; bottom: -0.8rem; cursor: nesw-resize; }
</style>
