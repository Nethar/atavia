<script lang="ts">
  // Vějířový graf předků: osoba uprostřed, rodiče v prvním mezikruží, prarodiče ve druhém …
  // Klik na výseč osobu označí, dvojklik otevře kartu, pravé tlačítko nabídku.
  // Součást nezávisí na ovládání ostatních stromů: dostane osobu a vrací volby přes props,
  // takže se dá vložit do libovolného okna stromů (vlevo nástrojové lišty je místo `lead`).
  import type { Snippet } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { personClicked } from "$lib/doubleClick";
  import TreeFromHere from "$lib/tree/TreeFromHere.svelte";
  import { t } from "$lib/i18n";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import PrintDialog, { type PrintSource } from "$lib/PrintDialog.svelte";
  import { fanLayout, type FanChartData, type FanColors, type FanSegment, type FanSpan } from "./fanLayout";
  import { fanSvg, legendHeight } from "./fanSvg";
  import GenStepper from "$lib/tree/GenStepper.svelte";
  import { ALL_GENERATIONS, generationRange } from "$lib/tree/generations";
  import SettingsButton from "$lib/tree/SettingsButton.svelte";
  import SettingsPanel from "$lib/tree/SettingsPanel.svelte";
  import { settingsPanel } from "$lib/tree/settingsPanelState.svelte";
  import ZoomCorner from "$lib/tree/ZoomCorner.svelte";
  import { treeRequest } from "$lib/tree/treeRequest.svelte";
  import { tx } from "./texts";

  let {
    root,
    marked = null,
    version = 0,
    onmark,
    onselect,
    onopen,
    personItems,
    lead,
    tail,
  }: {
    root: number;
    /** Mění se po úpravě rodokmenu, aby se graf načetl znovu. */
    version?: number;
    /** Vybraná osoba (rámeček); vějíř může být od jiné. */
    marked?: number | null;
    /** Klik na výseč: osobu vybere a vějíř nechá stát. */
    onmark: (id: number) => void;
    /** Přestaví vějíř na osobu. */
    onselect: (id: number) => void;
    /** Otevře kartu; vějíř zůstane od osoby `keep` (bez udání od té, od které je teď). */
    onopen: (id: number, keep?: number) => void;
    /** Další položky nabídky pravého tlačítka na osobě: domovská osoba a smazání. */
    personItems?: (id: number) => MenuItem[];
    /** Ovládání vložené na začátek lišty (např. přepínač druhu stromu). */
    lead?: Snippet;
    /** Vpravo na konci lišty (Moje stromy). */
    tail?: Snippet;
  } = $props();

  const MIN = 4;
  const MAX = 15;
  const GENERATIONS = [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, ALL_GENERATIONS];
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

  /** Počet generací, které se načtou („všechny“ jsou nejvýš patnáct). */
  const gens = $derived(Math.min(MAX, Math.max(MIN, generations)));
  let data = $state<FanChartData | null>(null);
  $effect(() => {
    const args = { root, generations: gens };
    void version;
    invoke<FanChartData | null>("fan_chart", args).then((d) => {
      if (root === args.root && gens === args.generations) data = d;
    });
  });

  const total = $derived(data?.total ?? null);
  /** Počet ukázaných generací: nejvýš zapsané, s prázdnými místy i další. */
  const shown = $derived(Math.min(MAX, generationRange(generations, total, MIN, blanks ? MAX : 0).shown));
  const layout = $derived(
    data
      ? fanLayout({ ...data, generations: Math.min(shown, data.generations) }, {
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
  let canvasW = $state(0);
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
    // skrytý vějíř (otevřená je karta) nemá rozměry, do okna se vejde, až bude vidět
    if (!layout || !svg || !canvasW || !svg.getBoundingClientRect().width) return;
    const k = `${data?.root}|${Math.min(shown, data?.generations ?? 0)}|${span}`;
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

  function click(e: MouseEvent, s: FanSegment) {
    if (drag?.moved || !s.slot) return;
    const id = s.slot.person.id;
    const before = root;
    markedKey = s.key;
    personClicked(e, () => onopen(id, before));
    onmark(id);
  }
  /** Výseč, na kterou se kliklo (osoba může být ve vějíři víckrát). */
  let markedKey = $state<string | null>(null);
  /** Výseč označené osoby, není-li to ta uprostřed. */
  const markedSegment = $derived.by(() => {
    if (marked === root) return undefined;
    const own = layout?.segments.filter((s) => s.slot?.person.id === marked) ?? [];
    return own.find((s) => s.key === markedKey) ?? own[0];
  });
  /** O kolik px pod středem textu výseče text končí (text bývá natočený). */
  function textReach(s: FanSegment): number {
    const a = (s.angle * Math.PI) / 180;
    const half = Math.max(0, ...s.lines.map((l) => (l.text.length * l.size * 0.55) / 2));
    const height = s.lines.reduce((sum, l) => sum + l.size * 1.22, 0) / 2;
    return Math.abs(Math.sin(a)) * half + Math.abs(Math.cos(a)) * height;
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
        ...(personItems?.(id) ?? []),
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
    <GenStepper bind:value={generations} {total} min={MIN} blanks={blanks ? MAX : 0} arrow="▲" title={tx().generations} fewer={t().tree.fewerUp} more={t().tree.moreUpGen} />
    <SettingsButton />
    <span class="spacer"></span>
    <button onclick={() => (printing = true)} disabled={!layout}>{t().tree.printExport}</button>
    {@render tail?.()}
  </div>
  {#if menu}<ContextMenu {...menu} onclose={() => (menu = null)} />{/if}
  {#if printing && source}
    <PrintDialog {source} defaultTitle={printTitle} onclose={() => (printing = false)} />
  {/if}

  <div class="body">
  <div class="canvas" bind:clientWidth={canvasW}>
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
              class:picked={!!markedSegment && s.slot?.person.id === marked}
              data-number={s.number}
              role="button"
              tabindex="-1"
              onclick={(e) => click(e, s)}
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
          <!-- rámeček označené osoby až nad výsečemi, sousední by ho překryly -->
          {#if markedSegment}<path class="mark" d={markedSegment.d} />{/if}
        </g>
      {/if}
    </svg>
    {#if markedSegment}
      {@const s = markedSegment}
      <TreeFromHere x={px + s.x * scale} y={py + (s.y + textReach(s)) * scale + 6} onclick={() => onselect(s.slot!.person.id)} />
    {/if}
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
  {#if settingsPanel.open}
    <SettingsPanel>
      <h3>{tx().mode}</h3>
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
    </SettingsPanel>
  {/if}
  </div>
</div>

<style>
  .fan { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .body { flex: 1; min-height: 0; display: flex; }
  .toolbar { display: flex; align-items: center; gap: 0.6rem; padding: 0.5rem 0.75rem; border-bottom: 1px solid var(--border); background: var(--panel); flex-wrap: wrap; }
  label { display: flex; align-items: center; justify-content: space-between; gap: 0.6rem; font-size: 0.85rem; color: var(--muted); }
  label.check { justify-content: flex-start; gap: 0.4rem; }
  label.check input { width: auto; }
  .spacer { flex: 1; }
  label select { width: 11rem; }
  .canvas { position: relative; flex: 1; min-height: 0; min-width: 0; display: flex; overflow: hidden; }
  svg { flex: 1; width: 100%; min-height: 0; cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; background: var(--canvas) radial-gradient(var(--canvas-dots) 1px, transparent 1px) 0 0 / 22px 22px; }
  svg.dragging { cursor: grabbing; }
  .segment { cursor: pointer; }
  .segment path { stroke: #ffffff; stroke-width: 1.5; }
  .segment:hover path { filter: brightness(0.93); }
  .segment.root path { stroke: #c9a227; stroke-width: 2; }
  .mark { fill: none; stroke: var(--accent); stroke-width: 3; pointer-events: none; }
  text { text-anchor: middle; fill: #3f444b; }
  text.bold { font-weight: 600; fill: #1d2025; }
  .legend { position: absolute; left: 0.75rem; bottom: 0.6rem; display: flex; flex-wrap: wrap; gap: 0.3rem 0.9rem; max-width: 60%; padding: 0.35rem 0.6rem; font-size: 0.8rem; background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); }
  .legend span { display: inline-flex; align-items: center; gap: 0.35rem; }
  .legend i { width: 0.8rem; height: 0.8rem; border-radius: 3px; border: 1px solid var(--border-strong); }
  .empty-note { position: absolute; top: 0.75rem; left: 50%; transform: translateX(-50%); margin: 0; padding: 0.3rem 0.7rem; font-size: 0.85rem; color: var(--muted); background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); }
</style>
