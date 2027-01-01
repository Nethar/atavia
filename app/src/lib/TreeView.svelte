<script lang="ts">
  import { untrack } from "svelte";
  import { t } from "$lib/i18n";
  // Interaktivní strom: posun tažením nebo dvěma prsty, zoom kolečkem s Ctrl/⌘
  // nebo gestem, klik na osobu ji vybere, dvojklik otevře její kartu.
  import { invoke } from "@tauri-apps/api/core";
  import {
    BADGE_R,
    BOX_H,
    BOX_W,
    handles,
    layoutFamily,
    layoutTree,
    layoutWideFamily,
    withoutSpareLines,
    type Ancestry,
    mergeGraphs,
    type Connectors,
    type NodeBox,
    type Orientation,
    type TreeLine,
    years,
    UNKNOWN_FATHER,
    UNKNOWN_PARTNER,
  } from "./treeLayout";
  import PrintDialog from "./PrintDialog.svelte";
  import ContextMenu, { type MenuItem } from "./ContextMenu.svelte";
  import type { Citation, Edited, PersonRef, PersonSummary, TreeGraph } from "./types";
  import { viewFromLayout, type ViewData } from "./viewLayout";
  import TreeBox from "./TreeBox.svelte";
  import BoxStyleDialog from "./BoxStyleDialog.svelte";
  import Scrollbars, { SCROLL_PAD } from "./tree/Scrollbars.svelte";
  import ZoomCorner from "./tree/ZoomCorner.svelte";
  import FullTreeButton from "./features/full-tree/OpenButton.svelte";
  import { keepViewInFull } from "./features/full-tree/state.svelte";
  import { withKeys } from "./keys";
  import { personClicked } from "./doubleClick";
  import TreeFromHere from "./tree/TreeFromHere.svelte";
  import StepDown, { type Side, type StepDownInfo } from "./tree/StepDown.svelte";
  import TreeFind from "./features/tree-find/TreeFind.svelte";
  import { copyImage } from "./features/tree-image/copy";
  import CropPicker from "./features/tree-image/CropPicker.svelte";
  import { tx as imageTx } from "./features/tree-image/texts";
  import { treeSvg } from "./treeSvg";
  import { findShortcut, viewOf } from "./features/tree-find/find";
  import { tx as findTx } from "./features/tree-find/texts";
  import UnionEdit from "./tree/UnionEdit.svelte";
  import EventsEdit from "./tree/EventsEdit.svelte";
  import TreeAdd from "./tree/TreeAdd.svelte";
  import { changeTreeStyle, setTreeStyle, treeStyle } from "./tree/treeStyle.svelte";
  import MyTrees from "./tree/MyTrees.svelte";
  import GenStepper from "./tree/GenStepper.svelte";
  import { ALL_GENERATIONS, BLANK_GENERATIONS, generationRange, type TreeDepth } from "./tree/generations";
  import { fly, NORMAL, openingView, revealView, wholeView, type Flight, type Insets, type Rect, type View } from "./tree/camera";
  import { wheelPan } from "./tree/wheel";
  import SettingsButton from "./tree/SettingsButton.svelte";
  import PrintButton from "./tree/PrintButton.svelte";
  import { WORDS } from "./tree/toolbar";
  import SettingsPanel from "./tree/SettingsPanel.svelte";
  import BoxContent from "./features/tree-settings/BoxContent.svelte";
  import BoxLook from "./features/tree-settings/BoxLook.svelte";
  import { tx as settingsTx } from "./features/tree-settings/texts";
  import EvidenceButton from "./features/evidence/ToggleButton.svelte";
  import { settingsPanel } from "./tree/settingsPanelState.svelte";
  import { treeRequest } from "./tree/treeRequest.svelte";
  import type { AddAction } from "./addRelative";
  import { eventLabel } from "./labels";
  import FactRowView from "./features/evidence/FactRow.svelte";
  import EvidenceLegend from "./features/evidence/Legend.svelte";
  import { EXTRAS, ROW_H, type Extra as FactExtra } from "./features/evidence/rows";
  import { emptyEvidence, evidenceGeometry, evidenceStyle, evidenceWidths, loadEvidence, withEvidence, type Evidence, type FactTarget } from "./features/evidence/evidence";
  import { tx as evidenceTx } from "./features/evidence/texts";
  import { openRecord, realSource, sourceLabel } from "./features/sources/state.svelte";
  import { tx as sourcesTx } from "./features/sources/texts";
  import FanChart from "./features/fan-chart/FanChart.svelte";
  import { tx as fanTx } from "./features/fan-chart/texts";
  import {
    boxSize,
    decorate,
    emptyDetails,
    loadDetails,
    needsDetails,
    labelChars,
    labelSpot,
    weddingShown,
    unionGap,
    unionLines,
    autoWidths,
    type BoxStyle,
    type Details,
    textWidth,
  } from "./boxStyle";
  import { treeFontStyle } from "./features/tree-font/fonts.svelte";

  let {
    root,
    marked = null,
    home = null,
    version = 0,
    onmark,
    onselect,
    onopen,
    onsaveview,
    onopenview,
    onnewview,
    people,
    customLabels = [],
    onedited,
    onerror,
    personItems,
  }: {
    root: number;
    /** Mění se po úpravě rodokmenu, aby se strom načetl znovu. */
    version?: number;
    /** Vybraná osoba (rámeček); strom může být od jiné. */
    marked?: number | null;
    /** Domovská osoba: skok o generaci dolů vede přednostně k ní. */
    home?: number | null;
    /** Klik na osobu: vybere ji a strom nechá stát. */
    onmark: (id: number) => void;
    /** Přestaví strom na osobu. */
    onselect: (id: number) => void;
    /** Otevře kartu; strom zůstane od osoby `keep` (bez udání od té, od které je teď). */
    onopen: (id: number, keep?: number) => void;
    /** Uloží strom, jak je právě rozvinutý, jako zobrazení k úpravám. */
    onsaveview?: (data: ViewData, name: string) => void;
    /** „Moje stromy ▾“: otevře ručně upravený strom, nebo založí prázdný. */
    onopenview?: (id: number) => void;
    onnewview?: () => void;
    /** Pro přidávání příbuzných přímo ve stromu (bez nich strom jen ukazuje). */
    people?: PersonSummary[];
    customLabels?: string[];
    onedited?: (edited: Edited<unknown>) => void;
    onerror?: (message: string) => void;
    /** Další položky nabídky pravého tlačítka na osobě: domovská osoba a smazání. */
    personItems?: (id: number) => MenuItem[];
  } = $props();

  /** Přidávání příbuzného ze stromu: komu a koho. */
  let adding = $state<{ id: number; action: AddAction } | null>(null);
  /** Svazek otevřený kliknutím na svatbu. */
  let editingUnion = $state<{ family: number; people: number[] } | null>(null);
  /** Události osoby otevřené kliknutím na barevný řádek. */
  let editingEvents = $state<{ person: number; kinds: string[] } | null>(null);
  // box pod myší: i jiné osobě než hlavní jde přidat příbuzného kolečky „+“
  let hovered = $state<string | null>(null);
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  function hoverOn(key: string) {
    clearTimeout(hoverTimer);
    hovered = key;
  }
  function hoverOff() {
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => (hovered = null), 250);
  }
  const canAdd = $derived(!!(people && onedited && onerror));

  /** Druhy stromů z Ancestry 1. */
  type Mode = "relatives" | "family" | "ancestors" | "agnatic" | "cognatic" | "descendants" | "fan";
  type ModeInfo = { id: Mode; label: string; title: string };
  const mode_ = (id: Mode, label: () => string, title: () => string): ModeInfo => ({
    id,
    get label() { return label(); },
    get title() { return title(); },
  });
  const MODES: ModeInfo[] = [
    mode_("family", () => t().tree.modeFamily, () => t().tree.modeFamilyTitle),
    mode_("relatives", () => t().tree.modeRelatives, () => t().tree.modeRelativesTitle),
    mode_("ancestors", () => t().tree.modeAncestors, () => t().tree.modeAncestorsTitle),
    mode_("agnatic", () => t().tree.modeAgnatic, () => t().tree.modeAgnaticTitle),
    mode_("cognatic", () => t().tree.modeCognatic, () => t().tree.modeCognaticTitle),
    mode_("descendants", () => t().tree.modeDescendants, () => t().tree.modeDescendantsTitle),
    // vějířový graf má vlastní součást (features/fan-chart), strom ji jen ukáže
    mode_("fan", () => fanTx().mode, () => fanTx().modeTitle),
  ];
  const info = (id: Mode) => MODES.find((m) => m.id === id)!;
  /** Předci mají tři podoby (všichni, po meči, po přeslici) pod jedním tlačítkem „Předci ▾“. */
  const ANCESTORS: Mode[] = ["ancestors", "agnatic", "cognatic"];
  /** Přepínač: Rodina · Příbuzenstvo · Předci ▾ · Potomci · Vějíř. */
  const SWITCH: Mode[] = ["family", "relatives", "ancestors", "descendants", "fan"];
  // vzhled stromu si okno pamatuje
  const look = JSON.parse(localStorage.getItem("treeLook") ?? "{}");
  let mode = $state<Mode>(MODES.some((m) => m.id === look.mode) ? look.mode : "relatives");
  /** Naposledy zvolená podoba předků, na kterou přepne tlačítko „Předci“. */
  let ancestorsMode = $state<Mode>(ANCESTORS.includes(look.mode) ? look.mode : "ancestors");
  $effect(() => {
    if (ANCESTORS.includes(mode)) ancestorsMode = mode;
  });
  let orientation = $state<Orientation>(look.orientation === "horizontal" ? "horizontal" : "vertical");
  let connectors = $state<Connectors>(look.connectors === "slanted" ? "slanted" : "square");
  /**
   * Směr generací zvlášť pro každý druh stromu a otočení (klíč „druh|otočení“): starší vlevo/nahoře
   * („first“) nebo vpravo/dole („last“). Dokud ho uživatel nezmění, platí výchozí směr druhu.
   */
  type Older = "first" | "last";
  let olderBy = $state<Record<string, Older>>(
    look.olderBy && typeof look.olderBy === "object"
      ? Object.fromEntries(Object.entries(look.olderBy).filter(([, v]) => v === "first" || v === "last")) as Record<string, Older>
      : {},
  );
  /** Potomci: partner pod osobou (jako „Rozrod rodu“ v Ancestry 1), jinak vedle ní. */
  let partnerBelow = $state(look.partnerBelow === true);
  /** Předci: místo i pro neznámé předky (pravidelný vývod na vpisování), výchozí vypnuto. */
  let blanksOn = $state(look.blanks === true);
  /** Druhy stromu, které umějí barvy podle toho, co je doložené zápisem; každý si volbu pamatuje, výchozí vypnuto. */
  const FACT_MODES: Mode[] = ["family", "relatives", "ancestors", "descendants"];
  let factModes = $state<Mode[]>(Array.isArray(look.evidenceModes) ? FACT_MODES.filter((m) => look.evidenceModes.includes(m)) : look.evidence === true ? ["ancestors"] : []);
  const hasFacts = $derived(FACT_MODES.includes(mode));
  const setFacts = (on: boolean) => (factModes = on ? [...factModes.filter((m) => m !== mode), mode] : factModes.filter((m) => m !== mode));
  /** Bydliště a povolání pod úmrtím ve volbě „Co je doložené“, výchozí vypnuto. */
  let extrasOn = $state<FactExtra[]>(EXTRAS.filter((k) => Array.isArray(look.evidenceExtras) && look.evidenceExtras.includes(k)));
  /** Předci a příbuzenstvo: partneři vedle sebe (výchozí), dítě pod středem rodičů, nebo co nejužší strom. */
  const ANCESTRY: Ancestry[] = ["couples", "centered", "compact"];
  let ancestry = $state<Ancestry>(ANCESTRY.includes(look.ancestry) ? look.ancestry : "couples");
  /** Rodina: i prarodiče, strýcové, tety, bratranci a sestřenice, výchozí vypnuto. */
  let wideFamily = $state(look.wideFamily === true);
  /** Rodina, příbuzenstvo a potomci: i adoptivní, nevlastní a svěřené děti, výchozí zapnuto. */
  let otherChildren = $state(look.otherChildren !== false);
  $effect(() => {
    localStorage.setItem("treeLook", JSON.stringify({ mode, orientation, connectors, partnerBelow, blanks: blanksOn, evidence: factModes.includes("ancestors"), evidenceModes: factModes, evidenceExtras: extrasOn, ancestry, coupleLines, wideFamily, otherChildren, olderBy }));
  });
  /** Šikmé spojnice: čárkovaná čára i mezi partnery, od kterých vede k dítěti čára od každého zvlášť. */
  let coupleLines = $state(look.coupleLines !== false);
  let siblings = $state(true);
  const isFamily = $derived(mode === "family");
  const isFan = $derived(mode === "fan");
  const showUp = $derived(mode !== "descendants" && !isFamily);
  const showDown = $derived(mode === "relatives" || mode === "descendants");
  const below = $derived(mode === "descendants" && partnerBelow);
  /**
   * Výchozí směr druhu: vývod na šířku začíná vlevo osobou a předci pokračují doprava,
   * ostatní stromy mají starší vlevo a na výšku nahoře.
   */
  const defaultOlder = (m: Mode, o: Orientation): Older => (o === "horizontal" && ANCESTORS.includes(m) ? "last" : "first");
  const older = $derived<Older>(olderBy[`${mode}|${orientation}`] ?? defaultOlder(mode, orientation));
  function setOlder(value: Older) {
    olderBy = { ...olderBy, [`${mode}|${orientation}`]: value };
  }
  /** Obrácený směr generací (starší vpravo nebo dole). */
  const flip = $derived(older === "last");
  /** Strom na výšku se staršími dole: přidání rodiče je pod boxem, dítěte nad ním. */
  const upsideDown = $derived(flip && orientation === "vertical");
  const line = $derived<TreeLine>(mode === "agnatic" ? "agnatic" : mode === "cognatic" ? "cognatic" : "all");
  let up = $state(4);
  let down = $state(3);
  let graph = $state<TreeGraph | null>(null);

  /** Strom „Rodina“: zobrazený svazek a svazky osoby na výběr. */
  type UnionChoice = { id: number; partner: PersonRef | null };
  type FamilyTree = { graph: TreeGraph; family: number | null; unions: UnionChoice[] };
  let family = $state<number | null>(null);
  let familyShown = $state<number | null>(null);
  let unions = $state<UnionChoice[]>([]);
  let familyRoot = -1;
  let collapsedUp = $state(new Set<number>());
  let collapsedDown = $state(new Set<number>());

  /** Větve rozbalené za hranici počtu generací (dočtou se zvlášť a sloučí). */
  type Extra = { id: number; dir: "up" | "down" };
  let extras: Extra[] = [];
  let lastKey = "";
  let lastViewKey = "";

  /** Kolik generací předků a potomků má osoba v tomto druhu stromu zapsaných. */
  let depth = $state<TreeDepth | null>(null);
  $effect(() => {
    if (isFamily || isFan) return;
    void version;
    const args = { root, options: { siblings: mode === "relatives" && siblings, line, own_children_only: showDown && !otherChildren } };
    let current = true;
    invoke<TreeDepth>("tree_depth", args)
      .then((d) => {
        if (current) depth = d;
      })
      .catch(() => {});
    return () => (current = false);
  });
  const withBlanks = $derived(mode === "ancestors" && blanksOn);
  const upRange = $derived(generationRange(up, depth?.up ?? null, 1, withBlanks ? BLANK_GENERATIONS : 0));
  const downRange = $derived(generationRange(down, depth?.down ?? null));
  /** Změní počet generací; přibude-li jich, pohled se oddálí, aby byly vidět. */
  function setUp(value: number) {
    if (value > up) startReveal();
    up = value;
  }
  function setDown(value: number) {
    if (value > down) startReveal();
    down = value;
  }

  // ---- skok o generaci dolů (strom předků) ----
  /** Od koho byl strom předtím: skok dolů nabídne cestu zpátky (jádro z toho nechá jen platné). */
  let trail: number[] = [];
  let trailRoot: number | null = null;
  let stepInfo = $state<(StepDownInfo & { root: number }) | null>(null);
  $effect(() => {
    const id = root;
    void version;
    void home;
    if (trailRoot !== null && trailRoot !== id) trail = [...trail, trailRoot];
    trailRoot = id;
    let current = true;
    invoke<StepDownInfo>("tree_step_down", { root: id, trail, line })
      .then((s) => {
        if (!current) return;
        trail = s.from === null ? [] : [s.from];
        stepInfo = { ...s, root: id };
      })
      .catch(() => {});
    return () => (current = false);
  });
  /** Probíhající skok: na koho, od koho a kde na obrazovce byl střed boxu hlavní osoby. */
  let stepping: { to: number; from: number; sx: number; sy: number } | null = null;
  function stepDown(id: number) {
    const r = layout?.nodes.find((n) => n.root);
    if (!r) return;
    stopFlight();
    stepping = { to: id, from: root, sx: tx + (r.x + (r.w ?? boxW) / 2) * scale, sy: ty + (r.y + boxH / 2) * scale };
    // o generaci víc, aby ve stromu zůstali všichni, kdo v něm jsou
    if (up < ALL_GENERATIONS) up = upRange.shown + 1;
    onselect(id);
  }

  function fetchGraph(id: number, gUp: number, gDown: number, sib: boolean) {
    return invoke<TreeGraph | null>("tree_graph", { root: id, up: gUp, down: gDown, options: { siblings: sib, line, own_children_only: !otherChildren } });
  }
  function fetchExtra(e: Extra) {
    return fetchGraph(e.id, e.dir === "up" ? Math.max(up, 1) : 0, e.dir === "down" ? Math.max(down, 1) : 0, false);
  }

  $effect(() => {
    if (!isFamily) return;
    const id = root;
    void version;
    if (id !== familyRoot) {
      familyRoot = id;
      family = null;
      fitPending = true;
    }
    const want = family;
    const wide = wideFamily;
    const ownChildrenOnly = !otherChildren;
    invoke<FamilyTree | null>("family_tree", { person: id, family: want, wide, ownChildrenOnly }).then((t) => {
      if (root !== id || !isFamily || family !== want || wideFamily !== wide || otherChildren === ownChildrenOnly) return;
      graph = t?.graph ?? null;
      familyShown = t?.family ?? null;
      unions = t?.unions ?? [];
    });
  });

  $effect(() => {
    if (isFamily || isFan) {
      lastKey = "";
      return;
    }
    const args = {
      root,
      up: showUp ? up : 0,
      down: showDown ? down : 0,
      siblings: mode === "relatives" && siblings,
      line,
      otherChildren: showDown ? otherChildren : true,
    };
    void version;
    const key = JSON.stringify(args);
    const changed = key !== lastKey;
    if (changed) {
      lastKey = key;
      // po skoku o generaci dolů zůstanou větve rozbalené a sbalené tak, jak byly
      if (stepping?.to !== args.root) {
        extras = [];
        collapsedUp = new Set();
        collapsedDown = new Set();
      }
    }
    const ex = [...extras];
    Promise.all([fetchGraph(args.root, args.up, args.down, args.siblings), ...ex.map(fetchExtra)]).then(([g, ...more]) => {
      if (key !== lastKey) return;
      graph = g ? more.reduce<TreeGraph>((acc, m) => (m ? mergeGraphs(acc, m) : acc), g) : null;
      // při změně počtu generací zůstane pohled, jak je (přibudou jen další osoby);
      // úvodní pohled se vrací jen při jiné osobě nebo jiném druhu stromu
      const viewKey = JSON.stringify({ root: args.root, siblings: args.siblings, line: args.line, showUp, showDown });
      if (changed && viewKey !== lastViewKey) fitPending = true;
      lastViewKey = viewKey;
    });
  });

  // vzhled boxů (šablona řádků, šířka, portréty, popisky svateb)
  /** Upravit rozložení: boxy na místech, kde teď jsou. S „Co je doložené“ nejde, tam mají jiné rozměry. */
  function saveView() {
    if (!layout || withFacts) return;
    onsaveview?.(viewFromLayout(layout, connectors === "slanted" ? "straight" : "square", widths), viewName);
  }
  const withFacts = $derived(hasFacts && factModes.includes(mode));
  const boxStyle = $derived<BoxStyle>(withFacts ? evidenceStyle(treeStyle()) : treeStyle());
  let evidence = $state.raw<Evidence>(emptyEvidence());
  $effect(() => {
    void version;
    const g = graph;
    if (!g || !withFacts) return;
    let current = true;
    loadEvidence(g.people.map((p) => p.id), g.families.map((f) => f.id))
      .then((e) => {
        if (current) evidence = e;
      })
      .catch(() => {});
    return () => (current = false);
  });
  /** Otevřené okno Obsah boxů. */
  let editingContent = $state(false);
  // údaje osob a svazků pro šablonu boxu (načtou se jen chybějící)
  let details = $state<Details>(emptyDetails());
  /** Popisky svateb podle načtených údajů (mezera mezi partnery jen tak velká, jak je třeba). */
  const weddingLabels = $derived(
    weddingShown(boxStyle) ? [...details.unions.values()].map((f) => unionLines(f, boxStyle, labelChars(orientation === "horizontal"))) : undefined,
  );
  const factExtras = $derived({ shown: extrasOn, fields: details.people, font: boxStyle.font });
  const widths = $derived.by(() => {
    if (!graph) return undefined;
    const names = autoWidths(graph.people, details, boxStyle);
    const all = withFacts ? evidenceWidths(graph.people, evidence, names, factExtras) : names;
    if (!all?.size) return all;
    const unknown = (text: string) => Math.ceil(textWidth(text, false, boxStyle.font)) + 24;
    const more = new Map(all);
    if (graph.father_unknown?.length) more.set(UNKNOWN_FATHER, unknown(t().card.fatherUnknown));
    if (graph.families.some((f) => f.partner1 === null || f.partner2 === null)) more.set(UNKNOWN_PARTNER, unknown(t().card.unknownPartner));
    return more;
  });
  const geometry = $derived({
    orientation,
    connectors,
    ...boxSize(boxStyle),
    // partner pod osobou: popisek svatby je na spojnici do hloubky, mezera se počítá naopak
    unionGap: unionGap(boxStyle, (orientation === "horizontal") !== below, weddingLabels),
    ...(withFacts ? evidenceGeometry(orientation === "horizontal", below, graph?.people ?? [], evidence, factExtras) : {}),
    widths,
    flip,
  });

  const rawLayout = $derived(
    graph
      ? isFamily
        ? graph.families.some((f) => f.id === familyShown) || familyShown === null
          ? (wideFamily ? layoutWideFamily : layoutFamily)(graph, familyShown, { ...geometry, widths: undefined, boxW: widths?.size ? Math.max(...widths.values()) : geometry.boxW })
          : null
        : layoutTree(graph, {
            ancestors: showUp,
            descendants: showDown,
            siblings: mode === "relatives" && siblings,
            line,
            partnerBelow: below,
            blanks: withBlanks ? Math.min(upRange.shown, BLANK_GENERATIONS) : 0,
            ancestry,
            collapsedUp,
            collapsedDown,
            ...geometry,
          })
      : null,
  );

  // Po změně rozložení (další generace, úprava rodokmenu) zůstane hlavní osoba na obrazovce
  // tam, kde byla, ostatní se jen posunou kolem ní.
  let rootAnchor: { id: number; x: number; y: number } | null = null;
  $effect(() => {
    const r = layout?.nodes.find((n) => n.root);
    if (!r) {
      rootAnchor = null;
      return;
    }
    const before = rootAnchor;
    rootAnchor = { id: r.person.id, x: r.x, y: r.y };
    if (before && before.id === r.person.id && !fitPending && (before.x !== r.x || before.y !== r.y)) {
      untrack(() => {
        tx += (before.x - r.x) * scale;
        ty += (before.y - r.y) * scale;
        flight?.shift(r.x - before.x, r.y - before.y);
      });
    }
  });

  let detailsVersion = -1;
  $effect(() => {
    const l = rawLayout;
    const v = version;
    if (!l) return;
    const base = v !== detailsVersion ? emptyDetails() : details;
    detailsVersion = v;
    const wedding = weddingShown(boxStyle);
    const people = needsDetails(boxStyle) ? l.nodes.map((n) => n.person.id) : [];
    const unions = wedding ? l.edges.filter((e) => e.union && e.family !== undefined).map((e) => e.family!) : [];
    loadDetails(base, people, unions)
      .then((d) => {
        if (d !== details) details = d;
      })
      .catch(() => {});
  });
  /** Rozvržení k zobrazení a co otevře klik na barevné řádky. */
  const drawn = $derived.by(() => {
    if (!rawLayout) return null;
    const l = decorate(rawLayout, boxStyle, details);
    // řádek O se počítá i u rodičů, jejichž čára se vynechá
    const { layout, targets } = withFacts ? withEvidence(l, evidence, factExtras) : { layout: l, targets: new Map<string, FactTarget>() };
    return { layout: coupleLines ? layout : withoutSpareLines(layout), targets };
  });
  const layout = $derived(drawn?.layout ?? null);

  /** Klik na barevný řádek otevře okno událostí nebo svazku. Uzamčené údaje ukážou jen zápis, a není-li, kartu. */
  async function pickFact(e: MouseEvent, key: string) {
    const target = drawn?.targets.get(key);
    if (!target || drag?.moved) return;
    const { people, locked, fact, family, kinds } = target;
    if (!locked && canAdd) {
      if (family !== undefined) editingUnion = { family, people };
      else if (kinds) editingEvents = { person: people[0], kinds };
      return;
    }
    const { clientX: x, clientY: y } = e;
    if (fact.cited.length) {
      const records = await invoke<Citation[]>("event_records", { events: fact.cited }).catch(() => []);
      const show = (record: Citation) => openRecord({ record, isNew: false, people, locked });
      if (records.length === 1) show(records[0]);
      else if (records.length)
        menu = {
          x,
          y,
          items: records.map((r) => {
            const s = realSource(r.source);
            return { label: [s ? sourceLabel(s) : sourcesTx().noBook, r.page].filter(Boolean).join(", "), action: () => show(r) };
          }),
        };
    } else if (people.length) onopen(people[0], root);
  }

  /** Klik na popisek svatby u spojnice partnerů. */
  function pickWedding(family: number) {
    if (drag?.moved) return;
    const f = graph?.families.find((f) => f.id === family);
    if (f) editingUnion = { family, people: [f.partner1, f.partner2].filter((p) => p !== null) };
  }

  /** Klik do prázdné plochy zruší označení, vybraná je zase hlavní osoba. */
  function clickBackground(e: MouseEvent) {
    if (drag?.moved || (e.target as Element).closest("[role=button]")) return;
    markedKey = null;
    if (marked !== root) onmark(root);
  }

  /**
   * Místo pro „Strom odsud“: pod boxem, níž o kolečko „−“ potomků. Řádek svatby z volby
   * „Co je doložené“ nezakryje: na výšku je vedle něj, na šířku na druhé straně boxu.
   */
  const fromHereAt = $derived.by(() => {
    const n = markedNode;
    if (!layout || !n || n.root) return null;
    const w = n.w ?? boxW;
    const near = (y: number) => layout.pills?.find((p) => p.x < n.x + w && p.x + p.w > n.x && Math.abs(p.y + ROW_H / 2 - y) < ROW_H * 1.5);
    const under = near(n.y + boxH);
    const over = near(n.y);
    const above = orientation === "horizontal" ? !!under : !!over;
    const pill = orientation === "vertical" ? (under ?? over) : undefined;
    const right = !!pill && pill.x + pill.w / 2 > n.x + w / 2;
    const align: "center" | "start" | "end" = !pill ? "center" : right ? "end" : "start";
    const x = !pill ? n.x + w / 2 : right ? pill.x - 5 : pill.x + pill.w + 5;
    const y = above ? n.y - 11 : n.y + boxH + 11;
    return { x: tx + x * scale, y: ty + y * scale + (above ? -3 : 3), above, align };
  });

  function applyStyle(style: BoxStyle) {
    setTreeStyle(style);
    editingContent = false;
  }
  const boxW = $derived(layout?.boxW ?? BOX_W);
  const boxH = $derived(layout?.boxH ?? BOX_H);

  /** Popis svazku do výběru u stromu Rodina. */
  function unionLabel(u: UnionChoice, i: number): string {
    return u.partner ? t().tree.unionWith(i + 1, u.partner.name || t().common.noName) : t().tree.unionWithout(i + 1);
  }

  let printing = $state(false);
  const TITLES = (): Record<Mode, string> => ({
    relatives: t().tree.titleRelatives,
    family: t().tree.titleFamily,
    ancestors: t().tree.titleAncestors,
    agnatic: t().tree.titleAgnatic,
    cognatic: t().tree.titleCognatic,
    descendants: t().tree.titleDescendants,
    fan: fanTx().title,
  });
  /** Název ručně upraveného stromu: „Antonín Dvořák, příbuzenstvo“. */
  const viewName = $derived.by(() => {
    const name = graph?.people.find((p) => p.id === graph!.root)?.name ?? "";
    const kind = info(mode).label;
    return name ? t().views.autoName(name, kind) : kind;
  });
  const printTitle = $derived.by(() => {
    const name = graph?.people.find((p) => p.id === graph!.root)?.name ?? "";
    return name ? t().tree.titleWithName(TITLES()[mode], name) : TITLES()[mode];
  });

  // ---- posun a zoom ----
  let svg = $state<SVGSVGElement | null>(null);
  let tx = $state(0);
  let ty = $state(0);
  let scale = $state(1);
  let canvasW = $state(0);
  /** Šířka lišty nad stromem. */
  let barW = $state(0);
  /** Šířka lišty bez toho, co má navíc proti stromu předků: druhý počet generací, nebo výběr svazku. */
  const barRoom = $derived(barW - (mode === "relatives" ? 150 : isFamily && unions.length > 1 ? 170 : 0));
  let canvasH = $state(0);
  let fitPending = false;

  const view = (): View => ({ tx, ty, scale });
  function setView(v: View) {
    tx = v.tx;
    ty = v.ty;
    scale = v.scale;
  }
  /** Plynulý přesun pohledu; jakákoli akce na ploše ho zastaví (viz `stopFlight`). */
  let flight: Flight | null = null;
  function flyTo(to: View) {
    flight?.stop();
    flight = fly(view(), to, setView);
  }
  function stopFlight() {
    flight?.stop();
    flight = null;
    reveal = null;
    openingUntil = 0;
  }
  $effect(() => () => flight?.stop());

  /** Osoba (bez udání hlavní) uprostřed v běžné velikosti. */
  function rootView(r = layout?.nodes.find((n) => n.root)): View | null {
    if (!r || !svg) return null;
    const rect = svg.getBoundingClientRect();
    return {
      scale: NORMAL,
      tx: rect.width / 2 - (r.x + (r.w ?? boxW) / 2) * NORMAL,
      ty: rect.height / 2 - (r.y + boxH / 2) * NORMAL,
    };
  }
  function centerOnRoot() {
    centerOn();
  }
  /** Na osobu: na označenou, jinak na hlavní. */
  function centerOnMarked() {
    centerOn(markedNode);
  }
  function centerOn(n?: NodeBox) {
    const v = rootView(n);
    if (!v) return;
    stopFlight();
    setView(v);
  }

  /** Tlačítko skoku dolů: u boxu hlavní osoby na straně mladších generací (souřadnice stromu). */
  let stepWidth = $state(0);
  const stepAt = $derived.by((): { x: number; y: number; dx: number; dy: number; side: Side } | null => {
    if (!ANCESTORS.includes(mode) || !stepInfo?.children.length || stepInfo.root !== root) return null;
    const n = layout?.nodes.find((n) => n.root && n.person.id === root);
    if (!n) return null;
    const w = n.w ?? boxW;
    // mezera jako u „Strom odsud“, aby tlačítko nezakrylo kolečka „+“ v rozích boxu
    const gap = 11;
    if (orientation === "horizontal") {
      const y = n.y + boxH / 2;
      return flip ? { x: n.x - gap, y, dx: -3, dy: 0, side: "left" } : { x: n.x + w + gap, y, dx: 3, dy: 0, side: "right" };
    }
    const x = n.x + w / 2;
    return flip ? { x, y: n.y - gap, dx: 0, dy: -3, side: "above" } : { x, y: n.y + boxH + gap, dx: 0, dy: 3, side: "below" };
  });
  /** Nabídka všech dětí, na které jde ze stromu skočit. */
  function stepMenu(x: number, y: number) {
    const info = stepInfo;
    if (!info) return;
    menu = {
      x,
      y,
      items: info.children.map((c) => ({
        label: [c.name || t().common.noName, years(c)].filter(Boolean).join("  "),
        checked: info.pick === null ? undefined : c.id === info.pick,
        action: () => stepDown(c.id),
      })),
    };
  }

  let legendH = $state(0);
  const legendRaised = $derived(canvasW < 640);
  /** Místo u okrajů plochy pro lupu, legendu, další generace a tlačítko skoku dolů za boxem hlavní osoby. */
  const room = $derived.by((): Insets => {
    const side = stepAt?.side;
    const legend = layout?.legend ? legendH + (legendRaised ? 60 : 12) : 0;
    const more = moreDown ? (canvasW < 1080 ? 90 : 44) : 0;
    return {
      left: side === "left" ? stepWidth + 8 : 0,
      right: side === "right" ? stepWidth + 8 : 0,
      top: (side === "above" ? 36 : 0) + (moreUp ? 40 : 0),
      bottom: (side === "below" ? 36 : 0) + Math.max(36, legend, more),
    };
  });
  /** Celý strom do okna. */
  function fitAll() {
    if (!layout || !svg) return;
    stopFlight();
    const rect = svg.getBoundingClientRect();
    // okraj jako u posuvníků: po „Celý strom“ se neukážou (dřív se ukázaly a na Windows
    // pak okno blikalo, jak se posuvníky střídavě ukazovaly a mizely)
    setView(wholeView(layout, rect.width, rect.height, room, SCROLL_PAD, 1));
  }
  keepViewInFull({ plane: () => svg, bounds: () => layout, view, set: (v) => (stopFlight(), setView(v)), fit: fitAll });

  /**
   * Do kdy (performance.now) se pohled po otevření stromu ještě opravuje: údaje do boxů, tlačítko
   * skoku dolů a legenda se dočítají až po nakreslení. Akce uživatele to ukončí (viz `stopFlight`).
   */
  let openingUntil = 0;
  const OPENING_MS = 1500;
  /** Pohled po otevření: celý strom, z velkého čitelná část kolem hlavní osoby. */
  function startView(): View | null {
    const r = layout?.nodes.find((n) => n.root);
    if (!layout || !r || !svg) return null;
    const rect = svg.getBoundingClientRect();
    return openingView(layout, rectOf(r), rect.width, rect.height, room, SCROLL_PAD);
  }

  // po změně druhu nebo vzhledu stromu znovu úvodní pohled
  let lookKey = "";
  $effect(() => {
    const k = `${mode}|${orientation}|${connectors}|${flip}`;
    if (k !== lookKey) {
      if (lookKey) fitPending = true;
      lookKey = k;
    }
  });

  // ---- hledání ve stromu (Ctrl+F) ----
  let finding = $state(false);
  let flash = $state<string | null>(null);
  let treeEl = $state<HTMLElement | null>(null);
  $effect(() => findShortcut(() => !!layout && !!treeEl?.getClientRects().length, () => (finding = true)));
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  /** Posune plochu k boxu osoby a box krátce zabliká (strom se nepřekresluje). */
  function focusNode(n: NodeBox) {
    if (!svg) return;
    const r = svg.getBoundingClientRect();
    stopFlight();
    flyTo(viewOf(view(), rectOf(n), r.width, r.height));
    flash = null;
    clearTimeout(flashTimer);
    requestAnimationFrame(() => {
      flash = n.key;
      flashTimer = setTimeout(() => (flash = null), 1800);
    });
  }
  /** Označuje se výřez ke zkopírování (Kopírovat výřez…). */
  let cropping = $state(false);
  /** Nabídka na pravém tlačítku na pozadí stromu (box má vlastní nabídku). */
  function backgroundMenu(e: MouseEvent) {
    if (e.defaultPrevented) return;
    e.preventDefault();
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: findTx().menu, shortcut: withKeys("{{Mod+F}}"), action: () => (finding = true) },
        { label: t().tree.fitWindow, action: fitAll },
        { label: imageTx().copyTree, action: () => void copyImage(() => treeSvg(layout!, { title: printTitle })), disabled: !layout, separator: true },
        { label: imageTx().copyCrop, action: () => (cropping = true), disabled: !layout },
      ],
    };
  }

  function zoomAt(factor: number, px: number, py: number) {
    const s = Math.min(3, Math.max(0.05, scale * factor));
    const f = s / scale;
    tx = px - (px - tx) * f;
    ty = py - (py - ty) * f;
    scale = s;
  }

  let canvas = $state<HTMLElement | null>(null);
  /** Šipky posouvají strom (se Shiftem o víc), PageUp/PageDown o stránku, Home na osobu. */
  function onCanvasKey(e: KeyboardEvent) {
    if (e.target !== e.currentTarget || e.ctrlKey || e.metaKey || e.altKey) return;
    const step = e.shiftKey ? 400 : 80;
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [step, 0],
      ArrowRight: [-step, 0],
      ArrowUp: [0, step],
      ArrowDown: [0, -step],
      PageUp: [0, canvasH * 0.8],
      PageDown: [0, -canvasH * 0.8],
    };
    if (e.key === "Home") centerOnRoot();
    else if (moves[e.key]) {
      tx += moves[e.key][0];
      ty += moves[e.key][1];
    } else return;
    e.preventDefault();
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const rect = svg!.getBoundingClientRect();
    if (e.ctrlKey || e.metaKey) {
      zoomAt(Math.exp(-e.deltaY * 0.01), e.clientX - rect.left, e.clientY - rect.top);
    } else {
      const { dx, dy } = wheelPan(e);
      tx -= dx;
      ty -= dy;
    }
  }

  let drag = $state<{ x: number; y: number; tx: number; ty: number; moved: boolean } | null>(null);
  function onDown(e: PointerEvent) {
    if (e.button !== 0) return;
    // šipky pak posouvají strom
    canvas?.focus({ preventScroll: true });
    drag = { x: e.clientX, y: e.clientY, tx, ty, moved: false };
  }
  function onMove(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    if (!drag.moved) (e.currentTarget as Element).setPointerCapture(e.pointerId);
    drag.moved = true;
    tx = drag.tx + dx;
    ty = drag.ty + dy;
  }
  function onUp() {
    setTimeout(() => (drag = null));
  }

  // osoby, které už mají otce i matku: „Přidat rodiče“ by jen ukázalo chybu
  const withBothParents = $derived(new Set(graph?.both_parents ?? []));
  /** „+“ pro rodiče: žádní nejsou nakreslení a aspoň jeden opravdu chybí. */
  const lacksParent = (n: NodeBox) => !n.hasParents && !withBothParents.has(n.person.id);

  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  function nodeMenu(e: MouseEvent, n: NodeBox) {
    e.preventDefault();
    const id = n.person.id;
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: t().tree.openCard, action: () => onopen(id) },
        { label: t().tree.treeFrom, action: () => onselect(id), disabled: n.root },
        ...(n.hasParents && showUp && (n.root || n.ancestor)
          ? [{ label: n.parentsShown ? t().tree.collapseAncestors : t().tree.showAncestors, action: () => toggleUp(n) }]
          : []),
        ...(n.hasChildren && showDown && !n.ancestor && !n.partner
          ? [{ label: n.childrenShown ? t().tree.collapseDescendants : t().tree.showDescendants, action: () => toggleDown(n) }]
          : []),
        ...(canAdd
          ? [
              { label: t().personMenu.addParent, separator: true, action: () => (adding = { id, action: "parent" }), disabled: withBothParents.has(id) },
              { label: t().personMenu.addPartner, action: () => (adding = { id, action: "partner" }) },
              { label: t().personMenu.addChild, action: () => (adding = { id, action: "child" }) },
            ]
          : []),
        { label: t().tree.fitWindow, separator: canAdd, action: fitAll },
        ...(personItems?.(id) ?? []),
      ],
    };
  }

  function clickNode(e: MouseEvent, n: NodeBox) {
    if (drag?.moved) return;
    const id = n.person.id;
    const before = root;
    // klik osobu jen označí, dvojklik otevře její kartu; strom v obou případech zůstane
    markedKey = n.key;
    personClicked(e, () => onopen(id, before));
    onmark(id);
  }
  /** Box, na který se kliklo: osoba může být ve stromu víckrát, tlačítko patří k tomuto boxu. */
  let markedKey = $state<string | null>(null);
  /** Box označené osoby; bez označení (nebo když v tomto stromu není) box hlavní osoby. */
  const markedNode = $derived.by(() => {
    const own = layout?.nodes.filter((n) => n.person.id === marked) ?? [];
    return own.find((n) => n.key === markedKey) ?? own.find((n) => !n.repeat) ?? own[0] ?? layout?.nodes.find((n) => n.root);
  });

  function toggle(set: Set<number>, id: number): Set<number> {
    const next = new Set(set);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    return next;
  }

  /** Osoba, která má po rozbalení či sbalení zůstat na obrazovce na stejném místě. */
  let anchor: { id: number; ancestor: boolean; sx: number; sy: number } | null = null;
  function keepInPlace(n: NodeBox) {
    stopFlight();
    anchor = { id: n.person.id, ancestor: !!n.ancestor, sx: tx + n.x * scale, sy: ty + n.y * scale };
  }
  $effect(() => {
    if (!layout || !anchor) return;
    const a = anchor;
    const n = layout.nodes.find((m) => m.person.id === a.id && !!m.ancestor === a.ancestor) ?? layout.nodes.find((m) => m.person.id === a.id);
    anchor = null;
    if (!n) return;
    tx = a.sx - n.x * scale;
    ty = a.sy - n.y * scale;
  });

  const rectOf = (n: { x: number; y: number; w?: number }): Rect => ({ x: n.x, y: n.y, w: n.w ?? boxW, h: boxH });

  /**
   * Čeká se na přidané osoby, které má pohled ukázat: kdo už ve stromu byl, u koho pohled
   * zůstává (null = hlavní osoba) a přiblížení, ze kterého se jen oddaluje. Rozvržení se po
   * načtení údajů do boxů ještě mění, do `until` se pohled opravuje podle něj.
   */
  type Reveal = { people: Set<number>; gens: [number, number]; keep: number | null; base: number; until: number };
  let reveal: Reveal | null = null;
  function startReveal(keep: number | null = null) {
    stopFlight();
    if (!layout) return;
    const gens = [...layout.nodes, ...(layout.blanks ?? [])].map((n) => n.gen ?? 0);
    reveal = {
      people: new Set(layout.nodes.map((n) => n.person.id)),
      gens: [gens.reduce((a, b) => Math.min(a, b), 0), gens.reduce((a, b) => Math.max(a, b), 0)],
      keep,
      base: scale,
      until: Infinity,
    };
  }
  /** Oddálí a posune pohled tak, aby přidané osoby (a prázdná místa) byly vidět. */
  function showAdded(r: Reveal, width: number, height: number) {
    if (!layout || drag?.moved) return;
    if (performance.now() > r.until) {
      reveal = null;
      return;
    }
    const added = [
      ...layout.nodes.filter((n) => !r.people.has(n.person.id)),
      ...(layout.blanks ?? []).filter((b) => b.gen < r.gens[0] || b.gen > r.gens[1]),
    ];
    const keep = layout.nodes.find((n) => (r.keep === null ? n.root : n.person.id === r.keep));
    if (!added.length || !keep) return;
    r.until = Math.min(r.until, performance.now() + 1500);
    let [x1, y1, x2, y2] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const n of added.map(rectOf)) {
      x1 = Math.min(x1, n.x);
      y1 = Math.min(y1, n.y);
      x2 = Math.max(x2, n.x + n.w);
      y2 = Math.max(y2, n.y + n.h);
    }
    flyTo(revealView(view(), r.base, { x: x1, y: y1, w: x2 - x1, h: y2 - y1 }, rectOf(keep), width, height, orientation === "horizontal"));
  }

  /**
   * Úvodní pohled na strom od nové hlavní osoby. Když už ve stromu byla, zůstane nejdřív na místě,
   * kde na ni uživatel klikl, a pohled plynule dojede. Jinak (i po změně druhu stromu) se ukáže rovnou.
   */
  function goToRoot(before: typeof layout) {
    const to = startView();
    const r = layout?.nodes.find((n) => n.root);
    if (!to || !r) return;
    const step = stepping;
    stepping = null;
    if (step?.to === r.person.id) {
      // dosavadní hlavní osoba zůstane, kde byla, a na její místo plynule dojede dítě, takže
      // tlačítko dolů zůstane pod myší a jde klikat dál
      const parent = layout?.nodes.find((n) => n.person.id === step.from && !n.repeat);
      const at = (n: NodeBox): View => ({ scale, tx: step.sx - (n.x + (n.w ?? boxW) / 2) * scale, ty: step.sy - (n.y + boxH / 2) * scale });
      stopFlight();
      if (parent) setView(at(parent));
      return flyTo(at(r));
    }
    const old = before?.nodes.find((n) => n.person.id === r.person.id && !n.repeat);
    stopFlight();
    openingUntil = performance.now() + OPENING_MS;
    if (!old || old.root) return setView(to);
    tx += (old.x - r.x) * scale;
    ty += (old.y - r.y) * scale;
    flyTo(to);
  }

  /** Rozvržení, které je právě vidět (null, dokud je strom skrytý). */
  let shownLayout: typeof layout = null;
  $effect(() => {
    const now = layout;
    void canvasW;
    void canvasH;
    void room;
    untrack(() => {
      // skrytý strom (otevřená je karta) nemá rozměry, úvodní pohled dostane, až bude vidět
      const rect = svg?.getBoundingClientRect();
      const before = shownLayout;
      shownLayout = rect?.width ? now : null;
      if (!now || !rect?.width) return;
      if (fitPending) {
        fitPending = false;
        goToRoot(before);
      } else if (performance.now() < openingUntil) {
        const to = startView();
        if (!to) return;
        if (flight?.active()) flyTo(to);
        else setView(to);
      } else if (reveal && before !== now) showAdded(reveal, rect.width, rect.height);
    });
  });

  async function expand(n: NodeBox, dir: "up" | "down") {
    if (!graph) return;
    const e: Extra = { id: n.person.id, dir };
    const g = await fetchExtra(e);
    if (!g || !graph) return;
    extras = [...extras, e];
    keepInPlace(n);
    startReveal(n.person.id);
    graph = mergeGraphs(graph, g);
  }

  /** Sbalí nebo rozbalí předky přímo ve stromě, strom zůstane stát. */
  function toggleUp(n: NodeBox) {
    const id = n.person.id;
    if (n.parentsShown || collapsedUp.has(id)) {
      keepInPlace(n);
      collapsedUp = toggle(collapsedUp, id);
    } else expand(n, "up");
  }

  function toggleDown(n: NodeBox) {
    const id = n.person.id;
    if (n.childrenShown || collapsedDown.has(id)) {
      keepInPlace(n);
      collapsedDown = toggle(collapsedDown, id);
    } else expand(n, "down");
  }

  // žádost z nabídky Kontrola: strom předků s volbou Co je doložené
  $effect(() => {
    if (treeRequest.evidence) {
      treeRequest.evidence = false;
      mode = "ancestors";
      setFacts(true);
    }
  });
  // žádost z nabídky Kontrola: vějíř s volbou Pokrytí (tu zapne FanChart, který žádost vyřídí)
  $effect(() => {
    if (treeRequest.coverage) mode = "fan";
  });
  // žádost z nabídky Tisk a export: vějíř, nebo tisk právě zobrazeného stromu
  $effect(() => {
    if (treeRequest.fan) {
      treeRequest.fan = false;
      treeRequest.print = false;
      mode = "fan";
    }
  });
  $effect(() => {
    if (treeRequest.print && layout && !isFan) {
      treeRequest.print = false;
      printing = true;
    }
  });

  // ---- tlačítko „Předci ▾“ ----
  let ancestorsMenu = $state<{ x: number; y: number } | null>(null);
  function openAncestors(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    if (!ANCESTORS.includes(mode)) mode = ancestorsMode;
    ancestorsMenu = { x: r.left, y: r.bottom + 4 };
  }
  const ancestorItems = (): MenuItem[] =>
    [
      { id: "ancestors" as Mode, label: t().tree.ancestorsAll },
      { id: "agnatic" as Mode, label: t().tree.ancestorsAgnatic },
      { id: "cognatic" as Mode, label: t().tree.ancestorsCognatic },
    ].map((m) => ({ label: (mode === m.id ? "✓ " : "") + m.label, action: () => (mode = m.id) }));

  function zoomCenter(factor: number) {
    const r = svg!.getBoundingClientRect();
    zoomAt(factor, r.width / 2, r.height / 2);
  }
  function zoomReset() {
    zoomCenter(1 / scale);
  }

  /** Strom jde „dotáhnout“ o generaci, když je za okrajem ještě někdo zapsaný. */
  const moreUp = $derived(
    !!layout && showUp && upRange.shown < (depth?.up ?? 0) && layout.nodes.some((n) => n.hasParents && !n.parentsShown && !n.repeat && (n.root || n.ancestor) && !collapsedUp.has(n.person.id)),
  );
  const moreDown = $derived(
    !!layout && showDown && downRange.shown < (depth?.down ?? 0) && layout.nodes.some((n) => n.hasChildren && !n.childrenShown && !n.ancestor && !n.partner && !collapsedDown.has(n.person.id)),
  );
</script>

{#snippet modeSwitch()}
  <div class="seg" role="group" aria-label={t().tree.kind}>
    {#each SWITCH as id (id)}
      {#if id === "ancestors"}
        {@const m = info(ANCESTORS.includes(mode) ? mode : ancestorsMode)}
        <button class="drop" data-mode="ancestors" class:on={ANCESTORS.includes(mode)} title={m.title} aria-haspopup="menu" onclick={openAncestors}>{m.label}</button>
      {:else}
        {@const m = info(id)}
        <button data-mode={id} class:on={mode === id} title={m.title} onclick={() => (mode = id)}>{m.label}</button>
      {/if}
    {/each}
  </div>
  {#if ancestorsMenu}
    <ContextMenu {...ancestorsMenu} items={ancestorItems()} onclose={() => (ancestorsMenu = null)} />
  {/if}
{/snippet}

{#snippet myTrees()}
  {#if onopenview && onnewview}
    <span class="sep" aria-hidden="true"></span>
    <MyTrees
      {version}
      onopen={onopenview}
      onnew={onnewview}
      lead={onsaveview && layout && !isFan ? [{ label: `✎ ${t().tree.saveView}…`, action: saveView, ...(withFacts ? { disabled: true, note: evidenceTx().noEditLayout } : {}) }] : []}
    />
  {/if}
{/snippet}

{#snippet moreGenerations(side: "up" | "down", label: string, shown: number, total: number, set: (n: number) => void)}
  <div class="more {side}" class:narrow={canvasW < 1080}>
    <button onclick={() => set(shown + 1)}>{label}</button>
    {#if total > shown + 1}<button data-all={side} onclick={() => set(ALL_GENERATIONS)} title={t().tree.genAll}>{t().tree.moreAll(total)}</button>{/if}
  </div>
{/snippet}

{#if isFan}
<FanChart {root} {marked} {version} {onmark} {onselect} {onopen} {personItems} lead={modeSwitch} tail={myTrees} />
{:else}
<div class="tree" bind:this={treeEl}>
  <div class="toolbar" class:narrow={barRoom < WORDS} bind:clientWidth={barW}>
    {@render modeSwitch()}
    {#if showUp || showDown}
      <span class="gens" title={t().tree.generations}>
        {#if showUp}
          <GenStepper bind:value={() => up, setUp} total={depth?.up ?? null} blanks={withBlanks ? BLANK_GENERATIONS : 0} arrow="▲" title={t().tree.generationsUp} fewer={t().tree.fewerUp} more={t().tree.moreUpGen} />
        {/if}
        {#if showDown}
          <GenStepper bind:value={() => down, setDown} total={depth?.down ?? null} arrow="▼" title={t().tree.generationsDown} fewer={t().tree.fewerDown} more={t().tree.moreDownGen} />
        {/if}
      </span>
    {/if}
    {#if isFamily && unions.length > 1}
      <label>{t().tree.union}
        <select value={familyShown} onchange={(e) => (family = Number((e.currentTarget as HTMLSelectElement).value))}>
          {#each unions as u, i (u.id)}<option value={u.id}>{unionLabel(u, i)}</option>{/each}
        </select>
      </label>
    {/if}
    {#if hasFacts}<EvidenceButton bind:on={() => withFacts, setFacts} width={barRoom} />{/if}
    <SettingsButton short={barRoom < WORDS} />
    <span class="spacer"></span>
    <button class="find-btn" onclick={() => (finding = true)} disabled={!layout} title={withKeys(findTx().title)} aria-label={findTx().button} data-tree-find-open><span aria-hidden="true">🔍</span></button>
    <PrintButton short={barRoom < WORDS} disabled={!layout} onclick={() => (printing = true)} />
    {@render myTrees()}
  </div>
  {#if menu}<ContextMenu {...menu} onclose={() => (menu = null)} />{/if}
  {#if editingContent}
    <BoxStyleDialog style={treeStyle()} note={t().boxStyle.scopeDefault} onapply={applyStyle} onclose={() => (editingContent = false)} />
  {/if}
  {#if adding && people && onedited && onerror}
    <TreeAdd
      person={adding.id}
      action={adding.action}
      {people}
      {customLabels}
      onselect={onopen}
      onedited={(e) => onedited(e)}
      {onerror}
      onclose={() => (adding = null)}
    />
  {/if}
  {#if editingUnion && onedited && onerror}
    <UnionEdit
      {...editingUnion}
      onedited={(e) => onedited(e)}
      {onerror}
      oncard={(id) => onopen(id, root)}
      onclose={() => (editingUnion = null)}
    />
  {/if}
  {#if editingEvents && onedited && onerror}
    <EventsEdit
      {...editingEvents}
      onedited={(e) => onedited(e)}
      {onerror}
      oncard={(id) => onopen(id, root)}
      onclose={() => (editingEvents = null)}
    />
  {/if}
  {#if printing && layout}
    <PrintDialog {layout} defaultTitle={printTitle} onclose={() => (printing = false)} />
  {/if}

  <div class="body">
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_static_element_interactions -->
  <div class="canvas" tabindex="0" bind:this={canvas} bind:clientWidth={canvasW} bind:clientHeight={canvasH} onkeydown={onCanvasKey}
    onwheelcapture={stopFlight} onpointerdowncapture={stopFlight} onkeydowncapture={stopFlight}>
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
    style={treeFontStyle(boxStyle.font)}
  >
    {#if layout}
      <g transform="translate({tx} {ty}) scale({scale})">
        {#each layout.edges as e (e.key)}
          <path d={e.d} class="edge" class:union={e.union} style:stroke={e.tone} stroke-dasharray={e.dash} />
        {/each}
        {#each layout.edges as e (e.key)}
          {#if e.label?.length && e.mid}
            {@const across = (layout.orientation === "horizontal") === !!e.depthwise}
            {@const family = canAdd && e.union ? e.family : undefined}
            {#snippet lines()}
              {#each e.label ?? [] as line, i}
                {#if line}
                  {@const at = labelSpot({ ...e, mid: e.mid! }, i, across, BADGE_R)}
                  <rect class="label-bg" x={at.x - at.w / 2} y={at.y - 10} width={at.w} height="13" />
                  <text class="label" x={at.x} y={at.y}>{line}</text>
                {/if}
              {/each}
            {/snippet}
            {#if family !== undefined}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <g class="wedding" role="button" tabindex="-1" data-wedding={family} onclick={() => pickWedding(family)}>
                {@render lines()}
                <title>{evidenceTx().openUnion}</title>
              </g>
            {:else}{@render lines()}{/if}
          {/if}
          {#if e.badge && e.mid}
            <g class="union-badge" transform="translate({e.mid[0]} {e.mid[1]})" data-union={e.badge}>
              <circle r={BADGE_R} fill={e.tone} />
              <text y="3.5">{e.badge}</text>
            </g>
          {/if}
        {/each}
        {#each layout.pills ?? [] as r (r.key)}<FactRowView row={r} onpick={(e) => pickFact(e, r.key)} />{/each}
        {#each layout.blanks ?? [] as b (b.key)}
          <g class="blank" class:unknown={b.unknown || b.partner} transform="translate({b.x} {b.y})">
            <rect width={b.w} height={boxH} rx="8" />
            <rect class="bar {b.sex}" y="8" width="4" height={boxH - 16} />
            {#if b.unknown}<text x={b.w / 2} y={boxH / 2 + 4}>{t().card.fatherUnknown}</text>{:else if b.partner}<text x={b.w / 2} y={boxH / 2 + 4}>{t().card.unknownPartner}</text>{/if}
            {#each b.rows ?? [] as r (r.key)}<FactRowView row={r} />{/each}
          </g>
        {/each}
        {#each layout.nodes as n (n.key)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <g
            class="node {n.person.sex}"
            class:root={n.root}
            class:flash={flash === n.key}
            class:origin={n.root && markedNode && !markedNode.root}
            class:selected={marked === n.person.id}
            transform="translate({n.x} {n.y})"
            role="button"
            tabindex="-1"
            onclick={(e) => clickNode(e, n)}
            oncontextmenu={(e) => nodeMenu(e, n)}
            onpointerenter={() => hoverOn(n.key)}
            onpointerleave={hoverOff}
          >
            <TreeBox node={n} w={n.w ?? boxW} h={boxH} photo={layout.photo} portraitTop={layout.portraitTop} portraitShape={layout.portraitShape} tip={!drag?.moved} clipId="clip-{n.key}" />
            {#each n.rows ?? [] as r (r.key)}<FactRowView row={r} onpick={(e) => pickFact(e, r.key)} />{/each}
          </g>
          {@const h = handles(n, layout)}
          {#if n.hasParents && showUp && (n.root || n.ancestor) && !n.repeat}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <g class="toggle" transform="translate({h.up[0]} {h.up[1]})" role="button" tabindex="-1" onclick={(e) => { e.stopPropagation(); toggleUp(n); }}>
              <circle r="8" /><text y="4">{n.parentsShown ? "−" : "+"}</text>
              <title>{n.parentsShown ? t().tree.collapseAncestors : t().tree.showAncestors}</title>
            </g>
          {/if}
          {#if n.hasChildren && showDown && !n.ancestor && !n.partner}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <g class="toggle" transform="translate({h.down[0]} {h.down[1]})" role="button" tabindex="-1" onclick={(e) => { e.stopPropagation(); toggleDown(n); }}>
              <circle r="8" /><text y="4">{n.childrenShown ? "−" : "+"}</text>
              <title>{n.childrenShown ? t().tree.collapseDescendants : t().tree.showDescendants}</title>
            </g>
          {/if}
        {/each}
        {#if canAdd}
          {@const n = markedNode}
          {#if n}
            {@const w = n.w ?? boxW}
            {#each [...(lacksParent(n) ? [{ action: "parent" as AddAction, x: n.x + w / 2, y: n.y + (upsideDown ? boxH : 0), title: t().personMenu.addParent }] : []), { action: "partner" as AddAction, x: n.x + w, y: n.y, title: t().personMenu.addPartner }, { action: "child" as AddAction, x: n.x + w, y: n.y + (upsideDown ? 0 : boxH), title: t().personMenu.addChild }] as h (h.action)}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <g class="add" transform="translate({h.x} {h.y})" role="button" tabindex="-1" data-add={h.action} onclick={(e) => { e.stopPropagation(); adding = { id: n.person.id, action: h.action }; }}>
                <circle r="9" /><text y="4">+</text>
                <title>{h.title}</title>
              </g>
            {/each}
          {/if}
          {@const hn = hovered !== null ? layout.nodes.find((m) => m.key === hovered && m !== markedNode) : undefined}
          {#if hn}
            {@const w = hn.w ?? boxW}
            {#each [...(lacksParent(hn) ? [{ action: "parent" as AddAction, x: hn.x + w / 2, y: hn.y + (upsideDown ? boxH : 0), title: t().personMenu.addParent }] : []), { action: "partner" as AddAction, x: hn.x + w, y: hn.y, title: t().personMenu.addPartner }, { action: "child" as AddAction, x: hn.x + w, y: hn.y + (upsideDown ? 0 : boxH), title: t().personMenu.addChild }] as h (h.action)}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <g class="add" transform="translate({h.x} {h.y})" role="button" tabindex="-1" data-hover-add={h.action} onpointerenter={() => hoverOn(hn.key)} onpointerleave={hoverOff} onclick={(e) => { e.stopPropagation(); adding = { id: hn.person.id, action: h.action }; }}>
                <circle r="9" /><text y="4">+</text>
                <title>{h.title}</title>
              </g>
            {/each}
          {/if}
        {/if}
      </g>
    {/if}
  </svg>
  {#if moreUp}
    {@render moreGenerations("up", t().tree.moreUp, upRange.shown, depth?.up ?? 0, setUp)}
  {/if}
  {#if moreDown}
    {@render moreGenerations("down", t().tree.moreDown, downRange.shown, depth?.down ?? 0, setDown)}
  {/if}
  {#if stepAt && stepInfo}
    <StepDown x={tx + stepAt.x * scale + stepAt.dx} y={ty + stepAt.y * scale + stepAt.dy} side={stepAt.side} info={stepInfo} bind:width={stepWidth} onstep={stepDown} onmenu={stepMenu} />
  {/if}
  {#if fromHereAt && markedNode}
    {@const n = markedNode}
    <TreeFromHere {...fromHereAt} onclick={() => onselect(n.person.id)} />
  {/if}
  <Scrollbars bounds={layout} {scale} bind:tx bind:ty width={canvasW} height={canvasH} />
  {#if finding && layout}<TreeFind nodes={layout.nodes} onpick={focusNode} onclose={() => { finding = false; canvas?.focus(); }} />{/if}
  {#if cropping && layout && svg}
    <CropPicker area={svg} view={{ tx, ty, scale }} onwheel={onWheel} onclose={() => (cropping = false)} oncrop={(crop) => void copyImage(() => treeSvg(layout!, { crop }))} />
  {/if}
  {#if layout?.legend}<EvidenceLegend parts={layout.legend} bind:height={legendH} raised={legendRaised} onclose={() => setFacts(false)} />{/if}
  <ZoomCorner {scale} onzoom={zoomCenter} onreset={zoomReset} onfit={fitAll} oncenter={centerOnMarked} help={t().tree.help} tip="tree" />
  <FullTreeButton />
  </div>
  {#if settingsPanel.open}
    <SettingsPanel>
      {#if mode === "family" || mode === "relatives" || mode === "ancestors" || mode === "descendants"}
        <h3>{settingsTx().who}</h3>
        {#if mode === "family"}
          <label class="check" title={t().tree.wideFamilyTitle}><input type="checkbox" data-option="wide-family" bind:checked={wideFamily} /> {t().tree.wideFamily}</label>
        {/if}
        {#if mode === "relatives"}
          <label class="check"><input type="checkbox" bind:checked={siblings} /> {t().tree.siblings}</label>
        {/if}
        {#if mode !== "ancestors"}
          <label class="check" title={t().tree.otherChildrenTitle}><input type="checkbox" data-option="other-children" bind:checked={otherChildren} /> {t().tree.otherChildren}</label>
        {/if}
        {#if mode === "ancestors"}
          <label class="check" title={t().tree.blanksTitle}><input type="checkbox" data-option="blanks" bind:checked={blanksOn} /> {t().tree.blanks}</label>
        {/if}
      {/if}
      <h3>{settingsTx().inBoxes}</h3>
      {#if hasFacts}
        <!-- totéž přepíná tlačítko na liště nad stromem -->
        <div class="seg" role="group" aria-label={settingsTx().inBoxes}>
          <button class:on={!withFacts} aria-pressed={!withFacts} onclick={() => setFacts(false)} title={settingsTx().personDataTitle}>{settingsTx().personData}</button>
          <button class:on={withFacts} aria-pressed={withFacts} onclick={() => setFacts(true)} title={evidenceTx().optionTitle}>{evidenceTx().option}</button>
        </div>
      {/if}
      {#if withFacts}
        {#each EXTRAS as k (k)}
          <label class="check" title={t().boxTokenHints[k]}><input type="checkbox" data-option="evidence-{k}" value={k} bind:group={extrasOn} /> {eventLabel(k)}</label>
        {/each}
      {:else}
        <BoxContent style={treeStyle()} onchange={changeTreeStyle} onedit={() => (editingContent = true)} />
      {/if}
      <h3>{t().tree.sectionLayout}</h3>
      <div class="seg" role="group" aria-label={t().tree.orientation}>
        <button class:on={orientation === "vertical"} onclick={() => (orientation = "vertical")} title={t().tree.verticalTitle}>{t().tree.vertical}</button>
        <button class:on={orientation === "horizontal"} onclick={() => (orientation = "horizontal")} title={t().tree.horizontalTitle}>{t().tree.horizontal}</button>
      </div>
      <label title={t().tree.directionTitle}>{t().tree.direction}
        <select bind:value={() => older, (v: Older) => setOlder(v)} data-option="direction">
          <option value="first">{orientation === "horizontal" ? t().tree.olderLeft : t().tree.olderTop}</option>
          <option value="last">{orientation === "horizontal" ? t().tree.olderRight : t().tree.olderBottom}</option>
        </select>
      </label>
      <label>{t().tree.connectors}
        <select bind:value={connectors} data-option="connectors">
          <option value="square">{t().tree.square}</option>
          <option value="slanted">{t().tree.slanted}</option>
        </select>
      </label>
      {#if connectors === "slanted" && mode !== "descendants"}
        <label class="check" title={t().tree.coupleLinesTitle}><input type="checkbox" data-option="couple-lines" bind:checked={coupleLines} /> {t().tree.coupleLines}</label>
      {/if}
      {#if mode === "relatives" || mode === "ancestors"}
        <label title={t().tree.ancestryTitle}>{t().tree.ancestry}
          <select bind:value={ancestry} data-option="ancestry">
            <option value="couples">{t().tree.ancestryCouples}</option>
            <option value="centered">{t().tree.ancestryCentered}</option>
            <option value="compact">{t().tree.ancestryCompact}</option>
          </select>
        </label>
      {/if}
      {#if mode === "descendants"}
        <label class="check" title={t().tree.partnerBelowTitle}><input type="checkbox" data-option="partner-below" bind:checked={partnerBelow} /> {t().tree.partnerBelow}</label>
      {/if}
      <h3>{t().tree.look}</h3>
      <BoxLook style={treeStyle()} onchange={changeTreeStyle} facts={withFacts} />
    </SettingsPanel>
  {/if}
  </div>
</div>
{/if}

<style>
  .tree { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  /* plocha stromu a vedle ní panel Nastavení stromu */
  .body { flex: 1; min-height: 0; display: flex; }
  .sep { width: 1px; align-self: stretch; background: var(--border); margin: 0 0.15rem; }
  .find-btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  /* box nalezený hledáním ve stromu krátce zabliká */
  .node.flash :global(.box) { animation: find-flash 0.45s ease-in-out 4; }
  @keyframes find-flash {
    0%, 100% { stroke: var(--accent); stroke-width: 2.5; }
    50% { stroke: var(--accent); stroke-width: 7; }
  }
  .toolbar { display: flex; align-items: center; gap: 0.4rem; padding: 0.5rem 0.75rem; border-bottom: 1px solid var(--border); background: var(--panel); flex-wrap: wrap; }
  .toolbar.narrow { gap: 0.4rem 0.25rem; padding: 0.5rem; }
  /* přepínač: tlačítka v jednom podkladu, zapnuté vystoupí */
  .seg { display: inline-flex; flex-wrap: wrap; padding: 2px; gap: 2px; border-radius: calc(var(--radius) + 2px); background: var(--panel-2); border: 1px solid var(--border); }
  .seg button { border-color: transparent; background: transparent; padding: 0.25rem 0.5rem; }
  .seg button.on { background: var(--panel); border-color: var(--border-strong); color: var(--accent); font-weight: 600; box-shadow: var(--shadow-sm); }
  label { display: inline-flex; align-items: center; gap: 0.4rem; font-size: 0.85rem; color: var(--muted); }
  label input { width: 3.5rem; }
  .gens { display: inline-flex; align-items: center; gap: 0.5rem; }
  .seg button.drop::after { content: " ▾"; font-size: 0.8em; }
  /* overflow: posuvníky, tlačítka a bubliny plochy nikdy nepřesahují okno (jinak se na Windows
     ukázaly posuvníky celého okna, plocha se zmenšila a obojí se střídalo – strom blikal) */
  .canvas { position: relative; flex: 1; min-height: 0; min-width: 0; display: flex; overflow: hidden; }
  .canvas:focus { outline: none; }
  .more { position: absolute; left: 50%; transform: translateX(-50%); z-index: 4; display: flex; gap: 0.35rem; }
  .more button {
    white-space: nowrap; font-size: 0.85rem; color: var(--accent); background: var(--panel); border: 1px dashed var(--border-strong); box-shadow: var(--shadow-sm);
  }
  .more.up { top: 0.6rem; }
  .more.down { bottom: 0.75rem; }
  /* v užším okně nad ovládáním přiblížení, aby se nepřekrývaly */
  .more.down.narrow { bottom: 3.6rem; }
  label.check input { width: auto; }
  .spacer { flex: 1; }
  svg { flex: 1; width: 100%; min-height: 0; cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; background: var(--canvas) radial-gradient(var(--canvas-dots) 1px, transparent 1px) 0 0 / 22px 22px; }
  svg.dragging { cursor: grabbing; }
  .edge { fill: none; stroke: var(--edge); stroke-width: 1.5; }
  .union-badge circle { stroke: var(--canvas, #fff); stroke-width: 1.5; }
  .union-badge text { font-size: 10px; font-weight: bold; fill: #fff; text-anchor: middle; pointer-events: none; }
  .node { cursor: pointer; }
  /* prázdné místo pro neznámého předka */
  .blank rect:first-child { fill: var(--panel); stroke: var(--border-strong); stroke-dasharray: 5 4; }
  /* „otec neznámý“: plný šedý rámeček s textem, aby se nepletl s nevyplněným (čárkovaným) místem */
  .blank.unknown rect:first-child { fill: color-mix(in srgb, var(--unknown) 16%, var(--panel)); stroke-dasharray: none; }
  .blank text { fill: var(--muted); font-size: 12px; font-style: italic; text-anchor: middle; }
  .blank .bar { opacity: 0.35; fill: var(--unknown); }
  .blank .bar.Male { fill: var(--male); }
  .blank .bar.Female { fill: var(--female); }
  text { fill: currentColor; font-size: 13px; }
  .label { font-size: 10.5px; fill: var(--muted); text-anchor: middle; }
  .wedding { cursor: pointer; }
  .wedding:hover .label { fill: var(--accent); }
  .label-bg { fill: var(--canvas); }
  .toggle { cursor: pointer; }
  .toggle circle { fill: var(--panel); stroke: var(--muted); }
  .toggle:hover circle { stroke: var(--accent); }
  .add { cursor: pointer; }
  .add circle { fill: var(--accent); stroke: var(--panel); stroke-width: 2; opacity: 0.85; }
  .add:hover circle { opacity: 1; }
  .add text { text-anchor: middle; font-size: 14px; font-weight: 700; fill: var(--accent-ink); }
  .add text, .toggle text { font-family: var(--font); }
  .toggle text { text-anchor: middle; font-size: 13px; font-weight: 600; fill: var(--muted); }
</style>
