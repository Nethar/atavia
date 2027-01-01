<script lang="ts">
  // Okno „Zápis z pramene“: vlevo fotka (s červeným rámečkem kolem důležité části) a přepis zápisu,
  // vpravo pramen, strana, odkaz a co všechno zápis dokládá. Fotka, pramen i text jsou nepovinné.
  // Stejné okno se otevírá z úprav osoby a svazku (tam se jen změní rozepsaný formulář),
  // z karty, z Pramenů a z Fotek a souborů.
  import { invoke } from "@tauri-apps/api/core";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount, tick, untrack } from "svelte";
  import { isMac, withKeys } from "$lib/keys";
  import { canSave, onLeave, treeEpoch } from "$lib/leave";
  import Modal from "$lib/Modal.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import type { Citation, Edited, ImageFrame, RecordTarget } from "$lib/types";
  import { errorText, yearOf } from "$lib/util";
  import ImageViewer from "../media/ImageViewer.svelte";
  import { chooseShrink } from "../media/shrink.svelte";
  import { droppedOriginals, isPreview } from "../media/photosDrop";
  import { imageUrl, isImagePath, pickFiles, sameKind, sameWhere, type SameMedia } from "../media/api";
  import { tx as mediaTx } from "../media/texts";
  import { cx } from "../media/cropOnlyTexts";
  import { DOCUMENT_KINDS, HERE, documentTitle, documentYear, factLabel, targetKey, type Fact, type OwnFact, type RecordGroup } from "./facts";
  import { recordKey, sameContent } from "./recordDraft";
  import { START, frameOf, type Rect } from "./frames";
  import FrameBox from "./FrameBox.svelte";
  import { BookCheck } from "./knownBook.svelte";
  import KnownBookAsk from "./KnownBookAsk.svelte";
  import EditSourceDialog from "./EditSourceDialog.svelte";
  import OpenLink from "./OpenLink.svelte";
  import PickExistingDialog from "./PickExistingDialog.svelte";
  import SourceForm from "./SourceForm.svelte";
  import SourcePicker from "./SourcePicker.svelte";
  import {
    addImageFile,
    clipboardImages,
    emptySource,
    fold,
    newBookFor,
    scopeOfEntry,
    pagePrefix,
    realSource,
    reloadSources,
    sourceData,
    sourcesState,
    type AddedImage,
    type ArchiveRecord,
    type CitationEntry,
    type CitationHeader,
    type ImageName,
    type SourceData,
  } from "./state.svelte";
  import { tx } from "./texts";
  import { anythingFilled, composeTitle, fallbackTitle } from "./titleSync";

  export interface RecordResult {
    record: Citation;
    /** Údaje formuláře, které zápis dokládá. */
    own: Set<string>;
    here: boolean;
    /** U kolika údajů mimo formulář zápis je. */
    elsewhere: number;
    detached: boolean;
    /** Zápis vybraný z rodokmenu, jak vypadal před úpravou v okně. */
    picked: Citation | null;
    /** Klíč hlavní události; undefined = nezměnila se. */
    main?: string;
  }

  let {
    record: initial,
    isNew = false,
    own = [],
    ownEvents = [],
    ownGeneral = false,
    people = [],
    family = null,
    name = "",
    files = [],
    paths = [],
    locked = false,
    onsave,
    onclose,
  }: {
    record: Citation;
    isNew?: boolean;
    /** Údaje rozepsaného formuláře (mimo formulář prázdné). */
    own?: OwnFact[];
    /** Události, které upravuje formulář: z jádra se podruhé nenabídnou. */
    ownEvents?: number[];
    /** Formulář upravuje i údaje o osobě obecně. */
    ownGeneral?: boolean;
    people?: number[];
    family?: number | null;
    /** Jméno osoby z formuláře (nová osoba ještě v rodokmenu není). */
    name?: string;
    /** Fotky, se kterými se okno otevřelo (vložené nebo přetažené k události). */
    files?: File[];
    paths?: string[];
    locked?: boolean;
    onsave: (result: RecordResult) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  const inForm = untrack(() => own.length > 0);
  const epoch = treeEpoch();

  // ───── obsah zápisu ─────

  const start = untrack(() => $state.snapshot(initial)) as Citation;
  let page = $state(start.page);
  let url = $state(start.url);
  let note = $state(start.note);
  let images = $state<number[]>([...(start.images ?? [])]);
  let frames = $state<ImageFrame[]>([...(start.frames ?? [])]);
  let current = $state(0);
  let share = $state<number | null>(start.share ?? null);
  let shareWith = $state<number | null>(start.share_with ?? null);
  let detached = $state(false);
  /** Zápis převzatý z rodokmenu; údaje formuláře, které ho už mají, jsou zaškrtnuté. */
  let taken = $state.raw<Citation | null>(null);
  let textOpen = $state(!!start.note);
  /** Sbalený do odkazu smí být u fotky jen prázdný přepis. */
  const textShown = $derived(textOpen || !images.length || !!note.trim());

  /** Vybraný pramen: žádný, kniha z rodokmenu, nová kniha (vyplněná tady nebo poznaná z názvu
   *  snímku; založí se až při uložení zápisu), nebo jednotlivý dokument. */
  type Chosen =
    | { type: "none" }
    | { type: "source"; id: number }
    | { type: "new"; data: SourceData }
    | { type: "document"; id: number | null; kind: string; custom: boolean; repository: string };

  const kindTexts = $derived(DOCUMENT_KINDS.map((k) => tx().documentKinds[k]));
  function chosenFrom(id: number): Chosen {
    const s = realSource(id);
    if (!s) return { type: "none" };
    if (!s.document) return { type: "source", id };
    return { type: "document", id, kind: s.document === tx().document ? "" : s.document, custom: !kindTexts.includes(s.document) && s.document !== tx().document, repository: s.repository };
  }
  let chosen = $state<Chosen>(untrack(() => chosenFrom(start.source)));

  const frame = $derived(images.length ? frameOf(frames, images[current]) : null);
  /** Fotka, na které se právě kreslí nebo upravuje rámeček; jinak klepnutí fotku zvětšuje. */
  let framing = $state<number | null>(null);
  const framingNow = $derived(!locked && images.length > 0 && framing === images[current]);
  function setFrame(rect: Rect | null) {
    const media = images[current];
    frames = [...frames.filter((f) => f.media !== media), ...(rect ? [{ media, ...rect }] : [])];
  }

  /** „Označit zápis“ a „Označit znovu“: nový rámeček vznikne až tažením, do té doby platí
   *  dosavadní. Kdo tlačítko stiskne klávesnicí, dostane rámeček hned a upraví ho šipkami. */
  function toggleDrawing(e: MouseEvent) {
    if (e.detail !== 0 || framingNow) {
      framing = framingNow ? null : images[current];
      return;
    }
    if (!frame) setFrame(START);
    tick().then(() => root?.querySelector<HTMLElement>("[data-frame]")?.focus());
  }

  /** Escape při označování skončí jen to, dosavadní rámeček i okno zůstanou. */
  function escapeEditing(e: KeyboardEvent) {
    if (e.key !== "Escape" || !framingNow || !root) return;
    const open = document.querySelectorAll('[role="dialog"][aria-modal="true"]');
    if (!open[open.length - 1]?.contains(root) || (e.target as HTMLElement).matches?.("input, textarea")) return;
    e.preventDefault();
    framing = null;
  }

  // ───── co zápis dokládá ─────

  let found = $state.raw<RecordGroup[]>([]);
  let loaded = $state(false);
  /** Bez údajů, které už nabízí formulář. */
  const groups = $derived(
    found.map((x) => ({ ...x, items: x.items.filter((i) => !skipped(x, i.event)) })).filter((x) => x.items.length),
  );
  let others = $state<number[]>([]);
  /** Co uživatel sám zaškrtl nebo odškrtl. */
  let marks = $state<Record<string, boolean>>({});
  let hereMark = $state(untrack(() => own.some((f) => f.here && f.checked)));
  const wasLinked = new Set((start.link ?? []).map(targetKey));
  const wasUnlinked = new Set((start.unlink ?? []).map(targetKey));

  $effect(() => {
    const args = {
      people: $state.snapshot(people),
      family,
      others: $state.snapshot(others),
      citation: detached ? null : (shareWith ?? start.id ?? null),
      share: detached || shareWith !== null ? null : share,
    };
    invoke<RecordGroup[]>("record_targets", args)
      .then((g) => ((found = g), (loaded = true)))
      .catch((e) => (error = errorText(e)));
  });

  /** Údaj z jádra, který už nabízí formulář. */
  function skipped(g: RecordGroup, event: number | null): boolean {
    if (event !== null) return ownEvents.includes(event);
    return ownGeneral && g.relation === "self";
  }

  type Item = RecordGroup["items"][number];
  const keyOf = (g: RecordGroup, i: Item) => targetKey({ event: i.event, person: g.person.id });
  const baseOf = (g: RecordGroup, i: Item) => {
    const key = keyOf(g, i);
    if (detached) return false;
    return (i.checked || wasLinked.has(key)) && !wasUnlinked.has(key);
  };
  const itemOn = (g: RecordGroup, i: Item) => marks[keyOf(g, i)] ?? baseOf(g, i);
  const ownOn = (f: OwnFact) => (f.here ? hereMark : (marks[f.key] ?? (taken ? f.citations.some((c) => sameContent(c, taken!)) : f.checked && !detached)));
  const mark = (key: string, on: boolean) => (marks = { ...marks, [key]: on });

  /** Událost mimo formulář podle klíče. */
  const eventOf = (key: string | undefined) => groups.flatMap((g) => g.items.map((i) => ({ key: keyOf(g, i), event: i.event }))).find((x) => x.key === key)?.event ?? null;

  const relationText = (g: RecordGroup) => {
    const who = g.person.name || tx().noName;
    const lead = { father: tx().father, mother: tx().mother, parent: tx().parent, self: "", other: "" }[g.relation];
    return lead ? `${lead} ${who}` : who;
  };
  /** Údaje osoby z formuláře a k nim události jejích svazků (sňatek) z jádra. */
  const selfGroups = $derived(groups.filter((g) => g.relation === "self"));
  const nextGroups = $derived(groups.filter((g) => g.relation !== "self"));

  /** U rodičů se ukáže jen pár údajů, zbytek po rozbalení. Matrika u nich uvádí hlavně
   *  povolání a bydliště, ty jsou proto první. */
  const SHORT = 3;
  let expanded = $state(new Set<number>());
  const FIRST = ["occupation", "residence"];
  const ordered = (g: RecordGroup) =>
    g.relation === "self" || g.relation === "other" ? g.items : [...g.items].sort((a, b) => Number(FIRST.includes(b.kind ?? "")) - Number(FIRST.includes(a.kind ?? "")));
  const visible = (g: RecordGroup) =>
    g.relation === "self" || g.relation === "other" || expanded.has(g.person.id) || g.items.length <= SHORT + 1
      ? ordered(g)
      : ordered(g).filter((i, n) => n < SHORT || itemOn(g, i));

  /** Zaškrtnuté údaje v pořadí v okně. */
  const facts = $derived<Fact[]>([
    ...own.filter(ownOn),
    ...groups.flatMap((g) => g.items.filter((i) => itemOn(g, i))),
  ]);
  const ownCount = $derived(own.filter(ownOn).length);
  const anyChecked = $derived(inForm ? ownCount > 0 : facts.length > 0);
  const isShared = $derived((share !== null || shareWith !== null) && facts.length > 1 && !isNew);

  // ───── hlavní událost: o čem zápis je ─────

  /** Zaškrtnuté události; osoba obecně hlavní být nemůže. `was` = hlavní je už teď.
   *  Volba z rozepsané karty (`main_at`) ještě nemusí být uložená, má proto přednost. */
  const mains = $derived([
    ...own.filter((f) => f.kind !== null && ownOn(f)).map((f) => ({ key: f.here ? HERE : f.key, was: wasMain(f) })),
    ...groups.flatMap((g) => g.items.filter((i) => i.event !== null && itemOn(g, i)).map((i) => ({ key: keyOf(g, i), was: !detached && (start.main_at ? i.event === start.main_at : i.main) }))),
  ]);
  function wasMain(f: OwnFact): boolean {
    if (detached) return false;
    if (taken) return f.citations.some((c) => !!c.main && sameContent(c, taken!));
    if (f.here) return !isNew && !!start.main;
    const key = recordKey(start);
    return !!key && f.citations.some((c) => !!c.main && recordKey(c) === key);
  }
  let mainMark = $state<string | null>(null);
  /** Zvolená, dosavadní, jinak ta, u které se okno otevřelo (je první). */
  const mainKey = $derived((mains.find((m) => m.key === mainMark) ?? mains.find((m) => m.was) ?? mains[0])?.key);

  let picking = $state(false);
  let picked = $state<number | null>(null);
  function addPerson() {
    if (picked !== null && !groups.some((g) => g.person.id === picked)) others = [...others, picked];
    picking = false;
  }

  function detach() {
    detached = true;
    share = null;
    shareWith = null;
    marks = {};
    hereMark = true;
  }

  // ───── pramen ─────

  let notice = $state("");
  /** Kniha z názvu souboru nebo adresy, kterou rodokmen nezná. */
  let missing = $state<ImageName | null>(null);
  /** Políčka nové knihy jsou rozbalená; zabalená je vidět jen názvem, archivem a signaturou. */
  let bookOpen = $state(false);
  /** Mění se s každou novou knihou, aby formulář začal znovu. */
  let bookNo = $state(0);
  /** Archiv, druh nebo obec se předvyplnily samy. */
  let prefilled = $state.raw<Pick<SourceData, "repository" | "scope"> | null>(null);
  let editing = $state(false);
  const bookCheck = new BookCheck();
  /** Řádek, podle kterého se vybrala kniha z rodokmenu; jde z něj přesto založit nová. */
  let knownLine = $state.raw<CitationHeader | null>(null);
  /** Kniha, místo které chce uživatel založit novou. */
  let declined = $state<number | null>(null);

  const source = $derived(chosen.type === "source" ? realSource(chosen.id) : undefined);
  const sourceTitle = $derived(
    chosen.type === "source" ? (source?.title ?? "") : chosen.type === "new" ? chosen.data.title : chosen.type === "document" ? tx().document : "",
  );
  /** Kniha v jednom řádku pod výběrem: název jen u nové, u vybrané ho ukazuje políčko. */
  const bookLine = $derived(
    chosen.type === "new"
      ? [chosen.data.title, chosen.data.repository, chosen.data.call_number].map((x) => x.trim()).filter(Boolean).join(", ")
      : [source?.repository, source?.call_number].filter(Boolean).join(", "),
  );
  /** Údaj, podle kterého se nabízejí knihy: ten, u kterého se okno otevřelo, jinak první zaškrtnutý. */
  const about = $derived(own.find((f) => f.here && f.kind) ?? facts.find((f) => f.kind) ?? null);
  const query = $derived(about ? { kind: about.kind ?? "", date: about.date, place: about.place } : null);
  const queryText = $derived(
    about ? [[factLabel({ ...about, date: "", place: "", description: "" }), yearOf(about.date)].filter(Boolean).join(" "), about.place.split(",")[0].trim()].filter(Boolean).join(", ") : "",
  );

  /** Strana je prázdná nebo jen předvyplněný začátek („fol.“, „snímek“). */
  function pageUntouched(): boolean {
    const p = page.trim();
    return !p || p === tx().imagePage("").trim() || sourcesState.list.some((s) => pagePrefix(s.last_page).trim() === p);
  }

  function setSource(id: number) {
    const s = realSource(id);
    if (s?.document) {
      chosen = chosenFrom(id);
      page = pageUntouched() ? "" : page;
      return;
    }
    chosen = { type: "source", id };
    if (pageUntouched()) page = pagePrefix(s?.last_page ?? "");
  }

  function pick(id: number) {
    knownLine = null;
    notice = "";
    missing = null;
    setSource(id);
  }

  /** Rozbalí políčka nové knihy přímo v okně. */
  function openBook(data: Partial<SourceData>, guess: typeof prefilled = null) {
    notice = "";
    missing = null;
    prefilled = guess;
    knownLine = null;
    declined = null;
    chosen = { type: "new", data: { ...emptySource(), ...data } };
    bookNo++;
    bookOpen = true;
  }

  /** Nová kniha: co není v `known`, se předvyplní podle události a naposledy použité knihy. */
  async function startBook(known: Partial<SourceData> | null) {
    const guess = await newBookFor(query);
    // napsaný název určuje rozsah sám
    const scope = known?.scope ? { ...guess.scope, places: known.scope.places } : known?.title ? emptySource().scope : guess.scope;
    const title = known?.title ?? composeTitle(scope, tx().kindShort, tx().registerWord, tx().volumeOf);
    const repository = known?.repository || guess.repository;
    const filled = (!known?.repository && !!repository) || scope.kinds.length > 0 || scope.places.length > 0;
    openBook({ ...known, title, scope, repository }, filled ? { repository: guess.repository, scope: structuredClone(scope) } : null);
  }

  let pageBefore = "";
  /** Strana z řádku vloženého do názvu; prázdná = vložení se vrátilo. */
  function pagePasted(text: string) {
    if (text) pageBefore = page;
    page = text || pageBefore;
  }

  function clearSource() {
    chosen = { type: "none" };
    notice = "";
    missing = null;
    if (pageUntouched()) page = "";
  }

  function toDocument() {
    notice = "";
    missing = null;
    if (pageUntouched()) page = "";
    chosen = { type: "document", id: null, kind: "", custom: false, repository: "" };
  }

  const who = $derived(name || selfGroups.map((g) => g.person.name).filter(Boolean).join(tx().and) || groups.find((g) => g.items.some((i) => itemOn(g, i)))?.person.name || "");
  /** Název dokumentu; u uloženého se mění jen druh na začátku, zbytek mohl uživatel přepsat. */
  const docTitle = $derived.by(() => {
    if (chosen.type !== "document") return "";
    const kind = chosen.kind.trim() || tx().document;
    const saved = chosen.id !== null ? realSource(chosen.id) : undefined;
    if (saved) return saved.title.startsWith(saved.document) ? kind + saved.title.slice(saved.document.length) : saved.title;
    const code = DOCUMENT_KINDS.find((k) => tx().documentKinds[k] === kind) ?? null;
    return documentTitle(kind, who, documentYear(code, facts));
  });

  /** Založí nebo upraví pramen a vrátí jeho číslo (0 = zatím bez knihy, null = uživatel se vrací
   *  k úpravám). Kniha, která už v rodokmenu je, se podruhé nezaloží. */
  const unsavedSource = (data: SourceData) => () => ({ title: data.title, lines: [] });

  async function saveSource(ask: boolean): Promise<number | null> {
    if (chosen.type === "source") return chosen.id;
    if (chosen.type === "none") return 0;
    let id: number | null = null;
    let data: SourceData;
    if (chosen.type === "new") {
      data = $state.snapshot(chosen.data) as SourceData;
      if (!anythingFilled(data)) return 0;
      data.title = fallbackTitle(data, tx().kindShort, tx().registerWord, tx().volumeOf, tx().signShort, tx().untitled);
      const known = await bookCheck.settle(data, declined, ask);
      if (known === "cancel") return null;
      if (known !== "new") {
        chosen = { type: "source", id: known };
        return known;
      }
    } else {
      const saved = chosen.id !== null ? realSource(chosen.id) : undefined;
      id = saved?.id ?? null;
      data = { ...(saved ? sourceData(saved) : emptySource()), title: docTitle, document: chosen.kind.trim() || tx().document, repository: chosen.repository.trim() };
      if (saved && JSON.stringify(data) === JSON.stringify(sourceData(saved))) return saved.id;
    }
    if (id !== null) await trackSave(unsavedSource(data), () => invoke<Edited<null>>("source_update", { id, data }));
    else {
      id = (await trackSave(unsavedSource(data), () => invoke<Edited<number>>("source_create", { data }))).value;
      // při opakovaném uložení po chybě se pramen nezaloží podruhé
      if (chosen.type === "new") chosen = { type: "source", id };
      else chosen.id = id;
    }
    await reloadSources();
    return id;
  }

  // ───── pramen a strana z názvu snímku, z adresy a z prvního řádku textu ─────

  const readName = (path: string) => invoke<ImageName | null>("source_from_image_name", { path }).catch(() => null);

  /** „snímek 63“, k dalšímu snímku téhož zápisu „snímek 63, 64“. */
  function withImage(text: string, image: number | null): string {
    if (image === null) return text;
    const lead = tx().imagePage("");
    const numbers = text.startsWith(lead) ? text.slice(lead.length) : "";
    if (!/^\d+(, \d+)*$/.test(numbers)) return text.trim() ? text : tx().imagePage(String(image));
    return numbers.split(", ").includes(String(image)) ? text : `${text}, ${image}`;
  }

  async function useFileName(path: string) {
    const found = await readName(path);
    if (!found || shareWith !== null) return;
    if (chosen.type === "none") {
      if (found.existing !== null) {
        const untouched = pageUntouched();
        chosen = { type: "source", id: found.existing };
        if (untouched) page = "";
        notice = tx().fileFound(realSource(found.existing)?.title ?? "");
      } else if (found.complete) {
        const word = found.index ? tx().indexWord : tx().registerWord;
        const title = composeTitle(found.data.scope, tx().kindShort, word, tx().volumeOf);
        openBook({ ...found.data, title });
        bookOpen = false;
        notice = tx().fileNew(title);
      } else {
        missing = found;
        notice = tx().fileUnknownBook(found.data.call_number);
      }
      page = withImage(pageUntouched() ? "" : page, found.image);
    } else if (chosen.type === "source" ? found.existing === chosen.id : chosen.type === "new" && found.data.call_number === chosen.data.call_number) {
      page = withImage(pageUntouched() ? "" : page, found.image);
    }
  }

  let addressTimer: ReturnType<typeof setTimeout> | undefined;
  /** Adresa snímku v Acta Publica: kniha a číslo snímku. */
  function addressChanged() {
    clearTimeout(addressTimer);
    addressTimer = setTimeout(async () => {
      const text = url;
      if (!text.includes("actapublica")) return;
      const found = await readName(text.trim());
      if (!found || url !== text) return;
      const lead = tx().imagePage("");
      const own = !pageUntouched() && !(page.startsWith(lead) && /^\d+$/.test(page.slice(lead.length)));
      if (found.existing !== null) chosen = { type: "source", id: found.existing };
      if (!own && found.image !== null) page = tx().imagePage(String(found.image));
      missing = found.existing === null ? found : null;
      notice = found.existing === null
        ? tx().addressUnknownBook(found.data.call_number)
        : tx().addressFound(realSource(found.existing)?.title ?? "", !own && found.image !== null);
    }, 300);
  }

  let header = $state<CitationHeader | null>(null);
  let headerTimer: ReturnType<typeof setTimeout> | undefined;
  function textChanged() {
    // přepis smazaný při psaní se u fotky nesbalí pod rukama
    if (images.length) textOpen = true;
    clearTimeout(headerTimer);
    headerTimer = setTimeout(async () => {
      header = await invoke<CitationHeader | null>("citation_header", { text: note }).catch(() => null);
    }, 300);
  }
  const headerSource = $derived(header?.existing ?? null);
  /** Nabídka z textu má smysl, jen když by se něco změnilo. */
  const headerUseful = $derived(
    !!header && ((!!header.page && header.page !== page.trim()) || headerSource === null || chosen.type !== "source" || chosen.id !== headerSource),
  );
  function fillFromHeader() {
    const from = header;
    header = null;
    if (from) useLine(from);
  }

  /** Popis zápisu v jednom řádku: známou knihu vybere, jinak rozbalí novou s vyplněnými políčky. */
  async function useLine(line: CitationHeader) {
    if (line.existing !== null) pick(line.existing);
    if (line.page) page = line.page;
    if (line.existing !== null) {
      notice = tx().lineFound(realSource(line.existing)?.title ?? "");
      knownLine = line;
      return;
    }
    await openLine(line);
  }

  /** „Přesto založit novou“: z téhož řádku se rozbalí nová kniha. */
  async function addAnyway(line: CitationHeader) {
    await openLine(line);
    declined = line.existing;
  }

  /** Rozbalí novou knihu vyplněnou podle řádku. */
  async function openLine(line: CitationHeader) {
    if (chosen.type === "new" && fold(chosen.data.title) === fold(line.title)) {
      // tatáž rozepsaná kniha: jen se doplní, co v ní chybí
      const book = chosen.data;
      for (const k of ["repository", "call_number", "note"] as const) if (!book[k].trim()) book[k] = line[k];
      return;
    }
    const scope = await scopeOfEntry(line.title, query?.kind);
    const title = scope ? composeTitle(scope, tx().kindShort, tx().registerWord, tx().volumeOf) : line.title;
    const { repository, call_number, note } = line;
    openBook({ title, repository, call_number, note, ...(scope ? { scope } : {}) });
  }

  /** Číslo snímku se jen doplní, napsaná strana zůstane. */
  const takeImage = (image: number | null) => (page = withImage(pageUntouched() ? "" : page, image));

  /** Stránka zkopírovaná na webu archivu: známou knihu vybere, jinak rozbalí novou. */
  function useArchivePage({ data, existing, index, image }: ArchiveRecord) {
    if (existing !== null) {
      pick(existing);
      notice = tx().lineFound(realSource(existing)?.title ?? "");
    } else openBook({ ...data, title: composeTitle(data.scope, tx().kindShort, index ? tx().indexWord : tx().registerWord, tx().volumeOf) });
    takeImage(image);
  }

  /** Stránka zkopírovaná z webu archivu, vložená do výběru pramene nebo do názvu nové knihy. */
  async function takeWebPage(text: string): Promise<boolean> {
    const found = await invoke<ArchiveRecord | null>("source_from_archive", { text }).catch(() => null);
    if (found) useArchivePage(found);
    return !!found;
  }

  /** Text vložený nebo napsaný do výběru pramene. Vrátí, jestli si ho okno vzalo. */
  async function takeLine(text: string): Promise<boolean> {
    const long = text.includes("\n");
    if (long && (await takeWebPage(text))) return true;
    const line = await invoke<CitationHeader | null>("citation_header", { text }).catch(() => null);
    if (line) await useLine(line);
    // víc řádků je celý přepis (kurzor je po otevření okna v prameni), do prázdného patří celý
    const transcript = long && !note.trim();
    if (transcript) addText(text);
    return !!line || transcript;
  }

  // ───── fotky ─────

  let root = $state<HTMLDivElement | null>(null);
  let working = $state(0);
  let dropping = $state(false);
  /** Čeká se na originály z aplikace Fotky. */
  let fetching = $state(false);
  let viewing = $state<number | null>(null);
  let existing = $state(false);
  let photoMessage = $state("");
  /** Text vložený mimo políčka, když už přepis něco obsahuje: čeká, jestli se má připojit. */
  let pastedText = $state("");
  let error = $state("");
  /** Hlášky o fotkách, které už v rodokmenu byly, podle čísla fotky. */
  let notes = $state<Record<number, string>>({});

  function addImage(id: number, same: SameMedia | null) {
    const at = images.indexOf(id);
    if (at >= 0) {
      notes[id] = mediaTx().sameHere(same ? sameKind(same) : "photo");
      current = at;
      return;
    }
    images = [...images, id];
    current = images.length - 1;
    if (same) notes[id] = mediaTx().sameUsed(sameKind(same), sameWhere(same));
    else delete notes[id];
  }

  const imageName = () => [chosen.type === "document" ? docTitle : sourceTitle, page.trim()].filter(Boolean).join(", ");

  async function add(what: File | string, shrink: boolean) {
    if (locked) return;
    working++;
    photoMessage = pastedText = "";
    error = "";
    try {
      let added: AddedImage;
      if (typeof what === "string") {
        await useFileName(what);
        added = await addImageFile(what, imageName(), shrink);
      } else {
        const type = (what.type.split("/")[1] ?? "png").replace("jpeg", "jpg");
        const bytes = new Uint8Array(await what.arrayBuffer());
        added = (await invoke<Edited<AddedImage>>("source_add_image", bytes, { headers: { "file-type": type, title: encodeURIComponent(imageName()) } })).value;
      }
      addImage(added.id, added.same);
      if (typeof what === "string" && isPreview(what)) notes[added.id] = [notes[added.id], mediaTx().previewOnly].filter(Boolean).join(" ");
    } catch (e) {
      error = errorText(e);
    } finally {
      working--;
    }
  }
  async function addAll(list: (File | string)[]) {
    // soubory z disku: jeden dotaz na všechny; výřez ze schránky zmenší jádro samo
    const paths = list.filter((x) => typeof x === "string");
    working++;
    const shrink = locked ? [] : await chooseShrink(paths);
    working--;
    for (const x of list) await add(x, typeof x === "string" && shrink.includes(x));
  }
  async function drop(paths: string[]) {
    working++;
    const files = await droppedOriginals(paths, (on) => (fetching = on));
    working--;
    await addAll(files.paths.filter(isImagePath));
  }
  const pickPhotos = async () => addAll(await pickFiles(true).catch(() => []));

  function removeImage(id: number) {
    images = images.filter((x) => x !== id);
    frames = frames.filter((f) => f.media !== id);
    delete notes[id];
    current = Math.max(0, Math.min(current, images.length - 1));
  }

  /** Má zápis výřez, nebo stranu s rámečkem, ze které se výřez vystřihne? */
  let cropPossible = $state(false);
  $effect(() => {
    const asked = { images: $state.snapshot(images), frames: $state.snapshot(frames) };
    cropPossible = false;
    if (locked || !asked.images.length || (asked.images.length === 1 && !asked.frames.length)) return;
    let wanted = true;
    invoke<boolean>("record_crop_possible", asked).then((yes) => wanted && (cropPossible = yes), () => {});
    return () => (wanted = false);
  });
  async function keepCrop() {
    working++;
    error = "";
    try {
      const kept = (await invoke<Edited<{ images: number[]; frames: ImageFrame[] }>>("record_keep_crop", { images, frames })).value;
      images = kept.images;
      frames = kept.frames;
      framing = null;
      current = 0;
    } catch (e) {
      error = errorText(e);
    } finally {
      working--;
    }
  }

  function useRecord(e: CitationEntry) {
    shareWith = e.citation;
    taken = { source: e.source, page: e.page, url: e.url, note: e.note, images: [...e.images], frames: [...e.frames] };
    chosen = chosenFrom(e.source);
    page = e.page;
    url = e.url;
    note = e.note || note;
    textOpen = !!note;
    images = [...e.images];
    frames = [...e.frames];
    current = 0;
    notice = "";
    missing = null;
  }

  /** Je tohle okno nejvýš? (Nad ním může být nový pramen, výběr osoby …) */
  function onTop(): boolean {
    const open = document.querySelectorAll('[role="dialog"][aria-modal="true"]');
    return !!root && !!open[open.length - 1]?.contains(root);
  }

  /** Připíše text do přepisu a ukáže, kam šel. */
  function addText(text: string) {
    note = [note.trimEnd(), text].filter(Boolean).join("\n");
    textOpen = true;
    photoMessage = pastedText = "";
    textChanged();
    tick().then(() => root?.querySelector(".field.text textarea")?.scrollIntoView({ block: "nearest" }));
  }

  function onpaste(e: ClipboardEvent) {
    if (!onTop() || locked) return;
    const pasted = clipboardImages(e);
    // zaškrtávátko, na které se naposledy klepnulo, text nepřijme
    const field = e.target instanceof HTMLTextAreaElement || (e.target instanceof HTMLInputElement && e.target.type !== "checkbox");
    // Text (třeba z Wordu) s obrázkem se do políčka vloží jako text. Obrázek zkopírovaný na webu
    // nebo ze složky má u sebe jen svou adresu či jméno souboru, ten je pořád fotka.
    const text = e.clipboardData?.getData("text/plain").trim() ?? "";
    const isText = !!text && !/^(https?|file):\/\/\S+$/.test(text) && !pasted.some((f) => f.name === text);
    if (pasted.length && !(field && isText)) {
      e.preventDefault();
      addAll(pasted);
    } else if (!field) {
      photoMessage = pastedText = "";
      if (/^https?:\/\/\S+$/.test(text) && !url.trim()) {
        e.preventDefault();
        url = text;
        addressChanged();
      } else if (!text || e.clipboardData?.files.length || /^file:\/\//.test(text)) {
        // nic, nebo soubor, který není obrázek (i ten má u sebe svůj název jako text)
        photoMessage = withKeys(tx().pasteNoImage);
      } else {
        e.preventDefault();
        if (note.trim()) pastedText = text;
        else addText(text);
      }
    }
  }

  onMount(() => {
    addAll([...files, ...paths]);
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        const on = p.type !== "leave" && onTop() && !locked;
        dropping = on && p.type !== "drop";
        if (on && p.type === "drop") drop(p.paths.filter(isImagePath));
      })
      .then((u) => (unlisten = u))
      .catch(() => {});
    return () => unlisten?.();
  });

  // ───── uložení ─────

  const hasSource = $derived(chosen.type === "new" ? anythingFilled(chosen.data) : chosen.type !== "none");
  const anything = $derived(
    images.length > 0 || !!note.trim() || !!url.trim() || hasSource || (!!page.trim() && !pageUntouched()),
  );
  let saving = $state(false);
  const ready = $derived(!locked && !saving && !working && anything && anyChecked);

  const snapshot = () => JSON.stringify([page, url, note, images, frames, chosen, marks, hereMark, detached, shareWith, mainMark]);
  const before = untrack(snapshot);
  const dirty = () => !locked && snapshot() !== before && (anything || !isNew);

  let running: Promise<boolean> | undefined;
  /** `ask`: smí se zeptat (při výměně rodokmenu a konci programu ne). */
  async function save(ask = true): Promise<boolean> {
    if (!ready) return false;
    saving = true;
    error = "";
    try {
      const id = await saveSource(ask);
      if (id === null) return false;
      const link: RecordTarget[] = [];
      const unlink: RecordTarget[] = [];
      let elsewhere = 0;
      for (const g of groups)
        for (const i of g.items) {
          const on = itemOn(g, i);
          const target = i.event !== null ? { event: i.event } : { person: g.person.id };
          if (on) elsewhere++;
          if (on && (detached || !i.checked)) link.push(target);
          if (!on && !detached && i.checked) unlink.push(target);
        }
      // než se načte, u čeho zápis je, není hlavní událost jistá
      const mainKnown = mainMark !== null || loaded || (isNew && !taken);
      const result: Citation = {
        id: start.id ?? null,
        source: id,
        page: page.trim(),
        url: url.trim(),
        note: note.trim(),
        images: $state.snapshot(images),
        frames: $state.snapshot(frames),
        share,
        share_with: shareWith,
        link,
        unlink,
        main_at: mainKnown ? eventOf(mainKey) : null,
      };
      await onsave({ record: result, own: new Set(own.filter((f) => !f.here && ownOn(f)).map((f) => f.key)), here: hereMark, elsewhere, detached, picked: taken, main: mainKnown ? mainKey : undefined });
      onclose();
      return true;
    } catch (e) {
      error = errorText(e);
      return false;
    } finally {
      saving = false;
    }
  }

  // Výměna rodokmenu a konec programu: rozepsaný zápis se uloží do původního rodokmenu.
  // Čeká-li uložení na odpověď o známé knize, založí se nová, aby se o zápis nepřišlo.
  onMount(() =>
    onLeave(() => {
      if (!dirty() || !canSave(epoch)) return;
      if (!bookCheck.open) return save(false);
      bookCheck.open.answer("new");
      return running;
    }),
  );

  const hint = $derived.by(() => {
    if (locked) return tx().recordLocked;
    if (!anyChecked) return inForm ? tx().checkOwn : tx().checkSome;
    if (chosen.type === "document") return tx().savedAs(docTitle);
    return hasSource ? "" : tx().bookLater;
  });
  /** „Telč 1885“ je hledání, ne název knihy: do nového pramene přejde jen obec. */
  function fromSearch(text: string): Partial<SourceData> | null {
    const place = text.match(/^(\p{Lu}[\p{L}. -]*?)[\s,]+\d{4}$/u)?.[1];
    if (place && place.split(/\s+/).length <= 3 && !/matri/i.test(place)) return { scope: { ...emptySource().scope, places: [place] } };
    return text ? { title: text } : null;
  }

  const keys = isMac ? "⌘ V" : "Ctrl V";

  /** Nový zápis začíná pramenem: ten bývá první, co má uživatel zkopírované. */
  const focusSource = untrack(() => isNew && !locked && chosen.type === "none");
  /** S vybraným pramenem a bez fotky se začíná psát rovnou do textu. */
  // svelte-ignore state_referenced_locally
  let focusText = isNew && !focusSource && !files.length && !paths.length && !images.length;
  /** Atribut autofocus prohlížeč provede až při vykreslení a vzal by kurzor políčku, do kterého
   *  uživatel mezitím klepl; tady se text zaměří hned, jak je okno na svém místě v stránce. */
  function focusFirst(node: HTMLTextAreaElement) {
    if (!focusText) return;
    focusText = false;
    tick().then(() => node.focus());
  }
</script>

<svelte:window onkeydowncapture={escapeEditing} {onpaste} />

{#snippet check(label: string, on: boolean, disabled: boolean, onchange: (v: boolean) => void, key = "")}
  <div class="fact">
    <label class="check" class:disabled><input type="checkbox" checked={on} {disabled} onchange={(e) => onchange(e.currentTarget.checked)} /> <span>{label}</span></label>
    {#if key && on && mains.length > 1}
      {@const main = key === mainKey}
      <button type="button" class="star" class:on={main} aria-pressed={main} aria-label="{tx().mainFact}: {label}" title={tx().mainFactTitle} onclick={() => (mainMark = key)}>{main ? "★" : "☆"}{#if main}<small>{tx().mainFact}</small>{/if}</button>
    {/if}
  </div>
{/snippet}

<!-- osoba obecně je až za událostmi osoby (i za jejím sňatkem z jádra) -->
{#snippet ownGeneralFact()}
  {#each own.filter((f) => f.kind === null && !f.here) as f (f.key)}
    {@render check(factLabel(f), ownOn(f), false, (v) => mark(f.key, v))}
  {/each}
{/snippet}

<!-- první i další fotka se přidávají stejně -->
{#snippet photoWays(label: string)}
  {#if fetching}
    <span role="status">{mediaTx().fetchingPhotos}</span>
  {:else if working}
    {tx().pasteBusy}
  {:else if pastedText}
    <span role="status">{tx().pasteText}</span>
    <button type="button" class="link" onclick={() => addText(pastedText)}>{tx().pasteTextAdd}</button>
    <button type="button" class="link" onclick={pickPhotos}>{tx().pickFile}</button>
  {:else if photoMessage}
    <span role="status">{photoMessage}</span>
    <button type="button" class="link" onclick={pickPhotos}>{tx().pickFile}</button>
  {:else}
    <b>{label}</b> <kbd>{keys}</kbd>, {tx().photoDrop}
    <button type="button" class="link" onclick={pickPhotos}>{tx().pickFile}</button>
    <button type="button" class="link" onclick={() => (existing = true)}>{tx().pickExistingLink}</button>
  {/if}
{/snippet}

{#snippet textField(rows: number)}
  <label class="field text">{tx().recordText}
    <textarea use:focusFirst {rows} bind:value={note} disabled={locked} placeholder={tx().recordTextPlaceholder} oninput={textChanged}></textarea>
  </label>
  {#if headerUseful && header}
    <p class="notice">{tx().headerFound(header.title, header.call_number, header.page)} <button class="link" onclick={fillFromHeader}>{tx().headerFill}</button></p>
  {/if}
{/snippet}

<Modal title={tx().recordTitle} {onclose} {dirty} huge>
  <div class="layout" class:dropping bind:this={root} data-drop-target="record">
    <div class="left">
      {#if images.length}
        <!-- nad fotkou, aby byl pokyn vidět bez posouvání; data-* drží výšku, aby fotka neposkočila -->
        {#if !locked}<p class="hint top" data-a={tx().photoHint(false)} data-b={tx().photoHint(true)}><span>{framingNow ? tx().frameHint : tx().photoHint(!!frame)}</span></p>{/if}
        {#key images[current]}
          <FrameBox media={images[current]} {frame} drawing={framingNow} {locked} onframe={setFrame} ondone={() => (framing = null)} onzoom={() => (viewing = images[current])} />
        {/key}
        {#if images.length > 1}
          <div class="pages">
            <p class="hint">{tx().photoSwitch(current + 1, images.length)}</p>
            {#each images as id, i (id)}
              <button type="button" class="page" class:on={i === current} aria-label={tx().photoN(i + 1)} title={tx().photoN(i + 1)} onclick={() => ((current = i), (framing = null))}>
                <img src={imageUrl(id)} alt="" /><span>{i + 1}</span>
              </button>
            {/each}
          </div>
        {/if}
        <div class="buttons">
          {#if !locked}
            <!-- data-wide drží šířku, aby se tlačítka při přepnutí neposunula -->
            <button type="button" class="mark" class:primary={framingNow} aria-pressed={framingNow} data-wide="▭ {tx().frameAgain}" onclick={toggleDrawing}>
              ▭ {frame ? tx().frameAgain : tx().frameAdd}
            </button>
          {/if}
          <button type="button" onclick={() => (viewing = images[current])}>{tx().zoomPhoto}</button>
          {#if !locked}
            <!-- místo pro tlačítka, která rámeček přidá: řádek se nesmí zalomit a fotka poskočit -->
            {#if frame}<button type="button" onclick={() => (setFrame(null), (framing = null))}>{tx().frameRemove}</button>
            {:else}<span class="later" data-wide={tx().frameRemove}></span>{/if}
            {#if cropPossible}<button type="button" title={cx().recordTitle} disabled={working > 0} onclick={keepCrop}>{cx().recordButton}</button>
            {:else}<span class="later" data-wide={cx().recordButton}></span>{/if}
          {/if}
          {#if !locked}<button type="button" class="quiet" onclick={() => removeImage(images[current])}>{tx().removePhoto}</button>{/if}
        </div>
        {#if !locked}
          <div class="nophoto">
            {@render photoWays(tx().nextPhoto)}
          </div>
        {/if}
        {#each images as id, i (id)}
          {#if notes[id]}<p class="same" role="status">{#if images.length > 1}<b>{i + 1}</b> · {/if}{notes[id]}</p>{/if}
        {/each}
      {/if}
      <!-- jedno políčko bez fotky i s ní, aby psaní po vložení fotky pokračovalo na stejném místě -->
      {#if textShown}
        {@render textField(images.length ? Math.min(10, Math.max(3, note.split("\n").length)) : 10)}
      {:else if !locked}
        <button type="button" class="link add-text" onclick={() => (textOpen = true)}>{tx().addText}</button>
      {/if}
      {#if !images.length && !locked}
        <div class="nophoto">
          {@render photoWays(tx().photoOptional)}
        </div>
      {/if}
    </div>

    <div class="right">
      <!-- barevný rámeček: pramen je společný, všechno mimo něj patří jen k tomuto zápisu -->
      <section class="book" aria-label={tx().pickerLabel}>
        <h3>{tx().pickerLabel}{#if chosen.type !== "document"}<small>{tx().sharedPart}</small>{/if}</h3>
        <div class="source">
          <SourcePicker
            label={chosen.type === "new" ? tx().newBookLabel : sourceTitle}
            event={query}
            eventText={queryText}
            disabled={locked}
            focused={focusSource}
            onpick={pick}
            ondocument={toDocument}
            onnew={async (text) => {
              if (!text || !(await takeLine(text))) await startBook(fromSearch(text));
            }}
            online={takeLine}
            onclear={clearSource}
          />
          {#if source && !locked}<button type="button" class="link" title={tx().editSourceTitle} onclick={() => (editing = true)}>{tx().editSource}</button>{/if}
        </div>
        {#if notice}
          <p class="notice" role="status">{notice}{#if missing}{" "}<button type="button" class="link" onclick={() => startBook({ repository: missing!.data.repository, call_number: missing!.data.call_number })}>{tx().addressCreate}</button>{:else if knownLine && source?.id === knownLine.existing}{" "}<button type="button" class="link" onclick={() => knownLine && addAnyway(knownLine)}>{tx().lineAddAnyway}</button>{/if}</p>
        {/if}
        {#if source && bookLine}<p class="line">{bookLine}</p>{/if}
        {#if chosen.type === "new"}
          <button type="button" class="link fold" aria-expanded={bookOpen} onclick={() => (bookOpen = !bookOpen)}>
            <span aria-hidden="true">{bookOpen ? "▾" : "▸"}</span> {bookOpen || !bookLine ? tx().bookPart : bookLine}
          </button>
          <div class="fields" hidden={!bookOpen}>
            {#if prefilled}<p class="line">{tx().prefilled}</p>{/if}
            {#key bookNo}
              <SourceForm
                bind:data={() => (chosen as { data: SourceData }).data, (data) => (chosen = { type: "new", data })}
                inline
                eventKind={query?.kind}
                guess={prefilled}
                onexisting={pick}
                onknown={useLine}
                {declined}
                onpage={pagePasted}
                onimage={takeImage}
                onwebpage={takeWebPage}
              />
            {/key}
          </div>
        {/if}
        {#if chosen.type === "document"}
          <div class="field">
            <span class="lead">{tx().documentWhat}</span>
            <div class="chips">
              {#each kindTexts as k (k)}
                <button type="button" class="chip" class:on={!chosen.custom && chosen.kind === k} aria-pressed={!chosen.custom && chosen.kind === k} disabled={locked} onclick={() => { if (chosen.type === "document") { chosen.kind = k; chosen.custom = false; } }}>{k}</button>
              {/each}
              <button type="button" class="chip" class:on={chosen.custom} aria-pressed={chosen.custom} disabled={locked} onclick={() => { if (chosen.type === "document" && !chosen.custom) { chosen.kind = ""; chosen.custom = true; } }}>{tx().documentOther}</button>
            </div>
            {#if chosen.custom}<input class="custom" bind:value={chosen.kind} disabled={locked} placeholder={tx().documentOtherPlaceholder} />{/if}
          </div>
          <label class="field">{tx().documentWhere}<input bind:value={chosen.repository} disabled={locked} placeholder={tx().documentWherePlaceholder} /></label>
        {/if}
      </section>

      <h3 class="entry">{tx().entryPart}{#if chosen.type !== "document"}<small>{tx().entryPartNote}</small>{/if}</h3>
      {#if chosen.type === "document"}
        <label class="field">{tx().webLink}
          <span class="url"><input class="url" bind:value={url} disabled={locked} placeholder={tx().optional} oninput={addressChanged} /><OpenLink {url} /></span>
        </label>
      {:else}
        <div class="two">
          <label class="field">{tx().pageLabel}<input class="page" bind:value={page} disabled={locked} placeholder={tx().pagePlaceholder} /></label>
          <label class="field">{tx().webLink}
            <span class="url"><input class="url" bind:value={url} disabled={locked} placeholder={tx().optional} oninput={addressChanged} /><OpenLink {url} /></span>
          </label>
        </div>
      {/if}

      <fieldset class="facts" disabled={locked} aria-labelledby="record-facts">
        <div class="title" id="record-facts">{tx().documents}</div>
        {#each own.filter((f) => f.kind !== null || f.here) as f (f.key)}
          {@render check(factLabel(f), ownOn(f), false, (v) => (f.here ? (hereMark = v) : mark(f.key, v)), f.kind === null ? "" : f.here ? HERE : f.key)}
        {/each}
        {#if !selfGroups.length}{@render ownGeneralFact()}{/if}
        {#each [...selfGroups, ...nextGroups] as g (g.person.id)}
          {#if g.relation !== "self" || selfGroups.length > 1 || !inForm}
            <p class="person">{relationText(g)}{#if g.locked} <span title={tx().personLocked}>🔒</span>{/if}</p>
          {/if}
          {#each visible(g) as i (keyOf(g, i))}
            {@render check(factLabel(i), itemOn(g, i), g.locked, (v) => mark(keyOf(g, i), v), i.event === null ? "" : keyOf(g, i))}
          {/each}
          {#if g === selfGroups.at(-1)}{@render ownGeneralFact()}{/if}
          {#if visible(g).length < g.items.length}
            <button type="button" class="link more" onclick={() => (expanded = new Set(expanded).add(g.person.id))}>▸ {tx().moreFacts(g.items.length - visible(g).length)}</button>
          {/if}
        {/each}
        <button type="button" class="link" onclick={() => ((picked = null), (picking = true))}>{tx().otherPerson}</button>
      </fieldset>
      {#if inForm && isShared && !detached}
        <button type="button" class="link detach" title={tx().detachTitle} onclick={detach}>{tx().detach}</button>
      {/if}
    </div>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#snippet footer()}
    <span class="foot">{hint}</span>
    <button onclick={onclose}>{locked ? tx().close : tx().cancel}</button>
    {#if !locked}<button class="primary" disabled={!ready} onclick={() => (running = save())}>{tx().save}</button>{/if}
  {/snippet}
</Modal>

<KnownBookAsk check={bookCheck} />
{#if editing && chosen.type === "source"}
  <EditSourceDialog id={chosen.id} onclose={() => (editing = false)} />
{/if}
{#if existing}
  <PickExistingDialog {people} {family} book={chosen.type === "source" ? chosen.id : null} records={isNew} onrecord={useRecord} onphoto={(id) => addImage(id, null)} onclose={() => (existing = false)} />
{/if}
{#if picking}
  <Modal title={tx().otherPersonTitle} onclose={() => (picking = false)}>
    <PersonPicker people={sourcesState.people} exclude={groups.map((g) => g.person.id)} bind:selected={picked} onpick={addPerson} />
    {#snippet footer()}
      <button onclick={() => (picking = false)}>{tx().cancel}</button>
      <button class="primary" disabled={picked === null} onclick={addPerson}>{tx().choosePerson}</button>
    {/snippet}
  </Modal>
{/if}
{#if viewing !== null}
  <ImageViewer
    id={viewing}
    ids={images}
    {frames}
    onerror={(m) => (error = m)}
    onclose={(last) => {
      current = Math.max(0, images.indexOf(last));
      viewing = null;
    }}
  />
{/if}

<style>
  /* stálá výška, aby okno neposkakovalo, když přibude text nebo volby dokumentu */
  .layout { min-height: min(37rem, 68vh); align-content: start; display: grid; grid-template-columns: minmax(0, 1.55fr) minmax(19rem, 1fr); gap: 1.2rem; align-items: start; border-radius: 0.4rem; }
  .layout.dropping { outline: 3px dashed var(--accent); outline-offset: 0.4rem; }
  @media (max-width: 46rem) { .layout { grid-template-columns: minmax(0, 1fr); } }
  .left, .right { display: flex; flex-direction: column; gap: 0.7rem; min-width: 0; }
  .field { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); min-width: 0; }
  .lead { font-size: 0.85rem; color: var(--muted); }
  .field input, .field textarea { min-width: 0; box-sizing: border-box; width: 100%; }
  .field textarea { resize: vertical; }
  .two { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.3fr); gap: 0.6rem; }
  .book { display: flex; flex-direction: column; gap: 0.5rem; min-width: 0; padding: 0.6rem 0.75rem 0.7rem; border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--border)); border-left: 4px solid var(--accent); border-radius: 0.5rem; background: color-mix(in srgb, var(--accent) 7%, transparent); }
  h3 { margin: 0; font-size: 0.95rem; font-weight: 600; color: var(--ink); }
  h3 small { margin-left: 0.5rem; font-size: 0.8rem; font-weight: 400; color: var(--muted); }
  .entry { margin-top: 0.4rem; }
  .line { margin: 0; font-size: 0.8rem; color: var(--muted); overflow-wrap: anywhere; }
  .fold { align-self: flex-start; }
  .fields { display: flex; flex-direction: column; gap: 0.5rem; }
  .fields[hidden] { display: none; }
  .source { display: flex; align-items: center; gap: 0.6rem; }
  span.url { display: flex; align-items: center; }
  .hint { margin: 0; text-align: center; font-size: 0.85rem; color: var(--muted); }
  .top { display: grid; }
  .top::before, .top::after { content: attr(data-a); visibility: hidden; }
  .top::after { content: attr(data-b); }
  .top::before, .top::after, .top span { grid-area: 1 / 1; }
  .buttons { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; }
  .buttons button { font-size: 0.85rem; }
  .buttons .mark { padding: 0.3rem 0.7rem; }
  .mark::after { content: attr(data-wide); display: block; height: 0; overflow: hidden; visibility: hidden; }
  .later { visibility: hidden; font-size: 0.85rem; padding: 0.3rem 0.7rem; border: 1px solid transparent; }
  .later::after { content: attr(data-wide); }
  .quiet { margin-left: auto; border-color: transparent; background: transparent; color: var(--muted); }
  .pages { display: flex; flex-wrap: wrap; justify-content: center; gap: 0.35rem; }
  .pages .hint { flex-basis: 100%; }
  .pages .page { position: relative; padding: 0; width: 5.6rem; height: 4rem; overflow: hidden; border: 2px solid transparent; border-radius: 0.3rem; }
  .pages .page.on { border-color: var(--accent); }
  .pages img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .pages span { position: absolute; left: 0.15rem; bottom: 0.15rem; background: #000a; color: #fff; font-size: 0.7rem; padding: 0 0.3rem; border-radius: 0.2rem; }
  .nophoto { border: 1px dashed color-mix(in srgb, var(--accent) 45%, var(--border)); border-radius: 0.45rem; padding: 0.5rem 0.7rem; font-size: 0.85rem; color: var(--muted); display: flex; flex-wrap: wrap; gap: 0.2rem 0.45rem; align-items: baseline; }
  kbd { border: 1px solid var(--border); border-bottom-width: 2px; border-radius: 0.25rem; padding: 0 0.3rem; font-family: inherit; font-size: 0.8rem; background: var(--panel); margin-right: -0.4rem; }
  .same, .notice { margin: 0; padding: 0.35rem 0.6rem; border-radius: 0.35rem; font-size: 0.85rem; border-left: 3px solid var(--accent); background: color-mix(in srgb, var(--accent) 10%, transparent); color: var(--ink); }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; text-align: left; }
  .add-text, .detach { align-self: flex-start; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.35rem; }
  .chip { border-radius: 1rem; padding: 0.15rem 0.7rem; font-size: 0.85rem; }
  .chip.on { background: var(--accent); color: var(--accent-fg, #fff); border-color: var(--accent); }
  .custom { margin-top: 0.35rem; }
  .facts { border: none; margin: 0; padding: 0; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; gap: 0.25rem; }
  /* nadpis není <legend>: ten WebKit napoprvé započítá do výšky dvakrát a opraví to až při dalším
     překreslení (třeba po najetí myší), čímž pod ní posune tlačítko */
  .facts .title { font-size: 0.85rem; color: var(--muted); }
  .person { margin: 0.45rem 0 0; font-size: 0.85rem; font-weight: 600; }
  .facts .title + .person { margin-top: 0; }
  .check { display: flex; gap: 0.5rem; align-items: baseline; font-size: var(--font-size); color: var(--ink); overflow-wrap: anywhere; }
  .check input { flex: none; transform: translateY(0.1rem); }
  .check.disabled { color: var(--muted); }
  .fact { display: flex; gap: 0.5rem; align-items: baseline; }
  .star { flex: none; border: none; background: transparent; color: var(--muted); padding: 0 0.2rem; font-size: 1rem; line-height: 1; white-space: nowrap; }
  .star.on, .star:hover { color: var(--accent); }
  .star small { margin-left: 0.25rem; font-size: 0.8rem; }
  .facts > .link { margin-top: 0.3rem; }
  .foot { flex: 1; align-self: center; font-size: 0.85rem; color: var(--muted); }
  .error { color: var(--danger); margin: 0.6rem 0 0; }
</style>
