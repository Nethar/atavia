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
  import { CLOSED_ID, fanLayout, type FanChartData, type FanColors, type FanSegment, type FanSpan } from "./fanLayout";
  import { fanSvg, legendHeight } from "./fanSvg";
  import GenStepper from "$lib/tree/GenStepper.svelte";
  import { generationRange } from "$lib/tree/generations";
  import SettingsButton from "$lib/tree/SettingsButton.svelte";
  import PrintButton from "$lib/tree/PrintButton.svelte";
  import { WORDS } from "$lib/tree/toolbar";
  import SettingsPanel from "$lib/tree/SettingsPanel.svelte";
  import { settingsPanel } from "$lib/tree/settingsPanelState.svelte";
  import ZoomCorner from "$lib/tree/ZoomCorner.svelte";
  import FullTreeButton from "$lib/features/full-tree/OpenButton.svelte";
  import { keepViewInFull } from "$lib/features/full-tree/state.svelte";
  import { treeRequest } from "$lib/tree/treeRequest.svelte";
  import { withKeys } from "$lib/keys";
  import { fly, type Flight } from "$lib/tree/camera";
  import { wheelPan } from "$lib/tree/wheel";
  import TreeFind from "$lib/features/tree-find/TreeFind.svelte";
  import { copyImage } from "$lib/features/tree-image/copy";
  import CropPicker from "$lib/features/tree-image/CropPicker.svelte";
  import { tx as imageTx } from "$lib/features/tree-image/texts";
  import { findShortcut } from "$lib/features/tree-find/find";
  import { tx as findTx } from "$lib/features/tree-find/texts";
  import { MAX_SCALE, segmentView } from "./fanView";
  import { tx } from "./texts";
  import CoverageButton from "$lib/features/coverage/ToggleButton.svelte";
  import CoveragePanel from "$lib/features/coverage/CoveragePanel.svelte";
  import PlaceTip from "$lib/features/coverage/PlaceTip.svelte";
  import { autoGenerations, type Coverage } from "$lib/features/coverage/coverage";
  import { coverageFooter } from "$lib/features/coverage/print";
  import { tx as coverageTx } from "$lib/features/coverage/texts";
  import { tx as settingsTx } from "$lib/features/tree-settings/texts";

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

  const MAX = 15;
  /** Kolik generací mají nejméně prázdná místa na vpisování. */
  const BLANKS_FROM = 5;
  // vzhled si okno pamatuje
  const saved = JSON.parse(localStorage.getItem("fanLook") ?? "{}");
  let span = $state<FanSpan>([180, 270, 360].includes(saved.span) ? saved.span : 180);
  let colors = $state<FanColors>(["line", "country", "none"].includes(saved.colors) ? saved.colors : "line");
  /** Prázdné výseče pro neznámé předky až do zvolené generace (na vpisování), výchozí vypnuto. */
  let blanks = $state(saved.blanks === true);
  $effect(() => {
    localStorage.setItem("fanLook", JSON.stringify({ span, colors, blanks, coverage }));
  });

  // ---- volba Pokrytí: které předky známe, které ještě hledat a kde to dál nejde ----
  let coverage = $state(saved.coverage === true);
  let stats = $state<{ root: number; data: Coverage } | null>(null);
  $effect(() => {
    void version;
    if (!coverage) return;
    const person = root;
    let current = true;
    invoke<Coverage>("ancestor_coverage", { root: person })
      .then((c) => {
        if (current) stats = { root: person, data: c };
      })
      .catch((e) => console.error("Pokrytí předků", e));
    return () => (current = false);
  });
  // žádost z nabídky Kontrola › Pokrytí předků
  $effect(() => {
    if (treeRequest.coverage) {
      treeRequest.coverage = false;
      coverage = true;
      settingsPanel.close();
    }
  });
  /** Políčko, u kterého je bublina, a místo kliknutí v souřadnicích vějíře. */
  let place = $state<{ key: string; x: number; y: number } | null>(null);

  /**
   * Počet generací nastavený počítadlem u této osoby, společný pro vějíř s pokrytím i bez něj;
   * dokud ho nikdo nezmění, řídí se tím, kolik jich osoba má.
   */
  let chosen = $state<{ root: number; value: number } | null>(null);
  const chosenValue = $derived(chosen?.root === root ? chosen.value : null);
  /** Počet generací, které se načtou („všechny“ jsou nejvýš patnáct). */
  const gens = $derived(Math.min(MAX, Math.max(9, chosenValue ?? 0)));
  let data = $state<FanChartData | null>(null);
  $effect(() => {
    const args = { root, generations: gens };
    void version;
    invoke<FanChartData | null>("fan_chart", args).then((d) => {
      if (root === args.root && gens === args.generations) data = d;
    });
  });

  const total = $derived(data?.total ?? null);
  /** Prázdná místa jdou i za poslední zapsanou generaci. */
  const spare = $derived(coverage || blanks ? MAX : 0);
  /** Počet ukázaných generací. */
  const shown = $derived.by(() => {
    if (total === null) return 2;
    const auto = autoGenerations(total, Number(span));
    const wanted = chosenValue ?? (blanks && !coverage ? Math.max(BLANKS_FROM, auto) : auto);
    return Math.min(MAX, generationRange(wanted, total, 1, spare).shown);
  });
  const layout = $derived(
    data
      ? fanLayout({ ...data, generations: Math.min(shown, data.generations) }, {
          span: Number(span) as FanSpan,
          colors,
          coverage,
          blanks,
          labels: {
            unknownCountry: tx().unknownCountry,
            paternal: tx().paternal,
            maternal: tx().maternal,
            fatherUnknown: t().card.fatherUnknown,
            known: coverageTx().known,
            unknown: coverageTx().unknown,
            closed: coverageTx().closed,
          },
        })
      : null,
  );
  const placed = $derived(place ? layout?.segments.find((s) => s.key === place!.key) : undefined);
  const rootName = $derived(data?.slots.find((s) => s.number === 1)?.person.name ?? "");
  const heading = $derived(coverage ? coverageTx().title : tx().title);
  /** Pruhy a souhrn pod vějířem v tisku a obrázku. */
  const footer = $derived(coverage && stats?.root === root ? coverageFooter(stats.data, shown) : undefined);
  const printTitle = $derived(rootName ? t().tree.titleWithName(heading, rootName) : heading);
  const source = $derived<PrintSource | null>(
    layout
      ? { width: layout.width, height: layout.height + legendHeight(layout) + (footer?.height ?? 0), svg: (o) => fanSvg(layout!, { title: o.title, footer }) }
      : null,
  );

  /** Nejmenší písmo ve vějíři (body při 100 %), podle něj se volí rozlišení obrázku. */
  const smallestText = $derived(Math.min(12, ...(layout?.segments ?? []).flatMap((s) => s.lines.map((l) => l.size))));

  // ---- posun a zoom ----
  let svg = $state<SVGSVGElement | null>(null);
  let px = $state(0);
  let py = $state(0);
  let scale = $state(1);
  let canvasW = $state(0);
  /** Šířka lišty nad stromem. */
  let barW = $state(0);
  let fitKey = "";
  /** Celý vějíř je v okně a nikdo s ním nepohnul. */
  let fitted = false;

  /** Plynulý přesun pohledu; jakákoli akce na ploše ho zastaví. */
  let flight: Flight | null = null;
  function stopFlight() {
    flight?.stop();
    flight = null;
  }
  $effect(() => stopFlight);

  /** Celý graf do okna. */
  function fitAll() {
    if (!layout || !svg) return;
    stopFlight();
    const r = svg.getBoundingClientRect();
    scale = Math.min(1.5, Math.max(0.01, Math.min(r.width / (layout.width + 40), r.height / (layout.height + 40))));
    px = r.width / 2 - (layout.minX + layout.width / 2) * scale;
    py = r.height / 2 - (layout.minY + layout.height / 2) * scale;
    fitted = true;
  }
  keepViewInFull({
    plane: () => svg,
    bounds: () => layout,
    view: () => ({ tx: px, ty: py, scale }),
    set: (v) => {
      stopFlight();
      fitted = false;
      px = v.tx;
      py = v.ty;
      scale = v.scale;
    },
    fit: fitAll,
  });

  // po změně osoby, počtu generací nebo tvaru celý graf do okna
  $effect(() => {
    // skrytý vějíř (otevřená je karta) nemá rozměry, do okna se vejde, až bude vidět
    if (!layout || !svg || !canvasW || !svg.getBoundingClientRect().width) return;
    const k = `${data?.root}|${chosenValue}|${span}`;
    // přepnutí pokrytí a panel vpravo přiblíženým vějířem nepohnou
    if (k !== fitKey || fitted) {
      fitKey = k;
      fitAll();
    }
  });

  function zoomAt(factor: number, x: number, y: number) {
    stopFlight();
    fitted = false;
    // hluboké generace mají drobné písmo, proto velké přiblížení
    const s = Math.min(MAX_SCALE, Math.max(0.01, scale * factor));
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
      const { dx, dy } = wheelPan(e);
      fitted = false;
      px -= dx;
      py -= dy;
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
    fitted = false;
    px = drag.px + dx;
    py = drag.py + dy;
  }
  function onUp() {
    setTimeout(() => (drag = null));
  }

  const planePoint = (e: MouseEvent) => {
    const r = svg!.getBoundingClientRect();
    return { x: (e.clientX - r.left - px) / scale, y: (e.clientY - r.top - py) / scale };
  };
  function click(e: MouseEvent, s: FanSegment) {
    if (drag?.moved) return;
    // jméno se do políčka nevejde nebo tam nikdo není: řekne to bublina
    place = s.gap || !s.lines.length ? { key: s.key, ...planePoint(e) } : null;
    if (!s.slot) return unmark();
    const id = s.slot.person.id;
    const before = root;
    markedKey = s.key;
    personClicked(e, () => onopen(id, before));
    onmark(id);
  }
  /** Klik mimo vějíř nebo do prázdné výseče zruší označení, vybraná je zase osoba uprostřed. */
  function clickBackground(e: MouseEvent) {
    if (drag?.moved || (e.target as Element).closest("[role=button]")) return;
    place = null;
    unmark();
  }
  function unmark() {
    markedKey = null;
    if (marked !== root) onmark(root);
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

  // ---- hledání ve vějíři (Ctrl+F) ----
  let finding = $state(false);
  let flash = $state<string | null>(null);
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => clearTimeout(flashTimer));
  let fanEl = $state<HTMLElement | null>(null);
  $effect(() => findShortcut(() => !!layout && !!fanEl?.getClientRects().length, () => (finding = true)));
  /** Osoby ve vějíři; opakovaný předek se najde v nejbližší generaci. */
  const findable = $derived(
    (layout?.segments ?? []).flatMap((s) =>
      s.slot ? [{ key: s.key, person: s.slot.person, lines: [{ text: s.slot.given }, { text: s.slot.surname }], segment: s }] : [],
    ),
  );
  const flashed = $derived(flash === null ? undefined : layout?.segments.find((s) => s.key === flash));
  /** Posune plochu k výseči nalezené osoby a osobu označí; vějíř se nepřestaví. */
  function focusSegment(s: FanSegment) {
    if (!svg || !s.slot) return;
    const r = svg.getBoundingClientRect();
    stopFlight();
    fitted = false;
    flight = fly({ tx: px, ty: py, scale }, segmentView(scale, s, r.width, r.height), (v) => {
      px = v.tx;
      py = v.ty;
      scale = v.scale;
    });
    markedKey = s.key;
    onmark(s.slot.person.id);
    flash = null;
    clearTimeout(flashTimer);
    requestAnimationFrame(() => {
      flash = s.key;
      flashTimer = setTimeout(() => (flash = null), 1800);
    });
  }

  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  function segmentMenu(e: MouseEvent, s: FanSegment) {
    if (!s.slot) return;
    e.preventDefault();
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

  /** Označuje se výřez ke zkopírování (Kopírovat výřez…). */
  let cropping = $state(false);
  /** Nabídka na pravém tlačítku na pozadí a prázdné výseči (osoba má vlastní nabídku). */
  function backgroundMenu(e: MouseEvent) {
    if (e.defaultPrevented) return;
    e.preventDefault();
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: findTx().fan.menu, shortcut: withKeys("{{Mod+F}}"), action: () => (finding = true) },
        { label: t().tree.fitWindow, action: fitAll },
        { label: imageTx().copyFan, action: () => void copyImage(() => fanSvg(layout!, { title: printTitle, footer }), smallestText), disabled: !layout, separator: true },
        { label: imageTx().copyCrop, action: () => (cropping = true), disabled: !layout },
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

<div class="fan" bind:this={fanEl}>
  <div class="toolbar" class:narrow={barW < WORDS} bind:clientWidth={barW}>
    {@render lead?.()}
    <GenStepper bind:value={() => chosenValue ?? shown, (value) => (chosen = { root, value })} {total} min={1} blanks={spare} arrow="▲" title={tx().generations} fewer={t().tree.fewerUp} more={t().tree.moreUpGen} />
    <CoverageButton bind:on={coverage} />
    <SettingsButton short={barW < WORDS} />
    <span class="spacer"></span>
    <button class="find-btn" onclick={() => (finding = true)} disabled={!layout} title={withKeys(findTx().fan.title)} aria-label={findTx().button} data-tree-find-open><span aria-hidden="true">🔍</span></button>
    <PrintButton short={barW < WORDS} disabled={!layout} onclick={() => (printing = true)} />
    {@render tail?.()}
  </div>
  {#if menu}<ContextMenu {...menu} onclose={() => (menu = null)} />{/if}
  {#if printing && source}
    <PrintDialog {source} defaultTitle={printTitle} onclose={() => (printing = false)} />
  {/if}

  <div class="body">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="canvas" bind:clientWidth={canvasW} onwheelcapture={stopFlight} onpointerdowncapture={stopFlight}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <svg
      bind:this={svg}
      onwheel={onWheel}
      onpointerdown={onDown}
      onpointermove={onMove}
      onpointerup={onUp}
      onpointercancel={onUp}
      oncontextmenu={backgroundMenu}
      onclick={clickBackground}
      class:dragging={drag?.moved}
    >
      {#if layout?.pattern}<defs>{@html layout.pattern}</defs>{/if}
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
              <path d={s.d} fill={s.fill} data-tint={s.tint} style:stroke={s.number === 1 ? undefined : layout.edge} style:stroke-width={s.number === 1 ? undefined : s.stroke} />
              {#if s.lines.length}
                <g transform="translate({s.x} {s.y}) rotate({s.angle})" data-gap={s.gap ? "" : undefined}>
                  {#each s.lines as l, i (i)}
                    <text y={l.y} font-size={l.size} class:bold={l.bold} style:fill={s.ink}>{l.text}</text>
                  {/each}
                </g>
              {/if}
              {#if s.slot}<title>{s.slot.person.name}</title>{/if}
            </g>
          {/each}
          {#each layout.rays as r, i (i)}<line class="ray" x1={r.x1} y1={r.y1} x2={r.x2} y2={r.y2} />{/each}
          {#each layout.marks as m, i (i)}
            <text class="outside" class:bold={m.bold} transform="translate({m.x} {m.y}) rotate({m.angle})" font-size={m.size}>{m.text}</text>
          {/each}
          {#if placed}<path class="mark" d={placed.d} />{/if}
          <!-- rámeček označené osoby až nad výsečemi, sousední by ho překryly -->
          {#if markedSegment}<path class="mark" d={markedSegment.d} />{/if}
          {#if flashed}<path class="mark flash" d={flashed.d} data-flash={flashed.number} />{/if}
        </g>
      {/if}
    </svg>
    {#if markedSegment}
      {@const s = markedSegment}
      <TreeFromHere x={px + s.x * scale} y={py + (s.y + textReach(s)) * scale + 6} onclick={() => onselect(s.slot!.person.id)} />
    {/if}
    {#if placed && place}
      {@const x = px + place.x * scale}
      <PlaceTip segment={placed} {x} y={py + place.y * scale - 12} flip={x > canvasW / 2} onopen={(id) => onopen(id)} />
    {/if}
    {#if finding && layout}<TreeFind fan nodes={findable} onpick={(n) => focusSegment(n.segment)} onclose={() => (finding = false)} />{/if}
    {#if cropping && layout && svg}
      <CropPicker area={svg} view={{ tx: px, ty: py, scale }} onwheel={onWheel} onclose={() => (cropping = false)} oncrop={(crop) => void copyImage(() => fanSvg(layout!, { crop }), smallestText)} />
    {/if}
    {#if layout?.legend.length}
      <div class="legend" class:raised={coverage && canvasW < 680}>
        {#each layout.legend as item (item.label)}
          <span><i class:closed={item.color.includes(CLOSED_ID)} data-tint={item.tint} style:background={item.tint || item.color.includes(CLOSED_ID) ? undefined : item.second ? `linear-gradient(90deg, ${item.color} 50%, ${item.second} 50%)` : item.color}></i>{item.label}</span>
        {/each}
      </div>
    {/if}
    {#if data && data.slots.length === 1 && !blanks && !coverage}
      <p class="empty-note">{tx().empty}</p>
    {/if}
    <ZoomCorner {scale} onzoom={zoomCenter} onreset={() => zoomCenter(1 / scale)} onfit={fitAll} help={tx().hint} tip="fan" />
    <FullTreeButton />
  </div>
  {#if settingsPanel.open}
    <SettingsPanel>
      {#if !coverage}
      <h3>{settingsTx().who}</h3>
      <label class="check" title={t().tree.blanksTitle}><input type="checkbox" data-option="blanks" bind:checked={blanks} /> {t().tree.blanks}</label>
      {/if}
      <h3>{t().tree.sectionLayout}</h3>
      <label>{tx().span}
        <select bind:value={span}>
          <option value={180}>{tx().span180}</option>
          <option value={270}>{tx().span270}</option>
          <option value={360}>{tx().span360}</option>
        </select>
      </label>
      <h3>{t().tree.look}</h3>
      <label>{tx().colors}
        <select bind:value={colors}>
          <option value="line">{tx().byLine}</option>
          <option value="country">{tx().byCountry}</option>
          <option value="none">{tx().noColor}</option>
        </select>
      </label>
    </SettingsPanel>
  {:else if coverage && stats?.root === root}
    <CoveragePanel data={stats.data} person={root} {shown} />
  {/if}
  </div>
</div>

<style>
  .fan { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .body { flex: 1; min-height: 0; display: flex; }
  .toolbar { display: flex; align-items: center; gap: 0.6rem; padding: 0.5rem 0.75rem; border-bottom: 1px solid var(--border); background: var(--panel); flex-wrap: wrap; }
  .toolbar.narrow { gap: 0.4rem 0.25rem; padding: 0.5rem; }
  label { display: flex; align-items: center; justify-content: space-between; gap: 0.6rem; font-size: 0.85rem; color: var(--muted); }
  label.check { justify-content: flex-start; gap: 0.4rem; }
  label.check input { width: auto; }
  .spacer { flex: 1; }
  label select { width: 11rem; }
  .canvas { position: relative; flex: 1; min-height: 0; min-width: 0; display: flex; overflow: hidden; }
  svg { flex: 1; width: 100%; min-height: 0; cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; background: var(--canvas) radial-gradient(var(--canvas-dots) 1px, transparent 1px) 0 0 / 22px 22px; }
  svg.dragging { cursor: grabbing; }
  .segment { cursor: pointer; }
  .segment path { stroke: var(--canvas); stroke-width: 1.5; }
  /* neznámí předci: odstín podle podkladu, takže sedí i v tmavém vzhledu */
  .segment path[data-tint="father"] { fill: color-mix(in srgb, #336fc9 18%, var(--canvas)); }
  .segment path[data-tint="mother"] { fill: color-mix(in srgb, #c04a76 18%, var(--canvas)); }
  .segment path[data-tint="gray"] { fill: color-mix(in srgb, var(--muted) 14%, var(--canvas)); }
  svg :global(#fan-closed rect) { fill: color-mix(in srgb, var(--muted) 16%, var(--canvas)); }
  svg :global(#fan-closed .stripe) { fill: color-mix(in srgb, var(--muted) 42%, var(--canvas)); }
  .segment:hover path { filter: brightness(0.93); }
  .segment.root path { stroke: #c9a227; stroke-width: 2; }
  /* rámeček je stejně silný při každém přiblížení, jinak by u drobných vnějších výsečí zakryl jméno */
  .mark { fill: none; stroke: var(--accent); stroke-width: 3; vector-effect: non-scaling-stroke; pointer-events: none; }
  /* výseč nalezená hledáním krátce zabliká */
  .mark.flash { animation: find-flash 0.45s ease-in-out 4; }
  @keyframes find-flash {
    0%, 100% { stroke-width: 3; }
    50% { stroke-width: 9; }
  }
  .find-btn { display: inline-flex; align-items: center; }
  text { text-anchor: middle; fill: #3f444b; }
  text.bold { font-weight: 600; fill: #1d2025; }
  .ray { stroke: var(--canvas); stroke-width: 5; pointer-events: none; }
  .segment [data-gap] text { fill: var(--ink); }
  text.outside, text.outside.bold { fill: var(--ink); pointer-events: none; }
  .legend i.closed { background: repeating-linear-gradient(135deg, color-mix(in srgb, var(--muted) 60%, var(--panel)) 0 2px, color-mix(in srgb, var(--muted) 16%, var(--panel)) 2px 5px); }
  .legend i[data-tint="line"] { background: linear-gradient(90deg, color-mix(in srgb, #336fc9 18%, var(--panel)) 50%, color-mix(in srgb, #c04a76 18%, var(--panel)) 50%); }
  .legend i[data-tint="gray"] { background: color-mix(in srgb, var(--muted) 14%, var(--panel)); }
  .legend { position: absolute; left: 0.75rem; bottom: 0.6rem; display: flex; flex-wrap: wrap; gap: 0.3rem 0.9rem; max-width: 60%; padding: 0.35rem 0.6rem; font-size: 0.8rem; background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); }
  /* v užší ploše by zasahovala pod přiblížení vpravo dole */
  .legend.raised { bottom: 3.6rem; }
  .legend span { display: inline-flex; align-items: center; gap: 0.35rem; }
  .legend i { flex: none; width: 0.8rem; height: 0.8rem; border-radius: 3px; border: 1px solid var(--border-strong); }
  .empty-note { position: absolute; top: 0.75rem; left: 50%; transform: translateX(-50%); margin: 0; padding: 0.3rem 0.7rem; font-size: 0.85rem; color: var(--muted); background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); }
</style>
