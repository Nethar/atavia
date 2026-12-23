<script lang="ts" module>
  export interface MapViewState {
    zoom: number;
    cx: number;
    cy: number;
  }
</script>

<script lang="ts">
  import { untrack } from "svelte";
  // Posuvná a přibližovatelná mapa: podklad OpenStreetMap (jen když je zapnutý),
  // body míst a čáry stěhování. Bez podkladu jen síť poledníků a rovnoběžek.
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { tx } from "./texts";
  import type { MapPoint } from "./types";
  import { MAX_ZOOM, MIN_ZOOM, TILE, center, fitZoom, project, unproject } from "./mercator";

  let {
    points,
    paths,
    selected = null,
    online,
    fitKey,
    onselect,
    view = null,
    onview,
  }: {
    points: MapPoint[];
    /** Čáry stěhování: posloupnosti id míst. */
    paths: { person: number; places: number[]; highlight?: boolean }[];
    selected?: number | null;
    online: boolean;
    /** Při změně se mapa znovu vycentruje na všechny body. */
    fitKey: unknown;
    onselect: (id: number | null) => void;
    /** Výřez mapy z minula: použije se místo vycentrování na všechny body. */
    view?: MapViewState | null;
    /** Hlásí změny výřezu (posun, zoom), aby si ho okno mohlo zapamatovat. */
    onview?: (v: MapViewState) => void;
  } = $props();
  let restore = untrack(() => view);

  let w = $state(800);
  let h = $state(500);
  let zoom = $state(7);
  /** Střed okna v pixelech světa na úrovni zoom. */
  let cx = $state(0);
  let cy = $state(0);

  function fit() {
    const ll = points.map((p) => [p.lat, p.lon] as [number, number]);
    zoom = fitZoom(ll, w, h);
    const [lat, lon] = center(ll);
    [cx, cy] = project(lat, lon, zoom);
  }

  // Vycentrovat jen při změně bodů, fitKey nebo velikosti okna. fit() čte i zoom,
  // který samo nastavuje; bez untrack by efekt závisel na zoomu a každé přiblížení
  // tlačítkem nebo kolečkem by hned vrátil zpět.
  $effect(() => {
    void fitKey;
    void points;
    if (!(w > 0 && h > 0)) return;
    untrack(() => {
      if (restore && points.length) {
        ({ zoom, cx, cy } = restore);
        restore = null;
      } else if (!restore) fit();
    });
  });
  $effect(() => onview?.({ zoom, cx, cy }));

  const byId = $derived(new Map(points.map((p) => [p.id, p])));
  const px = (lat: number, lon: number): [number, number] => {
    const [x, y] = project(lat, lon, zoom);
    return [x - cx + w / 2, y - cy + h / 2];
  };

  const tiles = $derived.by(() => {
    if (!online) return [];
    const n = 2 ** zoom;
    const x0 = Math.floor((cx - w / 2) / TILE);
    const x1 = Math.floor((cx + w / 2) / TILE);
    const y0 = Math.max(0, Math.floor((cy - h / 2) / TILE));
    const y1 = Math.min(n - 1, Math.floor((cy + h / 2) / TILE));
    const out: { key: string; src: string; left: number; top: number }[] = [];
    for (let x = x0; x <= x1; x++)
      for (let y = y0; y <= y1; y++) {
        const wx = ((x % n) + n) % n;
        out.push({
          key: `${zoom}-${x}-${y}`,
          src: convertFileSrc(`${zoom}-${wx}-${y}`, "maptile"),
          left: x * TILE - cx + w / 2,
          top: y * TILE - cy + h / 2,
        });
      }
    return out;
  });

  /** Síť poledníků a rovnoběžek (bez podkladu), krok podle přiblížení. */
  const grid = $derived.by(() => {
    if (online) return [];
    const step = zoom >= 9 ? 0.25 : zoom >= 7 ? 1 : zoom >= 5 ? 5 : 10;
    const [latTop, lonLeft] = unproject(cx - w / 2, cy - h / 2, zoom);
    const [latBottom, lonRight] = unproject(cx + w / 2, cy + h / 2, zoom);
    const lines: { d: string; label: string; x: number; y: number }[] = [];
    for (let lon = Math.ceil(lonLeft / step) * step; lon <= lonRight; lon += step) {
      const [x] = px(0, lon);
      lines.push({ d: `M${x},0V${h}`, label: `${+lon.toFixed(2)}°`, x: x + 3, y: h - 4 });
    }
    for (let lat = Math.ceil(latBottom / step) * step; lat <= latTop; lat += step) {
      const [, y] = px(lat, 0);
      lines.push({ d: `M0,${y}H${w}`, label: `${+lat.toFixed(2)}°`, x: 3, y: y - 3 });
    }
    return lines;
  });

  const maxCount = $derived(Math.max(1, ...points.map((p) => p.count)));
  const radius = (n: number) => 4 + 8 * Math.sqrt(n / maxCount);

  function setZoom(z: number, ax = w / 2, ay = h / 2) {
    const nz = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, z));
    if (nz === zoom) return;
    // bod pod kurzorem zůstane na místě
    const [lat, lon] = unproject(cx - w / 2 + ax, cy - h / 2 + ay, zoom);
    const [x, y] = project(lat, lon, nz);
    zoom = nz;
    cx = x - ax + w / 2;
    cy = y - ay + h / 2;
  }

  let drag: { x: number; y: number; moved: boolean } | null = null;
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    drag = { x: e.clientX, y: e.clientY, moved: false };
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    if (!drag.moved && Math.abs(dx) + Math.abs(dy) > 2) {
      drag.moved = true;
      // Zachytit ukazatel až při tažení: zachycení hned při stisku by přesměrovalo
      // klepnutí z bodu místa na celou mapu a místo by se nevybralo.
      (e.currentTarget as Element).setPointerCapture(e.pointerId);
    }
    if (!drag.moved) return;
    cx -= dx;
    cy -= dy;
    drag.x = e.clientX;
    drag.y = e.clientY;
  }
  function up(e: PointerEvent) {
    const wasClick = drag && !drag.moved;
    drag = null;
    if (wasClick && !(e.target as Element).closest("circle.place")) onselect(null);
  }
  let wheelAcc = 0;
  function wheel(e: WheelEvent) {
    e.preventDefault();
    wheelAcc += e.deltaY;
    if (Math.abs(wheelAcc) < 40) return;
    const r = (e.currentTarget as Element).getBoundingClientRect();
    setZoom(zoom + (wheelAcc < 0 ? 1 : -1), e.clientX - r.left, e.clientY - r.top);
    wheelAcc = 0;
  }
  function key(e: KeyboardEvent) {
    const step = 80;
    if (e.key === "+" || e.key === "=") setZoom(zoom + 1);
    else if (e.key === "-") setZoom(zoom - 1);
    else if (e.key === "ArrowLeft") cx -= step;
    else if (e.key === "ArrowRight") cx += step;
    else if (e.key === "ArrowUp") cy -= step;
    else if (e.key === "ArrowDown") cy += step;
    else return;
    e.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="map"
  class:offline={!online}
  bind:clientWidth={w}
  bind:clientHeight={h}
  role="application"
  aria-label={tx().mapLabel}
  tabindex="0"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onwheel={wheel}
  onkeydown={key}
>
  {#each tiles as tile (tile.key)}
    <img class="tile" src={tile.src} alt="" draggable="false" style:left="{tile.left}px" style:top="{tile.top}px" />
  {/each}
  <svg width={w} height={h}>
    <defs>
      <marker id="map-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
        <path d="M0,0L10,5L0,10z" fill="context-stroke" />
      </marker>
    </defs>
    {#each grid as g}
      <path class="grid" d={g.d} />
      <text class="grid-label" x={g.x} y={g.y}>{g.label}</text>
    {/each}
    {#each paths as path}
      {@const pts = path.places.map((id) => byId.get(id)).filter((p) => p !== undefined)}
      {#each pts.slice(1) as p, i}
        {@const a = px(pts[i].lat, pts[i].lon)}
        {@const c = px(p.lat, p.lon)}
        {@const len = Math.hypot(c[0] - a[0], c[1] - a[1]) || 1}
        {@const cut = Math.min(radius(p.count) + 2, len / 2)}
        {@const b = [c[0] - ((c[0] - a[0]) * cut) / len, c[1] - ((c[1] - a[1]) * cut) / len]}
        <line
          class="path"
          class:highlight={path.highlight}
          x1={a[0]}
          y1={a[1]}
          x2={b[0]}
          y2={b[1]}
          marker-end="url(#map-arrow)"
        />
      {/each}
    {/each}
    {#each points as p (p.id)}
      {@const [x, y] = px(p.lat, p.lon)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <circle
        class="place"
        class:selected={p.id === selected}
        class:inherited={p.inherited}
        cx={x}
        cy={y}
        r={radius(p.count)}
        role="button"
        tabindex="-1"
        aria-label={p.name}
        onclick={(e) => {
          e.stopPropagation();
          onselect(p.id);
        }}
      >
        <title>{p.name} ({p.count})</title>
      </circle>
      {#if zoom >= 9 || p.id === selected}
        <text class="label" x={x + radius(p.count) + 3} y={y + 4}>{p.name}</text>
      {/if}
    {/each}
  </svg>
  <div class="zoom">
    <button title={tx().zoomIn} onclick={() => setZoom(zoom + 1)} onpointerdown={(e) => e.stopPropagation()}>+</button>
    <button title={tx().zoomOut} onclick={() => setZoom(zoom - 1)} onpointerdown={(e) => e.stopPropagation()}>−</button>
    <button title={tx().fit} onclick={fit} onpointerdown={(e) => e.stopPropagation()}>⤢</button>
  </div>
  {#if online}
    <div class="attribution">© {tx().osmShort}</div>
  {/if}
</div>

<style>
  .map {
    position: relative; overflow: hidden; width: 100%; height: 100%; min-height: 20rem;
    background: #e8eef2; cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; outline: none;
    border: 1px solid var(--border); border-radius: 0.4rem;
  }
  .map:focus-visible { box-shadow: 0 0 0 2px var(--accent, #4a7); }
  .map.offline { background: #f3f1ea; }
  .tile { position: absolute; width: 256px; height: 256px; pointer-events: none; }
  svg { position: absolute; inset: 0; }
  .grid { stroke: rgb(0 0 0 / 0.12); stroke-width: 1; }
  .grid-label { font-size: 10px; fill: rgb(0 0 0 / 0.45); }
  .path { stroke: rgb(180 60 40 / 0.55); stroke-width: 1.5; }
  .path.highlight { stroke: rgb(200 40 20 / 0.95); stroke-width: 3; }
  .place { fill: rgb(30 90 160 / 0.75); stroke: white; stroke-width: 1.5; cursor: pointer; }
  .place.inherited { fill: rgb(30 90 160 / 0.45); stroke-dasharray: 2 2; }
  .place.selected { fill: rgb(220 90 20 / 0.9); }
  .label { font-size: 12px; fill: #222; paint-order: stroke; stroke: white; stroke-width: 3px; pointer-events: none; }
  .zoom { position: absolute; top: 0.5rem; right: 0.5rem; display: flex; flex-direction: column; gap: 0.2rem; }
  .zoom button { width: 2rem; height: 2rem; padding: 0; font-size: 1.1rem; }
  .attribution {
    position: absolute; right: 0; bottom: 0; padding: 0.1rem 0.4rem; font-size: 0.7rem;
    background: rgb(255 255 255 / 0.8); color: #333;
  }
</style>
