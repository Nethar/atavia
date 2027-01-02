<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { announceDeleted } from "$lib/deleted.svelte";
  import { t } from "$lib/i18n";
  // Uložená zobrazení stromů (jako „zobrazení“ v Ancestry 1): volná plocha,
  // na které si uživatel sám rozmístí osoby, přidá komentáře a obarví boxy.
  // Spojnice mezi osobami se kreslí samy podle vazeb v rodokmenu.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "./Modal.svelte";
  import PersonPicker from "./PersonPicker.svelte";
  import PrintDialog from "./PrintDialog.svelte";
  import ContextMenu, { type MenuItem } from "./ContextMenu.svelte";
  import TreeBox from "./TreeBox.svelte";
  import ZoomCorner from "./tree/ZoomCorner.svelte";
  import FullTreeButton from "./features/full-tree/OpenButton.svelte";
  import { keepViewInFull } from "./features/full-tree/state.svelte";
  import { insideView } from "./features/full-tree/resize";
  import { withKeys } from "./keys";
  import type { NodeBox } from "./treeLayout";
  import TreeFind from "./features/tree-find/TreeFind.svelte";
  import { copyImage } from "./features/tree-image/copy";
  import CropPicker from "./features/tree-image/CropPicker.svelte";
  import { tx as imageTx } from "./features/tree-image/texts";
  import { treeSvg } from "./treeSvg";
  import { findShortcut, viewOf } from "./features/tree-find/find";
  import { fly, type Flight } from "./tree/camera";
  import { wheelPan } from "./tree/wheel";
  import { tx as findTx } from "./features/tree-find/texts";
  import MyTrees from "./tree/MyTrees.svelte";
  import { tx as fanTx } from "./features/fan-chart/texts";
  import BoxStyleDialog from "./BoxStyleDialog.svelte";
  import { setTreeStyle, treeStyle } from "./tree/treeStyle.svelte";
  import SettingsPanel from "./tree/SettingsPanel.svelte";
  import SettingsButton from "./tree/SettingsButton.svelte";
  import { settingsPanel } from "./tree/settingsPanelState.svelte";
  import BoxContent from "./features/tree-settings/BoxContent.svelte";
  import BoxLook from "./features/tree-settings/BoxLook.svelte";
  import { tx as settingsTx } from "./features/tree-settings/texts";
  import {
    boxSize,
    canonicalStyle,
    normalizeStyle,
    decorate,
    emptyDetails,
    labelChars,
    labelSpot,
    weddingShown,
    loadDetails,
    needsDetails,
    autoWidths,
    LEGACY_VIEW_BOX,
    unionGap,
    unionLines,
    type BoxStyle,
    type Details,
  } from "./boxStyle";
  import { treeFontStyle } from "./features/tree-font/fonts.svelte";
  import { BADGE_R, type BendHandle } from "./treeLayout";
  import {
    COLORS,
    INKS,
    MANUAL_BEND,
    bendValue,
    GAP_X,
    GAP_Y,
    GRID,
    freeSpot,
    layoutComment,
    nearestFreeSpot,
    newKey,
    normalizeView,
    snap,
    viewLayout,
    rearrangeView,
    emptyView,
    type ManualShape,
    type ViewData,
  } from "./viewLayout";
  import { stick, stickPoints } from "./tree/straightLine";
  import type { PersonDropDetail } from "./personDrag";
  import type { Edited, PersonCard, PersonSummary, SavedView, TreeGraph, UiError, ViewInfo } from "./types";
  import { errorText } from "$lib/util";

  let {
    current = $bindable(null),
    version = 0,
    people,
    onselect,
    onopen,
    onchanged,
    onerror,
    onautotree,
    requestNew = $bindable(false),
  }: {
    current?: number | null;
    version?: number;
    people: PersonSummary[];
    onselect: (id: number) => void;
    onopen: (id: number) => void;
    onchanged: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
    /** Zpět na automatický strom (Hotovo nebo druh stromu); mode = druh, který se má ukázat. */
    onautotree: (mode?: string) => void;
    /** Založit nový prázdný strom hned po otevření (z „Moje stromy ▾“ ve stromu). */
    requestNew?: boolean;
  } = $props();

  $effect(() => {
    if (requestNew) {
      requestNew = false;
      naming = { mode: "new", value: "" };
    }
  });

  const KINDS = [
    { id: "family", label: () => t().tree.modeFamily },
    { id: "relatives", label: () => t().tree.modeRelatives },
    { id: "ancestors", label: () => t().tree.modeAncestors },
    { id: "descendants", label: () => t().tree.modeDescendants },
    { id: "fan", label: () => fanTx().mode },
  ];

  let views = $state<ViewInfo[]>([]);
  let name = $state("");
  let data = $state<ViewData | null>(null);
  let graph = $state<TreeGraph | null>(null);
  let selection = $state(new Set<string>());
  let message = $state("");
  // zobrazení čeká na první přizpůsobení oknu (testy podle toho poznají, že je plocha hotová)
  let fitPending = $state(false);
  // zobrazení, které je načtené a přizpůsobené oknu (dřív by test klikal na plochu,
  // kterou pak načtení posune)
  let readyFor = $state<number | null>(null);

  function fail(e: unknown) {
    onerror(errorText(e));
  }

  // seznam zobrazení
  $effect(() => {
    void version;
    invoke<ViewInfo[]>("list_views")
      .then((list) => {
        views = list;
        if (current === null || !list.some((v) => v.id === current)) current = list[0]?.id ?? null;
      })
      .catch(fail);
  });

  // otevřené zobrazení (po úpravě i po Zpět/Znovu se načte znovu)
  let loadedId: number | null = null;
  // úpravy od otevření a ty, které se ještě ukládají (viz commit)
  let edits = 0;
  let unsaved = 0;
  $effect(() => {
    const id = current;
    void version;
    if (id !== loadedId) {
      readyFor = null;
      if (styleSave && styleSave.id !== id) untrack(flushStyle);
    }
    if (id === null) {
      data = null;
      loadedId = null;
      return;
    }
    const asked = edits;
    invoke<SavedView | null>("get_view", { id })
      .then((v) => {
        if (current !== id || drag?.kind === "items") return;
        // mezitím přišla novější úprava: načtený strom ji ještě nemá a další uložení by ji
        // ztratilo; po jejím uložení se strom načte znovu
        if (loadedId === id && (unsaved > 0 || edits !== asked)) return;
        if (!v) return;
        if (loadedId !== id) {
          selection = new Set();
          fitPending = true;
          loadedId = id;
        }
        name = v.name;
        data = normalizeView(v.data);
      })
      .catch(fail);
  });

  // osoby a vazby mezi nimi
  const idsKey = $derived(data ? data.boxes.map((b) => b.person).sort((a, b) => a - b).join(",") : "");
  $effect(() => {
    void version;
    const ids = idsKey ? idsKey.split(",").map(Number) : [];
    invoke<TreeGraph>("view_graph", { ids })
      .then((g) => {
        if (idsKey === (ids.join(","))) graph = g;
      })
      .catch(fail);
  });

  // vzhled boxů: vlastní v zobrazení (nové ho dostane při založení ze vzhledu stromů);
  // starší zobrazení bez něj mají pevný původní vzhled, aby je změna u stromů nezměnila
  const boxStyle = $derived<BoxStyle>(data?.options.box ?? LEGACY_VIEW_BOX);
  const BOX_W = $derived(boxSize(boxStyle).boxW);
  const BOX_H = $derived(boxSize(boxStyle).boxH);
  let editingContent = $state(false);
  function applyStyle(style: BoxStyle) {
    editingContent = false;
    setStyle(style);
  }
  const canonical = (style: BoxStyle) => canonicalStyle(normalizeStyle($state.snapshot(style)));
  /** Vzhled ukázaný dřív, než se uloží: rychlé změny (tažení v paletě barev) jsou jeden krok historie. */
  let styleSave: { timer: ReturnType<typeof setTimeout>; id: number; name: string; data: ViewData } | null = null;
  const changeStyle = (patch: Partial<BoxStyle>, live = false) => setStyle({ ...boxStyle, ...patch }, live);
  function setStyle(style: BoxStyle, live = false) {
    if (!data || current === null) return;
    const next = { ...data, options: { ...data.options, box: canonical(style) } };
    if (!live) {
      dropStyleSave();
      void commit(next);
      return;
    }
    data = next;
    // dokud uložení čeká, načtení stromu ho nesmí přepsat (viz unsaved)
    if (styleSave) clearTimeout(styleSave.timer);
    else {
      edits++;
      unsaved++;
    }
    styleSave = { timer: setTimeout(flushStyle, 400), id: current, name, data: next };
  }
  function dropStyleSave() {
    if (!styleSave) return null;
    const waiting = styleSave;
    clearTimeout(waiting.timer);
    styleSave = null;
    unsaved--;
    return waiting;
  }
  /** Uloží čekající vzhled hned (před přepnutím stromu a při odchodu). */
  function flushStyle() {
    const waiting = dropStyleSave();
    if (waiting) void save(waiting.id, waiting.name, waiting.data);
  }
  onDestroy(flushStyle);
  const defaultLook = $derived(JSON.stringify(canonical(boxStyle)) === JSON.stringify(canonical(treeStyle())));

  let details = $state<Details>(emptyDetails());
  const widths = $derived(graph ? autoWidths(graph.people, details, boxStyle) : undefined);
  const rawLayout = $derived(data ? viewLayout(data, graph, boxStyle, widths) : null);
  let detailsVersion = -1;
  $effect(() => {
    const l = rawLayout;
    const v = version;
    if (!l) return;
    const base = v !== detailsVersion ? emptyDetails() : details;
    detailsVersion = v;
    const people = needsDetails(boxStyle) ? l.nodes.map((n) => n.person.id) : [];
    const unions = weddingShown(boxStyle) ? l.edges.filter((e) => e.union && e.family !== undefined).map((e) => e.family!) : [];
    loadDetails(base, people, unions)
      .then((d) => {
        if (d !== details) details = d;
      })
      .catch(() => {});
  });
  const layout = $derived(rawLayout ? decorate(rawLayout, boxStyle, details) : null);
  /** Znovu rozmístí stejné osoby po generacích (jeden krok Zpět). */
  function rearrange() {
    if (!data || !graph) return;
    const labels = weddingShown(boxStyle) ? [...details.unions.values()].map((f) => unionLines(f, boxStyle, labelChars(false))) : undefined;
    commit(rearrangeView(data, graph, (id) => widths?.get(id) ?? BOX_W, BOX_H, unionGap(boxStyle, false, labels)));
    fitPending = true;
  }
  const inView = $derived(new Set(data?.boxes.map((b) => b.person) ?? []));

  /** Uloží zobrazení do rodokmenu (jeden krok historie Zpět/Znovu). */
  async function commit(next: ViewData = data!) {
    if (current === null) return;
    // čekající vzhled už je v datech, uloží se s nimi
    dropStyleSave();
    data = next;
    await save(current, name, next);
  }
  async function save(id: number, name: string, next: ViewData) {
    edits++;
    unsaved++;
    try {
      const edited = await invoke<Edited<number>>("save_view", { id, name, data: $state.snapshot(next) }).finally(() => unsaved--);
      onchanged(edited as Edited<unknown>);
    } catch (e) {
      fail(e);
    }
  }

  // ---- správa zobrazení ----
  let naming = $state<{ mode: "new" | "rename" | "copy"; value: string } | null>(null);

  async function confirmName() {
    if (!naming) return;
    const value = naming.value.trim() || t().views.defaultName;
    const mode = naming.mode;
    naming = null;
    try {
      if (mode === "rename" && current !== null) {
        onchanged((await invoke<Edited<null>>("rename_view", { id: current, name: value })) as Edited<unknown>);
      } else {
        const edited =
          mode === "copy" && current !== null
            ? await invoke<Edited<number>>("copy_view", { id: current, name: value })
            : await invoke<Edited<number>>("save_view", { id: null, name: value, data: emptyView() });
        current = edited.value;
        onchanged(edited as Edited<unknown>);
      }
    } catch (e) {
      fail(e);
    }
  }

  async function deleteView() {
    if (current === null) return;
    try {
      const id = current;
      const deleted = name;
      dropStyleSave();
      current = null;
      const edited = await invoke<Edited<null>>("delete_view", { id });
      onchanged(edited as Edited<unknown>);
      announceDeleted(deleted, edited);
      onautotree();
    } catch (e) {
      fail(e);
    }
  }

  // ---- posun a zoom ----
  let svg = $state<SVGSVGElement | null>(null);
  let tx = $state(40);
  let ty = $state(40);
  let scale = $state(0.9);

  function fitAll() {
    if (!layout || !svg) return;
    const rect = svg.getBoundingClientRect();
    scale = Math.min(1, Math.max(0.05, Math.min(rect.width / (layout.width + 80), rect.height / (layout.height + 80))));
    tx = rect.width / 2 - (layout.minX + layout.width / 2) * scale;
    ty = rect.height / 2 - (layout.minY + layout.height / 2) * scale;
  }
  keepViewInFull({
    plane: () => svg,
    bounds: () => layout,
    view: () => ({ tx, ty, scale }),
    set: (v) => {
      flight?.stop();
      tx = v.tx;
      ty = v.ty;
      scale = v.scale;
    },
    fit: fitAll,
  });

  $effect(() => {
    if (layout && svg && graph && fitPending) {
      fitPending = false;
      fitAll();
      readyFor = loadedId;
    }
  });

  // ---- hledání ve stromu (Ctrl+F) ----
  let finding = $state(false);
  let flash = $state<string | null>(null);
  $effect(() => findShortcut(() => !!layout?.nodes.length && !!root?.getClientRects().length, () => (finding = true)));
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  /** Plynulý přesun k nalezené osobě; tažení i kolečko myši ho zastaví. */
  let flight: Flight | null = null;
  $effect(() => () => flight?.stop());
  /** Posune plochu k boxu osoby a box krátce zabliká (rozmístění se nemění). */
  function focusNode(n: NodeBox) {
    if (!svg) return;
    const r = svg.getBoundingClientRect();
    flight?.stop();
    const from = { tx, ty, scale };
    flight = fly(from, viewOf(from, { x: n.x, y: n.y, w: n.w ?? BOX_W, h: BOX_H }, r.width, r.height), (v) => {
      tx = v.tx;
      ty = v.ty;
      scale = v.scale;
    });
    flash = null;
    clearTimeout(flashTimer);
    requestAnimationFrame(() => {
      flash = n.key;
      flashTimer = setTimeout(() => (flash = null), 1800);
    });
  }

  function zoomAt(factor: number, px: number, py: number) {
    const s = Math.min(3, Math.max(0.05, scale * factor));
    const f = s / scale;
    tx = px - (px - tx) * f;
    ty = py - (py - ty) * f;
    scale = s;
  }

  function zoomCenter(factor: number) {
    const r = svg!.getBoundingClientRect();
    zoomAt(factor, r.width / 2, r.height / 2);
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const rect = svg!.getBoundingClientRect();
    if (e.ctrlKey || e.metaKey) zoomAt(Math.exp(-e.deltaY * 0.01), e.clientX - rect.left, e.clientY - rect.top);
    else {
      const { dx, dy } = wheelPan(e);
      tx -= dx;
      ty -= dy;
    }
  }

  /** Bod na ploše zobrazení pod bodem obrazovky. */
  function toView(clientX: number, clientY: number): [number, number] {
    const rect = svg!.getBoundingClientRect();
    return [(clientX - rect.left - tx) / scale, (clientY - rect.top - ty) / scale];
  }

  /** Střed viditelné části plochy (sem se přidávají nové osoby a komentáře). */
  function viewCenter(): [number, number] {
    const rect = svg!.getBoundingClientRect();
    return toView(rect.left + rect.width / 2 - (BOX_W / 2) * scale, rect.top + rect.height / 2 - (BOX_H / 2) * scale);
  }

  // ---- tažení ----
  type Drag =
    | { kind: "pan"; x: number; y: number; tx: number; ty: number; moved: boolean }
    | { kind: "select"; x0: number; y0: number; x1: number; y1: number; moved: boolean; base: Set<string> }
    | { kind: "items"; x: number; y: number; orig: Map<string, [number, number]>; moved: boolean; key: string; shift: boolean; points: number[]; stuck: boolean }
    | { kind: "bend"; x: number; y: number; handle: BendHandle; moved: boolean };
  let drag = $state<Drag | null>(null);
  /** Jak blízko pod čáru od rodičů stačí box dítěte přetáhnout, aby se přichytil přesně pod ni. */
  const STICK = 10;

  function items(): { key: string; x: number; y: number }[] {
    return data ? [...data.boxes, ...data.comments] : [];
  }

  function onBackgroundDown(e: PointerEvent) {
    if (e.button !== 0) return;
    stopLink();
    if (e.shiftKey) {
      const [x, y] = toView(e.clientX, e.clientY);
      drag = { kind: "select", x0: x, y0: y, x1: x, y1: y, moved: false, base: new Set(selection) };
    } else drag = { kind: "pan", x: e.clientX, y: e.clientY, tx, ty, moved: false };
  }

  function onItemDown(e: PointerEvent, key: string) {
    if (e.button !== 0 || !data) return;
    e.stopPropagation();
    if (linkFrom !== null) {
      // druhý konec čáry: oba jsou vybrané a nabídne se tvar čáry
      if (key !== linkFrom) {
        selection = new Set([linkFrom, key]);
        lineMenu = true;
      }
      stopLink();
      return;
    }
    lineMenu = false;
    colorMenu = false;
    let sel = selection;
    if (!sel.has(key) && !e.shiftKey) sel = new Set([key]);
    else if (!sel.has(key)) sel = new Set([...sel, key]);
    selection = sel;
    const orig = new Map<string, [number, number]>();
    for (const it of items()) if (sel.has(it.key)) orig.set(it.key, [it.x, it.y]);
    drag = { kind: "items", x: e.clientX, y: e.clientY, orig, moved: false, key, shift: e.shiftKey, points: stickPoints(rawLayout?.childLines ?? [], (k) => orig.has(k), key), stuck: false };
  }

  /** Tažení úchytu zlomu čáry (svislý úsek mezi partnery, vodorovná čára k dětem). */
  function onBendDown(e: PointerEvent, handle: BendHandle) {
    if (e.button !== 0 || !data) return;
    e.stopPropagation();
    drag = { kind: "bend", x: e.clientX, y: e.clientY, handle: { ...handle }, moved: false };
  }

  /** Dvojklik na úchyt vrátí zlom doprostřed. */
  function resetBend(key: string) {
    if (key.startsWith(MANUAL_BEND)) {
      const line = data?.lines?.find((l) => MANUAL_BEND + l.key === key);
      if (line && line.at !== undefined) {
        delete line.at;
        commit();
      }
      return;
    }
    if (!data?.bends || !(key in data.bends)) return;
    const { [key]: _, ...rest } = data.bends;
    commit({ ...data, bends: rest });
  }

  function onMove(e: PointerEvent) {
    if (!drag) return;
    if (drag.kind === "select") {
      [drag.x1, drag.y1] = toView(e.clientX, e.clientY);
      drag.moved = true;
      const [ax, bx] = [Math.min(drag.x0, drag.x1), Math.max(drag.x0, drag.x1)];
      const [ay, by] = [Math.min(drag.y0, drag.y1), Math.max(drag.y0, drag.y1)];
      const next = new Set(drag.base);
      for (const n of layout?.nodes ?? []) if (n.x < bx && n.x + (n.w ?? BOX_W) > ax && n.y < by && n.y + BOX_H > ay) next.add(n.key);
      for (const c of layout?.comments ?? []) if (c.x < bx && c.x + c.w > ax && c.y < by && c.y + c.h > ay) next.add(c.key);
      selection = next;
      return;
    }
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    if (!drag.moved) svg?.setPointerCapture(e.pointerId);
    drag.moved = true;
    if (drag.kind === "bend") {
      if (!data) return;
      const [vx, vy] = toView(e.clientX, e.clientY);
      const h = drag.handle;
      if (h.key.startsWith(MANUAL_BEND)) {
        const line = data.lines?.find((l) => MANUAL_BEND + l.key === h.key);
        if (line) line.at = Math.round(h.axis === "y" ? vy : vx);
      } else data.bends = { ...data.bends, [h.key]: bendValue(h, vx, vy) };
    } else if (drag.kind === "pan") {
      tx = drag.tx + dx;
      ty = drag.ty + dy;
    } else {
      const to = stick(drag.points, dx / scale, STICK);
      drag.stuck = to !== undefined;
      for (const it of items()) {
        const o = drag.orig.get(it.key);
        if (!o) continue;
        it.x = o[0] + (to ?? dx / scale);
        it.y = o[1] + dy / scale;
      }
    }
  }

  function onUp() {
    const d = drag;
    if (!d) return;
    if (d.kind === "bend") {
      drag = null;
      if (d.moved) commit();
      return;
    }
    if (d.kind === "items" && data) {
      if (d.moved) {
        // na mřížku se srovná box, za který se táhlo; ostatní drží své místo vůči němu
        const held = items().find((it) => it.key === d.key);
        const [sx, sy] = held ? [d.stuck ? 0 : snap(held.x) - held.x, snap(held.y) - held.y] : [0, 0];
        for (const it of items()) if (d.orig.has(it.key)) {
          it.x += sx;
          it.y += sy;
        }
        drag = null;
        commit();
        return;
      }
      if (d.shift && d.orig.size > 1) {
        // Shift+klik na vybraný box ho z výběru odebere
        const next = new Set(selection);
        next.delete(d.key);
        selection = next;
      } else if (!d.shift) {
        selection = new Set([d.key]);
        const box = data.boxes.find((b) => b.key === d.key);
        if (box) onselect(box.person);
      }
    } else if (d.kind === "pan" && !d.moved) {
      selection = new Set();
    }
    drag = null;
  }

  // ---- úpravy ----
  const selectedBoxes = $derived(data?.boxes.filter((b) => selection.has(b.key)) ?? []);
  const selectedComments = $derived(data?.comments.filter((c) => selection.has(c.key)) ?? []);
  const selectedLines = $derived(data?.lines?.filter((l) => selection.has(l.key)) ?? []);
  let root = $state<HTMLDivElement | null>(null);
  /** Plocha stromu bez lišty a panelu nastavení. */
  let plane = $state<HTMLDivElement | null>(null);
  let planeW = $state(0);
  // panel nastavení plochu zúží: byl-li vidět celý strom, zůstane vidět celý
  let panelWas = settingsPanel.open;
  $effect(() => {
    const open = settingsPanel.open;
    if (open === panelWas) return;
    panelWas = open;
    untrack(() => {
      const now = svg?.getBoundingClientRect();
      if (!open || !now?.width || !layout || !root) return;
      const view = { tx, ty, scale };
      if (insideView(view, layout, { width: root.clientWidth, height: now.height }) && !insideView(view, layout, now)) fitAll();
    });
  });
  const RELATIVES = [
    { kind: "parents" as const, label: () => t().views.parents },
    { kind: "partners" as const, label: () => t().views.partners },
    { kind: "children" as const, label: () => t().views.children },
    { kind: "siblings" as const, label: () => t().views.siblings },
  ];
  // plovoucí lišta nad vybranými boxy (místo stálé řady zašedlých tlačítek)
  /** Šířka plovoucí lišty: nesmí přesáhnout pravý okraj plochy (okno se samo neposouvá). */
  let floatW = $state(0);
  const floating = $derived.by(() => {
    // změna šířky plochy (panel nastavení, okno) lištu posune
    void planeW;
    if (!layout || !svg || !plane || !data) return null;
    const sr = svg.getBoundingClientRect();
    const rr = plane.getBoundingClientRect();
    const ox = sr.left - rr.left;
    const oy = sr.top - rr.top;
    // levý horní roh vybraných boxů a komentářů, u samotných čar jejich střed
    const points: [number, number][] = [
      ...layout.nodes.filter((n) => selection.has(n.key)).map((n): [number, number] => [n.x, n.y]),
      ...data.comments.filter((c) => selection.has(c.key)).map((c): [number, number] => [c.x, c.y]),
    ];
    if (!points.length) {
      // u vybraných čar střed mezi boxy nebo komentáři, které spojují
      const at = (key: string): [number, number] | null => {
        const n = layout!.nodes.find((n) => n.key === key);
        if (n) return [n.x, n.y];
        const c = data!.comments.find((c) => c.key === key);
        return c ? [c.x, c.y] : null;
      };
      for (const l of data.lines ?? []) {
        if (!selection.has(l.key)) continue;
        const a = at(l.from);
        const b = at(l.to);
        if (a && b) points.push([(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]);
      }
    }
    if (!points.length) return null;
    const x = Math.min(...points.map((p) => p[0]));
    const y = Math.min(...points.map((p) => p[1]));
    return {
      left: Math.max(4, Math.min(ox + tx + x * scale, rr.width - floatW - 4)),
      top: Math.max(oy + 4, oy + ty + y * scale - 38),
      single: selectedBoxes.length === 1 && selection.size === 1,
    };
  });
  const hasSelection = $derived(selectedBoxes.length + selectedComments.length + selectedLines.length > 0);

  function removeSelected() {
    if (!data || !hasSelection) return;
    const boxes = data.boxes.filter((b) => !selection.has(b.key));
    const comments = data.comments.filter((c) => !selection.has(c.key));
    const left = new Set([...boxes.map((b) => b.key), ...comments.map((c) => c.key)]);
    // čára zmizí s vybranými boxy, které spojovala
    const lines = (data.lines ?? []).filter((l) => !selection.has(l.key) && left.has(l.from) && left.has(l.to));
    const { lines: _, ...rest } = data;
    commit({ ...rest, boxes, comments, ...(lines.length ? { lines } : {}) });
    selection = new Set();
  }

  /** Barva pozadí, rámečku, písma nebo čáry vybraných položek. */
  function setColor(part: "background" | "border" | "ink" | "line", color: string) {
    if (!data) return;
    const v = color || undefined;
    for (const b of data.boxes) {
      if (!selection.has(b.key)) continue;
      if (part === "background") b.color = v;
      else if (part === "border") b.border = v;
      else if (part === "ink") b.ink = v;
    }
    if (part === "background") for (const c of data.comments) if (selection.has(c.key)) c.color = v;
    if (part === "line") for (const l of data.lines ?? []) if (selection.has(l.key)) l.color = v;
    colorMenu = false;
    commit();
  }
  /** Tučné písmo nebo kurzíva vybraných boxů (zapne, pokud ho nemají všechny). */
  function toggleFont(part: "bold" | "italic") {
    if (!data || !selectedBoxes.length) return;
    const on = !selectedBoxes.every((b) => b[part]);
    for (const b of data.boxes) if (selection.has(b.key)) b[part] = on || undefined;
    commit();
  }
  let colorMenu = $state(false);

  /** Vybrané boxy a komentáře, které může spojit nová čára (v pořadí výběru). */
  const linkable = $derived(data ? [...selection].filter((k) => data!.boxes.some((b) => b.key === k) || data!.comments.some((c) => c.key === k)) : []);
  let lineMenu = $state(false);
  /** Spojování čárou z plovoucí lišty: první box je vybraný, čeká se na klik na druhý. */
  let linkFrom = $state<string | null>(null);
  function startLink() {
    if (linkable.length !== 1) return;
    linkFrom = linkable[0];
    colorMenu = false;
    clearTimeout(sayTimer);
    message = t().views.linkHint;
  }
  function stopLink() {
    if (linkFrom === null) return;
    linkFrom = null;
    message = "";
  }
  function addLine(shape: ManualShape) {
    lineMenu = false;
    if (!data) return;
    if (linkable.length !== 2) {
      say(t().views.lineNeedsTwo);
      return;
    }
    const [from, to] = linkable;
    const key = newKey("l");
    commit({ ...data, lines: [...(data.lines ?? []), { key, from, to, shape }] });
    selection = new Set([key]);
  }
  const SHAPES: { id: ManualShape; label: () => string }[] = [
    { id: "straight", label: () => t().views.lineStraight },
    { id: "elbow", label: () => t().views.lineElbow },
    { id: "vh", label: () => t().views.lineVH },
    { id: "hv", label: () => t().views.lineHV },
  ];

  function onLineDown(e: PointerEvent, key: string) {
    if (e.button !== 0) return;
    e.stopPropagation();
    if (e.shiftKey) {
      const next = new Set(selection);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      selection = next;
    } else selection = new Set([key]);
  }

  function selectAll() {
    selection = new Set(items().map((i) => i.key));
  }

  /** Výběry jako v Ancestry 1: podle pohlaví, žijící a zesnulí, doplněk … */
  type Pick = "all" | "none" | "invert" | "people" | "men" | "women" | "living" | "deceased" | "comments";
  const PICKS: { id: Pick; label: string }[] = [
    { id: "all", get label() { return t().views.pickAll; } },
    { id: "none", get label() { return t().views.pickNone; } },
    { id: "invert", get label() { return t().views.pickInvert; } },
    { id: "people", get label() { return t().views.pickPeople; } },
    { id: "men", get label() { return t().views.pickMen; } },
    { id: "women", get label() { return t().views.pickWomen; } },
    { id: "living", get label() { return t().views.pickLiving; } },
    { id: "deceased", get label() { return t().views.pickDeceased; } },
    { id: "comments", get label() { return t().views.pickComments; } },
  ];
  let pickMenu = $state(false);
  function pick(kind: Pick) {
    pickMenu = false;
    if (!data || !layout) return;
    const nodes = layout.nodes;
    const keys = (f: (n: (typeof nodes)[number]) => boolean) => nodes.filter(f).map((n) => n.key);
    let next: string[];
    switch (kind) {
      case "all":
        next = items().map((i) => i.key);
        break;
      case "none":
        next = [];
        break;
      case "invert":
        next = items().map((i) => i.key).filter((k) => !selection.has(k));
        break;
      case "people":
        next = keys(() => true);
        break;
      case "men":
        next = keys((n) => n.person.sex === "Male");
        break;
      case "women":
        next = keys((n) => n.person.sex === "Female");
        break;
      case "living":
        next = keys((n) => n.person.living);
        break;
      case "deceased":
        next = keys((n) => !n.person.living);
        break;
      case "comments":
        next = data.comments.map((c) => c.key);
        break;
    }
    selection = new Set(next);
    if (kind !== "none") say(next.length ? t().views.selected(next.length) : t().views.nothingSuch);
  }

  // osoba přetažená ze seznamu vlevo
  $effect(() => {
    const el = svg;
    if (!el) return;
    const drop = (e: CustomEvent<PersonDropDetail>) => {
      if (!data) return;
      const { id, clientX, clientY } = e.detail;
      const have = data.boxes.find((b) => b.person === id);
      if (have) {
        selection = new Set([have.key]);
        say(t().views.alreadyIn);
        return;
      }
      const [x, y] = toView(clientX, clientY);
      const key = newKey("b");
      commit({ ...data, boxes: [...data.boxes, { key, person: id, x: snap(x - BOX_W / 2), y: snap(y - BOX_H / 2) }] });
      selection = new Set([key]);
    };
    el.addEventListener("persondrop", drop);
    return () => el.removeEventListener("persondrop", drop);
  });

  /** Posune plochu, aby byl box na (x, y) vidět (když je mimo viditelnou část). */
  function reveal(x: number, y: number, w = BOX_W, h = BOX_H) {
    if (!svg) return;
    const rect = svg.getBoundingClientRect();
    const [l, tp] = [x * scale + tx, y * scale + ty];
    const margin = 24;
    if (l >= margin && tp >= margin && l + w * scale <= rect.width - margin && tp + h * scale <= rect.height - margin) return;
    tx = rect.width / 2 - (x + w / 2) * scale;
    ty = rect.height / 2 - (y + h / 2) * scale;
  }

  /** Místo plochy, kde uživatel otevřel místní nabídku (levý horní roh nového boxu). */
  function boxAt(clientX: number, clientY: number): [number, number] {
    const [x, y] = toView(clientX, clientY);
    // u okraje plochy se box posune dovnitř, aby byl celý vidět (jinak by ho
    // reveal přesunul doprostřed, daleko od místa kliknutí)
    const rect = svg!.getBoundingClientRect();
    const margin = 24;
    const [minX, minY] = toView(rect.left + margin, rect.top + margin);
    const [maxX, maxY] = toView(rect.right - margin, rect.bottom - margin);
    const clamp = (v: number, lo: number, hi: number) => (hi < lo ? v : Math.min(Math.max(v, lo), hi));
    return [clamp(x - BOX_W / 2, minX, maxX - BOX_W), clamp(y - BOX_H / 2, minY, maxY - BOX_H)];
  }

  // přidání osoby: na místo, kde byla otevřena místní nabídka, jinak doprostřed
  // viditelné části; když tam něco je, na nejbližší volné místo
  let picking = $state(false);
  let picked = $state<number | null>(null);
  let addAt: [number, number] | null = null;
  function startPicking(at: [number, number] | null = null) {
    addAt = at;
    picked = null;
    picking = true;
  }
  function addPicked() {
    if (!data || picked === null) return;
    const [x, y] = addAt ?? viewCenter();
    const [fx, fy] = nearestFreeSpot(x, y, data.boxes);
    const key = newKey("b");
    commit({ ...data, boxes: [...data.boxes, { key, person: picked, x: fx, y: fy }] });
    selection = new Set([key]);
    picking = false;
    picked = null;
    addAt = null;
    reveal(fx, fy);
  }

  /** Přidá k vybrané osobě její příbuzné, kteří v zobrazení ještě nejsou. */
  async function addRelatives(kind: "parents" | "partners" | "children" | "siblings") {
    if (!data || selectedBoxes.length !== 1) return;
    const box = selectedBoxes[0];
    const card = await invoke<PersonCard | null>("person_card", { id: box.person }).catch(() => null);
    if (!card || !data) return;
    const boxes = [...data.boxes];
    const added: string[] = [];
    const present = new Set(boxes.map((b) => b.person));
    const place = (person: number, x: number, y: number, dir: 1 | -1 = 1) => {
      if (present.has(person)) return;
      const [fx, fy] = freeSpot(x, y, boxes, dir);
      const key = newKey("b");
      boxes.push({ key, person, x: fx, y: fy });
      present.add(person);
      added.push(key);
    };
    const step = BOX_W + GAP_X;
    if (kind === "parents") {
      const f = card.parents[0];
      const py = box.y - BOX_H - GAP_Y;
      if (f?.father) place(f.father.id, box.x - step / 2, py, -1);
      if (f?.mother) place(f.mother.id, box.x + step / 2, py, 1);
    } else if (kind === "partners") {
      card.unions.forEach((u, i) => u.partner && place(u.partner.id, box.x + step * (i + 1), box.y));
    } else if (kind === "children") {
      const kids = card.unions.flatMap((u) => u.children);
      const x0 = box.x + step / 2 - (kids.length * step) / 2;
      kids.forEach((k, i) => place(k.id, x0 + i * step, box.y + BOX_H + GAP_Y));
    } else {
      for (const f of card.parents) for (const s of f.siblings) place(s.id, box.x + step, box.y);
    }
    if (!added.length) {
      const v = t().views;
      say({ parents: v.noMoreParents, partners: v.noMorePartners, children: v.noMoreChildren, siblings: v.noMoreSiblings }[kind]);
      return;
    }
    selection = new Set(added);
    commit({ ...data, boxes });
  }

  let sayTimer: ReturnType<typeof setTimeout> | undefined;
  function say(text: string) {
    message = text;
    clearTimeout(sayTimer);
    sayTimer = setTimeout(() => (message = ""), 3500);
  }

  // komentáře: okno uloží text při zavření (Zavřít, křížek, Esc, klik mimo okno),
  // prázdný text komentář smaže; vrátit jde tlačítkem Zpět
  let editingComment = $state<{ key: string | null; text: string } | null>(null);
  function saveComment() {
    if (!data || !editingComment) return;
    const { key, text } = editingComment;
    editingComment = null;
    if (key) {
      const c = data.comments.find((c) => c.key === key);
      if (!c || c.text === text) return;
      if (!text.trim()) {
        commit({ ...data, comments: data.comments.filter((x) => x.key !== key) });
        return;
      }
      c.text = text;
      commit();
    } else if (text.trim()) {
      const [cx, cy] = commentAt ?? viewCenter();
      commentAt = null;
      // komentář vedle boxů, ne přes ně
      const [x, y] = nearestFreeSpot(cx, cy, [...data.boxes, ...data.comments]);
      const k = newKey("c");
      commit({ ...data, comments: [...data.comments, { key: k, text, x, y }] });
      selection = new Set([k]);
    }
  }

  function setLines(lines: "square" | "straight") {
    if (!data || data.options.lines === lines) return;
    data.options.lines = lines;
    commit();
  }

  let printing = $state(false);

  // vlastní nabídka na pravém tlačítku
  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  function itemMenu(e: MouseEvent, key: string, person: number | null) {
    e.preventDefault();
    e.stopPropagation();
    if (!selection.has(key)) selection = new Set([key]);
    const one = selectedBoxes.length === 1;
    const items: MenuItem[] = [];
    if (person !== null) {
      items.push(
        { label: t().views.openCard, action: () => onopen(person) },
        { label: t().views.addParents, action: () => addRelatives("parents"), disabled: !one },
        { label: t().views.addPartners, action: () => addRelatives("partners"), disabled: !one },
        { label: t().views.addChildren, action: () => addRelatives("children"), disabled: !one },
        { label: t().views.addSiblings, action: () => addRelatives("siblings"), disabled: !one },
      );
    } else {
      const c = data?.comments.find((c) => c.key === key);
      if (c) items.push({ label: t().views.editComment, action: () => (editingComment = { key, text: c.text }) });
    }
    if (linkable.length === 2) for (const sh of SHAPES) items.push({ label: `${t().views.colorLine}: ${sh.label()}`, action: () => addLine(sh.id) });
    items.push({ label: t().views.removeFromView, action: removeSelected });
    menu = { x: e.clientX, y: e.clientY, items };
  }
  let commentAt: [number, number] | null = null;
  /** Označuje se výřez ke zkopírování (Kopírovat výřez…). */
  let cropping = $state(false);
  function backgroundMenu(e: MouseEvent) {
    e.preventDefault();
    // místo se převede na souřadnice plochy až při výběru položky: plocha se mezitím
    // mohla posunout (přizpůsobení oknu po načtení zobrazení)
    const [cx, cy] = [e.clientX, e.clientY];
    const at = () => boxAt(cx, cy);
    const empty = !layout?.nodes.length && !layout?.comments?.length;
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: t().views.addPerson, action: () => startPicking(at()) },
        {
          label: t().views.addComment,
          action: () => {
            commentAt = at();
            editingComment = { key: null, text: "" };
          },
        },
        { label: t().views.selectAll, action: selectAll },
        { label: t().views.fitWindow, action: fitAll },
        { label: imageTx().copyTree, action: () => void copyImage(() => treeSvg(layout!, { title: name })), disabled: empty, separator: true },
        { label: imageTx().copyCrop, action: () => (cropping = true), disabled: empty },
        { label: findTx().menu, shortcut: withKeys("{{Mod+F}}"), action: () => (finding = true), disabled: !layout?.nodes.length, separator: true },
        ...PICKS.filter((p) => p.id !== "all").map((p, i) => ({ label: `${t().views.pickVerb}: ${p.label}`, action: () => pick(p.id), separator: i === 0 })),
        ...(data
          ? [
              { label: `${t().views.linesVerb}: ${t().views.linesSquare}${data.options.lines === "square" ? " ✓" : ""}`, action: () => setLines("square"), separator: true },
              { label: `${t().views.linesVerb}: ${t().views.linesStraight}${data.options.lines === "straight" ? " ✓" : ""}`, action: () => setLines("straight") },
            ]
          : []),
      ],
    };
  }

  function onKey(e: KeyboardEvent) {
    if (!data || document.querySelector("[aria-modal]")) return;
    if ((e.target as HTMLElement).closest("input, textarea, select, [contenteditable]")) return;
    if ((e.key === "Delete" || e.key === "Backspace") && hasSelection) {
      e.preventDefault();
      removeSelected();
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "a") {
      e.preventDefault();
      selectAll();
    } else if (e.key === "Escape") {
      if (linkFrom !== null) stopLink();
      else selection = new Set();
    }
    else if (e.key.startsWith("Arrow") && hasSelection) {
      // posun vybraných boxů šipkami (s Shiftem o větší krok)
      e.preventDefault();
      if (!selectedBoxes.length && !selectedComments.length) return;
      const d = e.shiftKey ? 40 : 8;
      const [dx, dy] = { ArrowLeft: [-d, 0], ArrowRight: [d, 0], ArrowUp: [0, -d], ArrowDown: [0, d] }[e.key] ?? [0, 0];
      const moving = items().filter((it) => selection.has(it.key));
      // srovná se jen směr, kterým se posouvá, aby dítě nesjelo z čáry od rodičů
      let sx = dx ? snap(moving[0].x + dx) - moving[0].x : 0;
      const sy = dy ? snap(moving[0].y + dy) - moving[0].y : 0;
      if (dx) sx = stick(stickPoints(rawLayout?.childLines ?? [], (k) => selection.has(k)), sx, GRID / 2) ?? sx;
      for (const it of moving) {
        it.x += sx;
        it.y += sy;
      }
      clearTimeout(arrowTimer);
      arrowTimer = setTimeout(() => commit(), 400);
    }
  }
  let arrowTimer: ReturnType<typeof setTimeout> | undefined;
</script>

<svelte:window onkeydown={onKey} />

<div class="views" bind:this={root} data-escape-first={linkFrom !== null || hasSelection || undefined}>
  <div class="toolbar">
    <div class="seg" role="group" aria-label={t().tree.kind}>
      {#each KINDS as k (k.id)}
        <button data-mode={k.id} onclick={() => onautotree(k.id)}>{k.label()}</button>
      {/each}
    </div>
    <MyTrees
      {version}
      {current}
      onopen={(id) => (current = id)}
      onnew={() => (naming = { mode: "new", value: "" })}
      extra={current === null
        ? []
        : [
            { label: t().views.rename, action: () => (naming = { mode: "rename", value: name }), separator: true },
            { label: t().views.copy, action: () => (naming = { mode: "copy", value: t().views.copyName(name) }) },
            { label: t().views.delete, action: deleteView },
          ]}
    />
    {#if data}
      <button onclick={() => startPicking()}>{t().views.plusPerson}</button>
      <button onclick={() => (editingComment = { key: null, text: "" })}>{t().views.plusComment}</button>
    {/if}
    <span class="spacer"></span>
    {#if data}
      <button class="find-btn" onclick={() => (finding = true)} disabled={!layout?.nodes.length} title={withKeys(findTx().title)} data-tree-find-open><span aria-hidden="true">🔍</span> {findTx().button}</button>
      <button onclick={rearrange} disabled={(data.boxes.length ?? 0) < 2} title={t().views.rearrangeTitle}>{t().views.rearrange}</button>
      <SettingsButton />
      <button onclick={() => (printing = true)} disabled={!layout?.nodes.length && !layout?.comments?.length} data-tree-print>{t().views.printExport}</button>
    {/if}
    <button class="primary" onclick={() => onautotree()} title={t().views.doneTitle}>{t().common.done}</button>
  </div>

  {#if data}
    <div class="body">
    <div class="plane" bind:this={plane} bind:clientWidth={planeW}>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <svg
      bind:this={svg}
      onwheelcapture={() => flight?.stop()}
      onpointerdowncapture={() => flight?.stop()}
      onwheel={onWheel}
      onpointerdown={onBackgroundDown}
      onpointermove={onMove}
      onpointerup={onUp}
      onpointercancel={onUp}
      oncontextmenu={backgroundMenu}
      class:dragging={drag?.moved}
      style={treeFontStyle(boxStyle.font)}
      data-ready={readyFor !== null && readyFor === current && !fitPending ? "1" : undefined}
    >
      {#if layout}
        <g transform="translate({tx} {ty}) scale({scale})">
          {#each layout.edges as e (e.key)}
            <path d={e.d} class="edge" class:union={e.union} class:manual={!!e.line} class:selected={!!e.line && selection.has(e.line)} style:stroke={e.color ?? e.tone} stroke-dasharray={e.dash} />
          {/each}
          {#each layout.edges as e (e.key)}
            {#if e.line}
              {@const key = e.line}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <path d={e.d} class="hit" onpointerdown={(ev) => onLineDown(ev, key)} oncontextmenu={(ev) => itemMenu(ev, key, null)} />
            {/if}
          {/each}
          {#each layout.edges as e (e.key)}
            {#if e.label?.length && e.mid}
              {#each e.label as line, i}
                {#if line}
                  {@const at = labelSpot({ ...e, mid: e.mid }, i, !e.depthwise, BADGE_R)}
                  <rect class="label-bg" x={at.x - at.w / 2} y={at.y - 10} width={at.w} height="13" />
                  <text class="label" x={at.x} y={at.y}>{line}</text>
                {/if}
              {/each}
            {/if}
            {#if e.badge && e.mid}
              <g class="union-badge" transform="translate({e.mid[0]} {e.mid[1]})" data-union={e.badge}>
                <circle r={BADGE_R} fill={e.tone} />
                <text y="3.5">{e.badge}</text>
              </g>
            {/if}
          {/each}
          {#each layout.edges as e (e.key)}
            {#if e.bend}
              {@const h = e.bend}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <circle
                class="bend {h.axis}"
                class:moved={data.bends?.[h.key] !== undefined}
                cx={h.x}
                cy={h.y}
                r="5"
                onpointerdown={(ev) => onBendDown(ev, h)}
                ondblclick={() => resetBend(h.key)}
              >
                <title>{h.key.startsWith(MANUAL_BEND) ? t().views.lineBendTitle : t().views.lineBendResetTitle}</title>
              </circle>
            {/if}
          {/each}
          {#each data.comments as c (c.key)}
            {@const lc = layoutComment(c)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <g
              class="comment"
              class:selected={selection.has(c.key)}
              transform="translate({c.x} {c.y})"
              role="button"
              tabindex="-1"
              onpointerdown={(e) => onItemDown(e, c.key)}
              ondblclick={() => (editingComment = { key: c.key, text: c.text })}
              oncontextmenu={(e) => itemMenu(e, c.key, null)}
            >
              <rect width={lc.w} height={lc.h} rx="4" style:fill={c.color || "#fffbd6"} />
              {#each lc.lines as line, i}
                <text x="10" y={22 + i * 16}>{line}</text>
              {/each}
            </g>
          {/each}
          {#each layout.nodes as n (n.key)}
            <g
              class="node {n.person.sex}"
              class:selected={selection.has(n.key)}
              class:colored={!!n.color}
              class:flash={flash === n.key}
              transform="translate({n.x} {n.y})"
              role="button"
              tabindex="-1"
              onpointerdown={(e) => onItemDown(e, n.key)}
              ondblclick={() => onopen(n.person.id)}
              oncontextmenu={(e) => itemMenu(e, n.key, n.person.id)}
            >
              <TreeBox node={n} w={n.w ?? BOX_W} h={BOX_H} photo={layout.photo} portraitTop={layout.portraitTop} portraitShape={layout.portraitShape} tip={!drag?.moved} clipId="vclip-{n.key}" />
            </g>
          {/each}
          {#if drag?.kind === "select" && drag.moved}
            <rect
              class="band"
              x={Math.min(drag.x0, drag.x1)}
              y={Math.min(drag.y0, drag.y1)}
              width={Math.abs(drag.x1 - drag.x0)}
              height={Math.abs(drag.y1 - drag.y0)}
            />
          {/if}
        </g>
      {/if}
    </svg>
    {#if floating && !drag}
      <div class="float-bar" bind:clientWidth={floatW} style:left="{floating.left}px" style:top="{floating.top}px" role="toolbar" aria-label={t().views.addToSelected}>
        {#if floating.single}
          {#each RELATIVES as r (r.kind)}
            <button onclick={() => addRelatives(r.kind)} title="{t().views.addToSelected} {r.label()}">+ {r.label()}</button>
          {/each}
          <span class="sep"></span>
        {/if}
        <div class="menu-wrap">
          <button onclick={() => (colorMenu = !colorMenu)} aria-expanded={colorMenu}>{t().views.color}</button>
          {#if colorMenu && hasSelection}
            <div class="menu colors">
              {#if selectedBoxes.length || selectedComments.length}
                <span class="part">{t().views.colorBackground}</span>
                {#each COLORS as c (c.value)}
                  <button class="swatch" style:background={c.value || "var(--panel)"} title={c.label} aria-label={c.label} onclick={() => setColor("background", c.value)}></button>
                {/each}
              {/if}
              {#if selectedBoxes.length}
                <span class="part">{t().views.colorBorder}</span>
                {#each INKS as c (c.value)}
                  <button class="swatch ring" style:border-color={c.value || "var(--border-strong)"} title={c.label} aria-label="{t().views.colorBorder}: {c.label}" onclick={() => setColor("border", c.value)}></button>
                {/each}
                <span class="part">{t().views.colorText}</span>
                {#each INKS as c (c.value)}
                  <button class="swatch ink" style:color={c.value || "var(--text)"} title={c.label} aria-label="{t().views.colorText}: {c.label}" onclick={() => setColor("ink", c.value)}>A</button>
                {/each}
                <span class="part"></span>
                <button class="swatch" class:on={selectedBoxes.every((b) => b.bold)} title={t().views.bold} aria-label={t().views.bold} onclick={() => toggleFont("bold")}><b>B</b></button>
                <button class="swatch" class:on={selectedBoxes.every((b) => b.italic)} title={t().views.italic} aria-label={t().views.italic} onclick={() => toggleFont("italic")}><i>I</i></button>
              {/if}
              {#if selectedLines.length}
                <span class="part">{t().views.colorLine}</span>
                {#each INKS as c (c.value)}
                  <button class="swatch line" style:--ink={c.value || "var(--muted)"} title={c.label} aria-label="{t().views.colorLine}: {c.label}" onclick={() => setColor("line", c.value)}></button>
                {/each}
              {/if}
            </div>
          {/if}
        </div>
        {#if linkable.length === 1}
          <button onclick={startLink}>{t().views.linkStart}</button>
        {:else if linkable.length === 2}
          <div class="menu-wrap">
            <button onclick={() => (lineMenu = !lineMenu)} aria-expanded={lineMenu} title={t().views.lineTitle}>{t().views.linkTwo}</button>
            {#if lineMenu}
              <div class="menu list" role="menu">
                {#each SHAPES as sh (sh.id)}
                  <button role="menuitem" onclick={() => addLine(sh.id)}>{sh.label()}</button>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
        <span class="sep"></span>
        <button onclick={removeSelected} title={t().views.removeTitle}>{t().views.remove}</button>
      </div>
    {/if}
    {#if !data.boxes.length && !data.comments.length}
      <div class="empty-view">
        <p>{t().views.emptyHint}</p>
        <button class="primary" onclick={() => startPicking()}>{t().views.plusPerson}</button>
      </div>
    {/if}
    {#if finding && layout}<TreeFind nodes={layout.nodes} onpick={focusNode} onclose={() => (finding = false)} />{/if}
    <ZoomCorner {scale} onzoom={zoomCenter} onreset={() => zoomCenter(1 / scale)} onfit={fitAll} help={t().views.help} tip="view" />
    <FullTreeButton />
    {#if cropping && layout && svg}
      <CropPicker area={svg} view={{ tx, ty, scale }} onwheel={onWheel} onclose={() => (cropping = false)} oncrop={(crop) => void copyImage(() => treeSvg(layout!, { crop }))} />
    {/if}
    {#if message}<div class="hint"><strong>{message}</strong></div>{/if}
    </div>
    {#if settingsPanel.open}
      <SettingsPanel>
        <p class="scope">{t().boxStyle.scopeView}</p>
        {#key current}
          <h3>{settingsTx().inBoxes}</h3>
          <BoxContent style={boxStyle} onchange={changeStyle} store="view" onedit={() => (editingContent = true)} />
          <h3>{t().tree.sectionLayout}</h3>
          <label>{t().tree.connectors}
            <select value={data.options.lines} data-option="connectors" onchange={(e) => setLines(e.currentTarget.value as "square" | "straight")}>
              <option value="square">{t().views.linesSquare}</option>
              <option value="straight">{t().views.linesStraight}</option>
            </select>
          </label>
          <h3>{t().tree.look}</h3>
          <BoxLook style={boxStyle} onchange={changeStyle} />
        {/key}
        <h3>{t().boxStyle.defaultLook}</h3>
        {#if defaultLook}
          <p class="same">{t().boxStyle.sameAsDefault}</p>
        {:else}
          <button class="row-button" data-take-default onclick={() => setStyle(treeStyle())} title={t().boxStyle.takeDefaultTitle}>{t().boxStyle.takeDefault}</button>
          <button class="row-button" data-make-default onclick={() => setTreeStyle(canonical(boxStyle))} title={t().boxStyle.makeDefaultTitle}>{t().boxStyle.makeDefault}</button>
        {/if}
      </SettingsPanel>
    {/if}
    </div>
  {:else}
    <div class="empty">
      <p>{t().views.intro}</p>
      <p class="muted">{t().views.introHint}</p>
      <button class="primary" onclick={() => (naming = { mode: "new", value: "" })}>{t().views.newView}</button>
    </div>
  {/if}
</div>

{#if menu}<ContextMenu {...menu} onclose={() => (menu = null)} />{/if}

{#if editingContent}
  <BoxStyleDialog style={boxStyle} note={t().boxStyle.scopeView} onapply={applyStyle} onclose={() => (editingContent = false)} />
{/if}

{#if printing && layout}
  <PrintDialog {layout} defaultTitle={name} onclose={() => (printing = false)} />
{/if}

{#if naming}
  <Modal
    title={naming.mode === "new" ? t().views.newTitle : naming.mode === "copy" ? t().views.copyTitle : t().views.renameTitle}
    onclose={() => (naming = null)}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        confirmName();
      }}
    >
      <!-- svelte-ignore a11y_autofocus -->
      <input class="wide" bind:value={naming.value} placeholder={t().views.namePlaceholder} autofocus />
    </form>
    {#snippet footer()}
      <button onclick={() => (naming = null)}>{t().common.cancel}</button>
      <button class="primary" onclick={confirmName}>{naming?.mode === "rename" ? t().views.renameButton : t().views.create}</button>
    {/snippet}
  </Modal>
{/if}

{#if picking}
  <Modal title={t().views.addPersonTitle} onclose={() => (picking = false)}>
    <PersonPicker {people} exclude={[...inView]} bind:selected={picked} onpick={addPicked} />
    {#snippet footer()}
      <button onclick={() => (picking = false)}>{t().common.cancel}</button>
      <button class="primary" onclick={addPicked} disabled={picked === null}>{t().common.add}</button>
    {/snippet}
  </Modal>
{/if}

{#if editingComment}
  <Modal title={editingComment.key ? t().views.editComment : t().views.newComment} onclose={saveComment}>
    <!-- svelte-ignore a11y_autofocus -->
    <textarea class="wide" rows="6" bind:value={editingComment.text} placeholder={t().views.commentPlaceholder} autofocus></textarea>
    {#snippet footer()}
      <button class="primary" onclick={saveComment}>{t().common.close}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .views { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .body { flex: 1; min-height: 0; display: flex; }
  .plane { position: relative; flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
  .scope, .same { margin: 0; color: var(--muted); font-size: 0.82rem; }
  .toolbar { display: flex; align-items: center; gap: 0.5rem; padding: 0.5rem 0.75rem; border-bottom: 1px solid var(--border); background: var(--panel); flex-wrap: wrap; }
  .seg { display: inline-flex; flex-wrap: wrap; padding: 2px; gap: 2px; border-radius: calc(var(--radius) + 2px); background: var(--panel-2); border: 1px solid var(--border); }
  .seg button { border-color: transparent; background: transparent; padding: 0.25rem 0.5rem; }
  .seg button:hover { background: var(--panel); }
  .spacer { flex: 1; }
  .sep { width: 1px; align-self: stretch; background: var(--border); margin: 0 0.25rem; }
  .muted { color: var(--muted); }
  .menu-wrap { position: relative; }
  .menu { position: absolute; top: 110%; left: 0; /* nad plovoucí lištou a lupou */ z-index: 20; display: grid; grid-template-columns: repeat(4, 1.8rem); gap: 0.3rem; padding: 0.4rem; background: var(--panel); border: 1px solid var(--border); border-radius: 0.4rem; box-shadow: 0 0.4rem 1rem rgb(0 0 0 / 0.15); }
  .menu.list { display: flex; flex-direction: column; gap: 0; padding: 0.25rem; min-width: 10rem; }
  .menu.list button { border: none; background: transparent; text-align: left; padding: 0.3rem 0.6rem; border-radius: 0.3rem; }
  .menu.list button:hover { background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .swatch { width: 1.8rem; height: 1.8rem; padding: 0; border-radius: 0.3rem; }
  svg { flex: 1; width: 100%; min-height: 0; cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; background: var(--bg, transparent); }
  svg.dragging { cursor: grabbing; }
  .find-btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  /* box nalezený hledáním ve stromu krátce zabliká */
  .node.flash :global(.box) { animation: find-flash 0.45s ease-in-out 4; }
  @keyframes find-flash {
    0%, 100% { stroke: var(--accent); stroke-width: 2.5; }
    50% { stroke: var(--accent); stroke-width: 7; }
  }
  .bend { fill: var(--panel, #fff); stroke: var(--muted, #888); stroke-width: 1.5; opacity: 0.35; transition: opacity 0.15s; }
  .bend.x { cursor: ew-resize; }
  .bend.y { cursor: ns-resize; }
  .bend.moved { stroke: var(--accent, #2a6fdb); }
  svg:hover .bend, .bend.moved { opacity: 1; }
  .edge { fill: none; stroke: var(--muted); stroke-width: 1.5; opacity: 0.8; }
  .union-badge circle { stroke: var(--canvas, #fff); stroke-width: 1.5; }
  .union-badge text { font-size: 10px; font-weight: bold; fill: #fff; text-anchor: middle; pointer-events: none; }
  .edge.manual { opacity: 1; stroke: var(--ink); }
  .edge.selected { stroke-dasharray: 2 3; stroke-width: 2.5; }
  .hit { fill: none; stroke: transparent; stroke-width: 10; cursor: pointer; pointer-events: stroke; }
  .menu.colors { grid-template-columns: repeat(8, 1.8rem); }
  .menu .part { grid-column: 1 / -1; font-size: 0.75rem; color: var(--muted); }
  .menu .part:empty { display: none; }
  .swatch.ring { background: var(--panel); border: 3px solid; }
  .swatch.ink { background: var(--panel); font-weight: 700; }
  .swatch.line { background: linear-gradient(135deg, transparent 45%, var(--ink) 45%, var(--ink) 55%, transparent 55%), var(--panel); }
  .swatch.on { outline: 2px solid var(--accent); }
  .node, .comment { cursor: move; }
  text { fill: currentColor; font-size: 13px; }
  .comment.selected rect { stroke: var(--accent); stroke-width: 2.5; }
  .comment rect { stroke: #d9c98a; stroke-width: 1; }
  .label { font-size: 10.5px; fill: var(--muted); text-anchor: middle; }
  .label-bg { fill: var(--bg, var(--panel)); }
  .comment text { fill: #33363b; font-size: 12.5px; }
  .band { fill: color-mix(in srgb, var(--accent) 12%, transparent); stroke: var(--accent); stroke-dasharray: 4 3; }
  .float-bar {
    position: absolute; z-index: 5; display: flex; align-items: center; gap: 2px; padding: 3px;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow);
    font-size: 0.85rem; white-space: nowrap;
  }
  .float-bar button { border-color: transparent; background: transparent; padding: 0.15rem 0.5rem; }
  .float-bar button:hover { background: var(--panel-2); }
  .float-bar .sep { width: 1px; align-self: stretch; margin: 0.15rem; background: var(--border); }
  .empty-view {
    position: absolute; left: 50%; top: 45%; transform: translate(-50%, -50%); z-index: 4;
    max-width: 24rem; text-align: center; padding: 1rem 1.25rem;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow);
  }
  .empty-view p { margin: 0 0 0.75rem; color: var(--muted); }
  /* přetažení osoby ze seznamu projde bublinou až na plochu */
  .empty-view { pointer-events: none; }
  .empty-view button { pointer-events: auto; }
  .hint { font-size: 0.8rem; color: var(--muted); padding: 0.3rem 0.75rem; border-top: 1px solid var(--border); background: var(--panel); }
  .hint strong { color: inherit; font-weight: 600; }
  .empty { margin: 4rem auto; max-width: 32rem; text-align: center; }
  .wide { width: 100%; box-sizing: border-box; }
</style>
