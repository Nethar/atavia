<script lang="ts">
  // Vějířový graf předků: osoba uprostřed, rodiče v prvním mezikruží, prarodiče ve druhém …
  // Klik na výseč přenese graf na osobu, dvojklik otevře kartu, pravé tlačítko nabídku.
  // Součást nezávisí na ovládání ostatních stromů: dostane osobu a vrací volby přes props,
  // takže se dá vložit do libovolného okna stromů (vlevo nástrojové lišty je místo `lead`).
  import type { Snippet } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import PrintDialog, { type PrintSource } from "$lib/PrintDialog.svelte";
  import { fanLayout, type FanChartData, type FanColors, type FanSegment, type FanSpan } from "./fanLayout";
  import { fanSvg, legendHeight } from "./fanSvg";
  import DropPanel from "$lib/tree/DropPanel.svelte";
  import ZoomCorner from "$lib/tree/ZoomCorner.svelte";
  import { treeRequest } from "$lib/tree/treeRequest.svelte";
  import { tx } from "./texts";

  let {
    root,
    version = 0,
    onselect,
    onopen,
    lead,
  }: {
    root: number;
    /** Mění se po úpravě rodokmenu, aby se graf načetl znovu. */
    version?: number;
    onselect: (id: number) => void;
    onopen: (id: number) => void;
    /** Ovládání vložené na začátek lišty (např. přepínač druhu stromu). */
    lead?: Snippet;
  } = $props();

  const GENERATIONS = [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
  // vzhled si okno pamatuje
  const saved = JSON.parse(localStorage.getItem("fanLook") ?? "{}");
  let generations = $state<number>(GENERATIONS.includes(saved.generations) ? saved.generations : 5);
  let span = $state<FanSpan>([180, 270, 360].includes(saved.span) ? saved.span : 180);
  let colors = $state<FanColors>(["line", "country", "none"].includes(saved.colors) ? saved.colors : "line");
  /** Prázdné výseče pro neznámé předky až do zvolené generace (na vpisování), výchozí vypnuto. */
  let blanks = $state(saved.blanks === true);
  $effect(() => {
    localStorage.setItem("fanLook", JSON.stringify({ generations, span, colors, blanks }));
  });

  let data = $state<FanChartData | null>(null);
  $effect(() => {
    const args = { root, generations: Number(generations) };
    void version;
    invoke<FanChartData | null>("fan_chart", args).then((d) => {
      if (root === args.root && Number(generations) === args.generations) data = d;
    });
  });

  const layout = $derived(
    data
      ? fanLayout(data, {
          span: Number(span) as FanSpan,
          colors,
          unknownCountry: tx().unknownCountry,
          paternal: tx().paternal,
          maternal: tx().maternal,
          blanks,
        })
      : null,
  );
  const rootName = $derived(data?.slots.find((s) => s.number === 1)?.person.name ?? "");
  const printTitle = $derived(rootName ? t().tree.titleWithName(tx().title, rootName) : tx().title);
  const source = $derived<PrintSource | null>(
    layout
      ? { width: layout.width, height: layout.height + legendHeight(layout), svg: (o) => fanSvg(layout!, { title: o.title }) }
      : null,
  );

  // ---- posun a zoom ----
  let svg = $state<SVGSVGElement | null>(null);
  let px = $state(0);
  let py = $state(0);
  let scale = $state(1);
  let fitKey = "";

  /** Celý graf do okna. */
  function fitAll() {
    if (!layout || !svg) return;
    const r = svg.getBoundingClientRect();
    scale = Math.min(1.5, Math.max(0.01, Math.min(r.width / (layout.width + 40), r.height / (layout.height + 40))));
    px = r.width / 2 - (layout.minX + layout.width / 2) * scale;
    py = r.height / 2 - (layout.minY + layout.height / 2) * scale;
  }

  // po změně osoby, počtu generací nebo tvaru celý graf do okna
  $effect(() => {
    if (!layout || !svg) return;
    const k = `${data?.root}|${data?.generations}|${span}`;
    if (k !== fitKey) {
      fitKey = k;
      fitAll();
    }
  });

  function zoomAt(factor: number, x: number, y: number) {
    // hluboké generace mají drobné písmo, proto velké přiblížení
    const s = Math.min(40, Math.max(0.01, scale * factor));
    const f = s / scale;
    px = x - (x - px) * f;
    py = y - (y - py) * f;
    scale = s;
  }
  function zoomCenter(factor: number) {
    const r = svg!.getBoundingClientRect();
    zoomAt(factor, r.width / 2, r.height / 2);
  }
  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const r = svg!.getBoundingClientRect();
    if (e.ctrlKey || e.metaKey) zoomAt(Math.exp(-e.deltaY * 0.01), e.clientX - r.left, e.clientY - r.top);
    else {
      px -= e.deltaX;
      py -= e.deltaY;
    }
  }

  let drag = $state<{ x: number; y: number; px: number; py: number; moved: boolean } | null>(null);
  function onDown(e: PointerEvent) {
    if (e.button !== 0) return;
    drag = { x: e.clientX, y: e.clientY, px, py, moved: false };
  }
  function onMove(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    if (!drag.moved) (e.currentTarget as Element).setPointerCapture(e.pointerId);
    drag.moved = true;
    px = drag.px + dx;
    py = drag.py + dy;
  }
  function onUp() {
    setTimeout(() => (drag = null));
  }

  function click(s: FanSegment) {
    if (drag?.moved || !s.slot) return;
    onselect(s.slot.person.id);
  }

  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  function segmentMenu(e: MouseEvent, s: FanSegment) {
    e.preventDefault();
    if (!s.slot) return;
    const id = s.slot.person.id;
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: t().tree.openCard, action: () => onopen(id) },
        { label: t().tree.treeFrom, action: () => onselect(id), disabled: s.number === 1 },
        { label: t().tree.fitWindow, action: fitAll },
      ],
    };
  }

  let printing = $state(false);
  // Tisk a export › Tisk stromu, když je zrovna zobrazený vějíř
  $effect(() => {
    if (treeRequest.print && source) {
      treeRequest.print = false;
      printing = true;
    }
  });
</script>

<div class="fan">
  <div class="toolbar">
    {@render lead?.()}
    <span class="spacer"></span>
    <DropPanel label={t().tree.look} title={tx().lookTitle}>
      <label>{tx().generations}
        <select bind:value={generations}>
          {#each GENERATIONS as g (g)}<option value={g}>{g}</option>{/each}
        </select>
      </label>
      <label>{tx().span}
        <select bind:value={span}>
          <option value={180}>{tx().span180}</option>
          <option value={270}>{tx().span270}</option>
          <option value={360}>{tx().span360}</option>
        </select>
      </label>
      <label>{tx().colors}
        <select bind:value={colors}>
          <option value="line">{tx().byLine}</option>
          <option value="country">{tx().byCountry}</option>
          <option value="none">{tx().noColor}</option>
        </select>
      </label>
      <label class="check" title={t().tree.blanksTitle}><input type="checkbox" data-option="blanks" bind:checked={blanks} /> {t().tree.blanks}</label>
    </DropPanel>
    <button onclick={() => (printing = true)} disabled={!layout}>{t().tree.printExport}</button>
  </div>
  {#if menu}<ContextMenu {...menu} onclose={() => (menu = null)} />{/if}
  {#if printing && source}
    <PrintDialog {source} defaultTitle={printTitle} onclose={() => (printing = false)} />
  {/if}

  <div class="canvas">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <svg
      bind:this={svg}
      onwheel={onWheel}
      onpointerdown={onDown}
      onpointermove={onMove}
      onpointerup={onUp}
      onpointercancel={onUp}
      class:dragging={drag?.moved}
    >
      {#if layout}
        <g transform="translate({px} {py}) scale({scale})">
          {#each layout.segments as s (s.key)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <g
              class="segment"
              class:root={s.number === 1}
              data-number={s.number}
              role="button"
              tabindex="-1"
              onclick={() => click(s)}
              ondblclick={() => s.slot && onopen(s.slot.person.id)}
              oncontextmenu={(e) => segmentMenu(e, s)}
            >
              <path d={s.d} fill={s.fill} style:stroke-width={s.number === 1 ? undefined : s.stroke} />
              {#if s.lines.length}
                <g transform="translate({s.x} {s.y}) rotate({s.angle})">
                  {#each s.lines as l, i (i)}
                    <text y={l.y} font-size={l.size} class:bold={l.bold}>{l.text}</text>
                  {/each}
                </g>
              {/if}
              {#if s.slot}<title>{s.slot.person.name}</title>{/if}
            </g>
          {/each}
        </g>
      {/if}
    </svg>
    {#if layout?.legend.length}
      <div class="legend">
        {#each layout.legend as item (item.label)}
          <span><i style:background={item.color}></i>{item.label}</span>
        {/each}
      </div>
    {/if}
    {#if data && data.slots.length === 1 && !blanks}
      <p class="empty-note">{tx().empty}</p>
    {/if}
    <ZoomCorner {scale} onzoom={zoomCenter} onreset={() => zoomCenter(1 / scale)} onfit={fitAll} help={tx().hint} tip="fan" />
  </div>
</div>

<style>
  .fan { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .toolbar { display: flex; align-items: center; gap: 0.6rem; padding: 0.5rem 0.75rem; border-bottom: 1px solid var(--border); background: var(--panel); flex-wrap: wrap; }
  label { display: flex; align-items: center; justify-content: space-between; gap: 0.6rem; font-size: 0.85rem; color: var(--muted); }
  label.check { justify-content: flex-start; gap: 0.4rem; }
  label.check input { width: auto; }
  .spacer { flex: 1; }
  label select { width: 11rem; }
  .canvas { position: relative; flex: 1; min-height: 0; display: flex; }
  svg { flex: 1; width: 100%; min-height: 0; cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; background: var(--canvas) radial-gradient(var(--canvas-dots) 1px, transparent 1px) 0 0 / 22px 22px; }
  svg.dragging { cursor: grabbing; }
  .segment { cursor: pointer; }
  .segment path { stroke: #ffffff; stroke-width: 1.5; }
  .segment:hover path { filter: brightness(0.93); }
  .segment.root path { stroke: #c9a227; stroke-width: 2; }
  text { text-anchor: middle; fill: #3f444b; }
  text.bold { font-weight: 600; fill: #1d2025; }
  .legend { position: absolute; left: 0.75rem; bottom: 0.6rem; display: flex; flex-wrap: wrap; gap: 0.3rem 0.9rem; max-width: 60%; padding: 0.35rem 0.6rem; font-size: 0.8rem; background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); }
  .legend span { display: inline-flex; align-items: center; gap: 0.35rem; }
  .legend i { width: 0.8rem; height: 0.8rem; border-radius: 3px; border: 1px solid var(--border-strong); }
  .empty-note { position: absolute; top: 0.75rem; left: 50%; transform: translateX(-50%); margin: 0; padding: 0.3rem 0.7rem; font-size: 0.85rem; color: var(--muted); background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); }
</style>
