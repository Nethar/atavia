<script lang="ts">
  import { focusList, listKeys } from "$lib/features/person-fields/listKeys";
  import { shortcut, withKeys } from "$lib/keys";
  import { VirtualRows } from "$lib/virtualRows.svelte";
  import SideBar from "$lib/features/side-bar/SideBar.svelte";
  import { sideBar } from "$lib/features/side-bar/state.svelte";
  import Splitter from "$lib/features/person-fields/Splitter.svelte";
  import { LIST_WIDTH, listWidthFor, loadLayout, saveLayout } from "$lib/features/person-fields/layout";
  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "$lib/fileDialog";
  import { chooseTreeFile, isAtaviaFile } from "$lib/treeFile";
  import { showTreeInTitle } from "$lib/windowTitle";
  import type { Update } from "@tauri-apps/plugin-updater";
  import { relaunch } from "@tauri-apps/plugin-process";
  import { startPeriodicCheck } from "$lib/features/update-check/periodic";
  import { checkUpdate } from "$lib/features/update-check/offers";
  import { installNewest } from "$lib/features/update-check/latest";
  import { describeFailure, reportFailure } from "$lib/features/update-check/failure";
  import { feature as updateCheckFeature } from "$lib/features/update-check";
  import { currentPath } from "$lib/features/portable/place";
  import { isPortable, openPortablePage } from "$lib/features/portable/portable";
  import { tx as portableTx } from "$lib/features/portable/texts";
  import { onMount, tick, untrack } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import Modal from "$lib/Modal.svelte";
  import Icon from "$lib/Icon.svelte";
  import "$lib/theme.css";
  import "$lib/renameBridge";
  import PersonCardView from "$lib/PersonCardView.svelte";
  import CardName from "$lib/features/card-name/CardName.svelte";
  import PersonEditor from "$lib/PersonEditor.svelte";
  import SettingsDialog from "$lib/SettingsDialog.svelte";
  import HistoryAndBackups from "$lib/features/backups/HistoryAndBackups.svelte";
  import MissingFile from "$lib/features/backups/MissingFile.svelte";
  import type { BackupsTab } from "$lib/features/backups/backups";
  import HistoryPane from "$lib/features/history/HistoryPane.svelte";
  import TreeInfoDialog from "$lib/TreeInfoDialog.svelte";
  import { insertSnippet } from "$lib/snippets";
  import MenuBar from "$lib/menu/MenuBar.svelte";
  import { buildMenus } from "$lib/menu/layout";
  import { nameMode, setBirthSurnameMode, shownSurname } from "$lib/nameDisplay.svelte";
  import { tx as groupsTx } from "$lib/features/groups/texts";
  import { stepFont } from "$lib/features/theme/fontSize.svelte";
  import { missingRequest } from "$lib/features/coverage/request.svelte";
  import { treeRequest } from "$lib/tree/treeRequest.svelte";
  import { searchEverywhere } from "$lib/features/search/state.svelte";
  import QuickJump from "$lib/palette/QuickJump.svelte";
  import type { Command } from "$lib/palette/jump";
  import { tx as jumpTx } from "$lib/palette/texts";
  import { nativeMenus, nativeOutline, nativeShortcut, setNativeMenus } from "$lib/menu/nativeMenu";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import { deleteCardPerson } from "$lib/deletePerson";
  import ScopeChoice from "$lib/ScopeChoice.svelte";
  import { confirmOpenElsewhere } from "$lib/openElsewhere";
  import { openPersonMenu, personMenu, type CardAction } from "$lib/personMenu.svelte";
  import { deletedNotice } from "$lib/deleted.svelte";
  import { mediaMayDiffer } from "$lib/mediaVersion.svelte";
  import { copyNotice, copyPhotoItem, photoAt } from "$lib/features/media/photoCopy.svelte";
  import GroupFilter from "$lib/features/groups/GroupFilter.svelte";
  import { countries, countriesFor } from "$lib/features/countries/state.svelte";
  import { customFor, useCustomOf, useSurnamesOf } from "$lib/features/surname-rules/forms";
  import { listFilter } from "$lib/features/groups/state.svelte";
  import FeatureView from "$lib/features/FeatureView.svelte";
  import { kinOf, kinStyle, kinTitle } from "$lib/features/highlight/kin.svelte";
  import { backgrounds, featureAfterOpen, features, featuresIn } from "$lib/features/registry";
  import { openAtStart } from "$lib/features/open-files";
  import { errorText } from "$lib/util";
  import type { AppApi, Feature } from "$lib/features/types";
  import TreeView from "$lib/TreeView.svelte";
  import FullTreeClose from "$lib/features/full-tree/CloseButton.svelte";
  import ListTools from "$lib/features/list-menu/ListTools.svelte";
  import { anchorRow, keepInPlace } from "$lib/features/list-menu/anchor";
  import { FOLD_FROM, loadFolded, openRows, saveFolded } from "$lib/features/list-menu/families";
  import { escapeTaken, fullTree } from "$lib/features/full-tree/state.svelte";
  import ViewEditor from "$lib/ViewEditor.svelte";
  import { personDrag } from "$lib/personDrag";
  import type { ViewData } from "$lib/viewLayout";
  import { fileName, folderHint, forgetFile, openLastOnStart, recentFiles, rememberFile, setOpenLastOnStart } from "$lib/recent";
  import { newPersonForm } from "$lib/cardForm";
  import { applyPeopleDelta, newPersonData } from "$lib/edit";
  import { inlineCardEditing } from "$lib/features/card-edit/prefs.svelte";
  import { lifespan, secondSurname } from "$lib/labels";
  import { familyKeys, highlight, matches, sameNames, searchWords, withGroups, type ListExtra } from "$lib/peopleList";
  import { hasWord } from "$lib/wordMatch";
  import KinLegend from "$lib/features/highlight/KinLegend.svelte";
  import { isDirectAncestor } from "$lib/features/marks/marks.svelte";
  import { tx as marksTx } from "$lib/features/marks/texts";
  import { language, locale, preferredLanguage, setLanguage, t } from "$lib/i18n";
  import { compareIdent } from "$lib/features/other-settings/prefs.svelte";
  import PinnedList from "$lib/features/pins/PinnedList.svelte";
  import { pinnedOf, setPinned } from "$lib/features/pins/pins";
  import { tx as pinsTx } from "$lib/features/pins/texts";
  import { synonyms } from "$lib/palette/synonyms";
  import { homeOf, openingPerson, setHome } from "$lib/features/home-person/home";
  import { pruneVisited } from "$lib/visited";
  import { handleClose, saveBeforeClosing, switchTree } from "$lib/leave";
  import { saveTreeCopy } from "$lib/features/tree-copy/treeCopy";
  import { tx as copyTx } from "$lib/features/tree-copy/texts";
  import { readOnlyNote, treeFile } from "$lib/readOnly.svelte";
  import LockBar from "$lib/features/tree-lock/LockBar.svelte";
  import SmallCopyBar from "$lib/features/small-copy/SmallCopyBar.svelte";
  import TreeName from "$lib/features/tree-name/TreeName.svelte";
  import { shownWithoutName } from "$lib/features/tree-name/name";
  import { watchProblems } from "$lib/problems";
  import Guard from "$lib/features/diagnostics/Guard.svelte";
  import { takeReopen } from "$lib/features/diagnostics/panel";
  import { describeWindow } from "$lib/features/diagnostics/state";
  import { noteMessage } from "$lib/features/diagnostics/watch";
  import { tx as homeTx } from "$lib/features/home-person/texts";
  import type {
    Edited,
    PersonCard,
    PersonData,
    PersonSummary,
    Sex,
    TreeOverview,
    UiError,
  } from "$lib/types";

  let tree = $state<TreeOverview | null>(null);
  // předvyplněná příjmení žen se řídí i tvary, které už v rodokmenu jsou
  useSurnamesOf(() => tree?.people ?? []);
  useCustomOf(() => customFor(language(), countries()));
  $effect.pre(() => {
    treeFile.locked = !tree?.read_only && !!tree?.lock.locked;
    treeFile.readOnly = !!tree?.read_only || treeFile.locked;
  });
  $effect(() => showTreeInTitle(tree));
  let error = $state("");
  $effect(() => {
    if (error) untrack(() => noteMessage(error));
  });
  let busy = $state(false);
  /** Právě se otevírá rodokmen: při delším čekání se ukáže hláška. */
  let opening = $state(false);
  /** Program se spouští a otevírá rodokmen: úvodní obrazovka se ještě neukazuje. */
  let starting = $state(true);
  let query = $state("");
  let selected = $state<number | null>(null);
  let card = $state<PersonCard | null>(null);
  /** Okno Údaje o rodokmenu. */
  let showInfo = $state(false);
  let view = $state<"card" | "tree" | "views">("card");
  /** Otevřené uložené zobrazení. */
  let currentView = $state<number | null>(null);
  /** Zvyšuje se po každé úpravě, aby se strom načetl znovu. */
  let treeVersion = $state(0);
  /** Kolikátý rodokmen je otevřený: s jiným začínají strom i ručně upravený strom znovu, protože
      osoby v něm mohou mít stejná čísla jako v předchozím (sbalené větve, vybraný svazek …). */
  let treeOpened = $state(0);
  /** Otevřený rodokmen se vyměnil za jiný: nic z původního nesmí zůstat na obrazovce. */
  function treeReplaced() {
    treeOpened++;
    treeVersion++;
    treeKept = null;
    currentView = null;
    history = [];
    historyRoots = [];
    historyPos = -1;
    selected = null;
    showInfo = false;
    backups = null;
    missing = null;
    query = "";
  }
  // Historie procházení pro tlačítka Zpět a Vpřed.
  let history = $state<number[]>([]);
  let historyPos = $state(-1);

  // Rodokmen chráněný heslem
  let passwordFor = $state<string | null>(null);
  let password = $state("");
  let passwordError = $state("");

  let creating = $state<PersonData | null>(null);
  let toast = $state("");
  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  /** Krok, který vrátí tlačítko Zpět v oznámení o smazání. */
  let toastUndo = $state<string | null>(null);
  function notify(text: string, undoStep: string | null = null, ms = undoStep ? 8000 : Math.max(2500, text.length * 65)) {
    toast = text;
    toastUndo = undoStep;
    clearTimeout(toastTimer);
    if (ms) toastTimer = setTimeout(() => (toast = ""), ms);
  }
  $effect(() => {
    if (deletedNotice.n) untrack(() => notify(deletedNotice.text, deletedNotice.step));
  });

  $effect(() => {
    if (!copyNotice.n) return;
    untrack(() => {
      notify(copyNotice.text);
      if (copyNotice.busy) clearTimeout(toastTimer);
    });
  });

  // po přepnutí Jmen žen znovu načíst vše, kde jména skládá jádro (karta, vějíř, výročí …)
  $effect(() => {
    if (!nameMode.applied) return;
    untrack(() => {
      if (!tree) return;
      treeVersion++;
      if (selected !== null) showPerson(selected);
    });
  });

  // Automatické aktualizace
  let update = $state<Update | null>(null);
  let updating = $state<string | null>(null);

  async function installUpdate() {
    if (!update) return;
    // přenosná verze se sama nepřepisuje: nový ZIP si člověk stáhne z webu
    if (isPortable) return openPortablePage();
    try {
      let total = 0;
      let done = 0;
      updating = t().toolbar.downloading;
      // instalace program ukončí (na Windows už během stahování): rozepsané se uloží předem
      await saveBeforeClosing("program");
      // před stažením znovu zjistí nejnovější verzi: starší soubory mohlo vydání mezitím nahradit
      update = await installNewest(update, () => checkUpdate(), (e) => {
        if (e.event === "Started") {
          // při náhradní nabídce se stahuje znovu od začátku
          total = e.data.contentLength ?? 0;
          done = 0;
        } else if (e.event === "Progress") {
          done += e.data.chunkLength;
          if (total) updating = t().toolbar.downloadingPercent(Math.min(100, Math.round((done / total) * 100)));
        } else if (e.event === "Finished") updating = t().toolbar.installing;
      });
      await relaunch();
    } catch (e) {
      updating = null;
      // srozumitelná hláška s Podrobnostmi a odkazem na stránku Stažení je v okně Aktualizace
      reportFailure(describeFailure("install", e));
      openFeature = updateCheckFeature;
    }
  }

  /** Po spuštění: soubor předaný programu (dvojklik), jinak naposledy otevřený rodokmen. */
  async function openFirst() {
    // Pojistka: když minulé spuštění skončilo pádem při otevírání posledního rodokmenu,
    // neotevře se znovu sám (jinak by program padal při každém spuštění).
    const crashed = await invoke<string | null>("opening_crashed").catch(() => null);
    await openAtStart(
      (path) => load(path, null),
      async () => {
        // okno načtené znovu po chybě: zpátky k rodokmenu, který byl otevřený
        const reopen = takeReopen();
        if (reopen) return load(reopen, null);
        if (crashed) error = t().app.crashedLast(fileName(crashed));
        if (crashed || !openLast || !recent.length || tree) return;
        const path = recent[0].path;
        await invoke("opening_mark", { path }).catch(() => null);
        try {
          await load(path, null, true);
          // značka zmizí, až je otevřený rodokmen vykreslený
          if (tree) await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        } finally {
          await invoke("opening_mark", { path: null }).catch(() => null);
        }
      },
    ).catch((e) => (error = errorText(e)));
  }

  onMount(() => {
    if (preferredLanguage() !== "cs") setLanguage(preferredLanguage());
    countriesFor(preferredLanguage());
    openFirst().finally(() => (starting = false));
    // Kontrola nové verze; při vývoji (`tauri dev`) ne, verze tam nemá číslo sestavení.
    // Bez připojení tiše selže.
    // Pak znovu každou hodinu během práce; nalezená verze ukáže totéž tlačítko.
    let stopPeriodic = () => {};
    if (!import.meta.env.DEV) {
      checkUpdate()
        .then((u) => (update = u))
        .catch(() => null);
      stopPeriodic = startPeriodicCheck(() => update, (u) => (update = u));
    }
    // zavření okna a konec programu nejdřív uloží rozepsané
    const stopClose = handleClose();
    // nepovedená záloha se ukáže v chybovém pruhu
    const stopProblems = watchProblems((detail) => (error = t().app.backupFailed(detail)));
    return () => {
      stopPeriodic();
      stopClose();
      stopProblems();
    };
  });

  /** `goTo` = na koho přejít; `near` = náhradník, když vybraná osoba zmizela a není se kam vrátit. */
  function applyEdited(edited: Edited<unknown>, goTo?: number, near?: number) {
    if (!tree) return;
    // po běžné úpravě posílá jádro jen změněné osoby a jen změněné nabídky
    if (edited.people) tree.people = edited.people;
    else if (edited.people_delta) tree.people = applyPeopleDelta(tree.people, edited.people_delta);
    tree.stats = edited.stats;
    tree.history = edited.history;
    if (edited.places) tree.places = edited.places;
    if (edited.suggestions) tree.suggestions = edited.suggestions;
    if (edited.custom_labels) tree.custom_labels = edited.custom_labels;
    tree.uses_registry = edited.uses_registry;
    treeVersion++;
    const visited = new Set([...history, ...(selected === null ? [] : [selected]), ...(near === undefined ? [] : [near])]);
    const alive = new Set<number>();
    for (const p of tree.people) if (visited.has(p.id)) alive.add(p.id);
    const lost = selected !== null && !alive.has(selected);
    // smazané osoby pryč z historie, jinak by Zpět a Vpřed vedly na prázdnou kartu
    if (history.some((id) => !alive.has(id))) {
      const kept = pruneVisited({ ids: history, roots: historyRoots, pos: historyPos }, (id) => alive.has(id));
      history = kept.ids;
      historyRoots = kept.roots;
      historyPos = kept.pos;
    }
    // vybraná osoba zmizela: zpět na naposledy zobrazenou, a není-li, na domovskou nebo příbuzného
    if (lost && historyPos >= 0 && (goTo === undefined || goTo === history[historyPos])) {
      jump(historyPos);
      return;
    }
    const target =
      goTo ??
      (selected !== null && !lost ? selected : (homeOf(tree) ?? (near !== undefined && alive.has(near) ? near : openingPerson(tree))));
    if (target === null) {
      card = null;
      selected = null;
    } else if (target === selected) showPerson(target);
    else go(target);
  }

  // Strom › Moje stromy: nový prázdný strom se pojmenuje hned po otevření
  let newViewRequest = $state(false);
  // Strom v levém pruhu vrátí automatický strom, nebo ručně upravený, byl-li otevřený naposledy
  let lastTreeView = $state<"tree" | "views">("tree");
  $effect(() => {
    if (view === "tree" || view === "views") lastTreeView = view;
  });

  /** Z ručně upraveného stromu zpět na automatický (Hotovo nebo druh stromu). */
  function autoTree(mode?: string) {
    if (mode === "fan") treeRequest.fan = true;
    else if (mode) {
      const look = JSON.parse(localStorage.getItem("treeLook") ?? "{}");
      localStorage.setItem("treeLook", JSON.stringify({ ...look, mode }));
    }
    view = "tree";
  }

  async function saveTreeAsView(data: ViewData, name: string) {
    try {
      const edited = await invoke<Edited<number>>("save_view", { id: null, name, data });
      currentView = edited.value;
      applyEdited(edited as Edited<unknown>);
      view = "views";
      notify(t().app.savedAsView);
    } catch (e) {
      error = (e as UiError).message ?? String(e);
    }
  }

  async function historyStep(cmd: "undo" | "redo") {
    if (!tree) return;
    try {
      const edited = await invoke<Edited<string | null>>(cmd, {});
      mediaMayDiffer();
      if (edited.value) notify(cmd === "undo" ? t().app.undone(edited.value) : t().app.redone(edited.value));
      applyEdited(edited as Edited<unknown>);
    } catch (e) {
      error = (e as UiError).message ?? String(e);
    }
  }

  /** Nový rodokmen: hned se uloží do souboru, který uživatel vybere. */
  async function newTree() {
    const path = await chooseTreeFile("new", t().app.newTreeFile);
    if (!path) return;
    try {
      tree = await switchTree(() => invoke<TreeOverview>("new_tree", { path }));
    } catch (e) {
      error = (e as UiError).message ?? String(e);
      return;
    }
    recent = rememberFile(path, tree.name);
    // nový rodokmen ruší rozpracované otevírání souboru s heslem
    passwordFor = null;
    treeReplaced();
    card = null;
    addPerson();
  }

  /** Zavře rodokmen a vrátí se na úvodní obrazovku (Ancestry 1: Soubor → Zavřít, Alt+X). */
  async function closeTree() {
    if (!tree || busy) return;
    busy = true;
    try {
      // úpravy jsou v souboru uložené průběžně; jádro ještě pořídí zálohu posledních změn
      await switchTree(() => invoke("close_tree"));
    } catch (e) {
      error = (e as UiError).message ?? String(e);
      return;
    } finally {
      busy = false;
    }
    tree = null;
    openFeature = null;
    backups = null;
    passwordFor = null;
    currentView = null;
    history = [];
    historyPos = -1;
    selected = null;
    card = null;
    showInfo = false;
    view = "card";
    query = "";
    creating = null;
    recent = recentFiles();
  }

  /**
   * Přidá osobu. Při úpravách na kartě ji rovnou založí a ukáže na kartě k vyplnění
   * (Zpět ji zase odebere); jinak otevře formulář s tlačítkem Přidat.
   */
  async function addPerson(sex: Sex | null = null) {
    if (!tree) return;
    if (treeFile.readOnly) {
      error = readOnlyNote();
      return;
    }
    if (!inlineCardEditing()) {
      creating = newPersonForm(sex);
      return;
    }
    try {
      const edited = await invoke<Edited<number>>("create_person", { data: newPersonData(sex) });
      view = "card";
      applyEdited(edited as Edited<unknown>, edited.value);
      personMenu.request = { id: edited.value, action: "edit" };
    } catch (e) {
      error = (e as UiError).message ?? String(e);
    }
  }

  async function saveNewPerson() {
    if (!creating) return;
    try {
      const edited = await invoke<Edited<number>>("create_person", { data: $state.snapshot(creating) });
      creating = null;
      applyEdited(edited as Edited<unknown>, edited.value);
    } catch (e) {
      error = (e as UiError).message ?? String(e);
    }
  }

  function fold(s: string): string {
    return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  }

  function fullName(p: PersonSummary): string {
    return [shownSurname(p), p.given].filter(Boolean).join(" ") || t().common.noName;
  }


  // Řazení a sloupce seznamu osob (jako v Ancestry 1), pamatují se.
  type SortBy = "name" | "birth" | "id" | "filled";
  const listPrefs = (() => {
    try {
      return JSON.parse(localStorage.getItem("list") ?? "{}");
    } catch {
      return {};
    }
  })();
  // dřívější samostatné řazení „podle rodného příjmení“ je teď volba Zobrazovat rodné příjmení
  if ((listPrefs.sortBy as string) === "birthName") {
    listPrefs.sortBy = "name";
    setBirthSurnameMode(true);
  }
  let sortBy = $state<SortBy>(listPrefs.sortBy ?? "name");
  let sortDesc = $state<boolean>(listPrefs.sortDesc ?? false);
  let showId = $state<boolean>(listPrefs.showId ?? false);
  let showFilled = $state<boolean>(listPrefs.showFilled ?? false);
  /** Kompaktní seznam: osoba na jednom řádku (jméno vlevo, roky vpravo) jako v Ancestry 1. */
  let compact = $state<boolean>(listPrefs.compact ?? false);
  /** Nadpisy skupin podle příjmení při řazení podle příjmení (lze vypnout). */
  let headings = $state<boolean>(listPrefs.headings ?? true);
  $effect(() => {
    localStorage.setItem("list", JSON.stringify({ sortBy, sortDesc, showId, showFilled, compact, headings }));
  });

  // šířka seznamu osob (předěl mezi seznamem a kartou)
  let listWidth = $state(loadLayout().listWidth);
  let windowWidth = $state(globalThis.innerWidth ?? 1280);
  /** Skutečná šířka seznamu: výchozí se v menším okně zúží, aby kartě zbyly dva sloupce. */
  const shownListWidth = $derived(listWidthFor(listWidth, windowWidth - sideBar.width));
  /** Skrytý seznam osob (tlačítko v levém pruhu); přehled v levém sloupci se ukazuje i tak. */
  let listHidden = $state(loadLayout().listHidden);
  $effect(() => saveLayout({ listWidth, listHidden }));
  function toggleList() {
    if (openFeature?.panel || full) return;
    listHidden = !listHidden;
  }
  /** Tlačítko Seznam v levém pruhu: otevřený přehled vymění za seznam osob, jinak ho skryje či ukáže. */
  function listButton() {
    if (!openFeature?.panel) return void toggleList();
    openFeature = null;
    listHidden = false;
  }
  // šířka levého sloupce s přehledem (hledání, kontrola …); pamatuje si ji zvlášť
  const PANEL_WIDTH = 460;
  let panelWidth = $state(Number(localStorage.getItem("panelWidth")) || PANEL_WIDTH);
  $effect(() => localStorage.setItem("panelWidth", String(panelWidth)));
  let peopleList = $state<HTMLElement | null>(null);

  /** S nadpisy příjmení jsou muži a ženy téže rodiny spolu (Šimek, Šimková); bez nich čistě podle abecedy. */
  const familyKey = $derived(sortBy === "name" && headings ? familyKeys(tree?.people ?? [], shownSurname) : (p: PersonSummary) => shownSurname(p));
  // řazení nezávisí na hledání, takže se při psaní jen filtruje už seřazený seznam
  let sorted = $derived.by(() => {
    if (!tree) return [];
    let list = [...tree.people];
    if (sortBy === "id") {
      list.sort((a, b) => compareIdent(a.ident, b.ident));
    } else if (sortBy === "name") {
      // podle abecedy jazyka programu (v češtině č za c, ch za h …) a zobrazeného příjmení
      // příjmení bez ohledu na velikost písmen („Kluiber“ a „KLUIBER“ jsou jedna skupina, jako v Ancestry 1)
      const coll = new Intl.Collator(locale(), { numeric: true });
      const surnames = new Intl.Collator(locale(), { numeric: true, sensitivity: "accent" });
      const keyOf = familyKey;
      list.sort(
        (a, b) =>
          surnames.compare(keyOf(a), keyOf(b)) ||
          coll.compare(a.given, b.given) ||
          (a.birth_sort ?? Number.MAX_SAFE_INTEGER) - (b.birth_sort ?? Number.MAX_SAFE_INTEGER) ||
          a.id - b.id,
      );
    } else {
      const key = (p: PersonSummary): number =>
        sortBy === "id" ? p.id : sortBy === "filled" ? p.filled : (p.birth_sort ?? Number.MAX_SAFE_INTEGER);
      list.sort((a, b) => key(a) - key(b));
    }
    if (sortDesc) list.reverse();
    if (sortBy === "birth" && sortDesc) {
      // osoby bez data narození vždy na konec
      list = [...list.filter((p) => p.birth_sort !== null), ...list.filter((p) => p.birth_sort === null)];
    }
    return list;
  });
  let filtered = $derived.by(() => {
    let list = words.length ? sorted.filter((p) => matches(p, words, placeOf(p.id))) : sorted;
    const ids = listFilter.ids;
    if (ids) list = list.filter((p) => ids.has(p.id));
    if (ids && listFilter.inOrder) {
      const place = new Map([...ids].map((id, i) => [id, i]));
      list = [...list].sort((a, b) => place.get(a.id)! - place.get(b.id)!);
    }
    return list;
  });

  // slova hledání; seznam podle příjmení má nadpisy skupin a pod nimi jen křestní jména
  const words = $derived(searchWords(query));
  const grouped = $derived(sortBy === "name" && headings && !listFilter.inOrder);
  // rejstřík rodin: nadpisy příjmení jdou sbalit; při hledání a ve filtru jsou nalezení lidé vidět hned
  const foldable = $derived(grouped && !words.length && listFilter.value === null);
  let foldChoice = $state(loadFolded());
  const folded = $derived(foldChoice ?? (tree?.people.length ?? 0) > FOLD_FROM);
  /** Rodiny, které uživatel sám rozbalil nebo sbalil (jinak je rozbalená jen rodina vybrané osoby). */
  const foldedByHand = new SvelteMap<string, boolean>();
  const selectedFamily = $derived.by(() => {
    const person = selected === null ? undefined : tree?.people.find((p) => p.id === selected);
    return person ? familyKey(person) : null;
  });
  // vybraná osoba je vždy vidět, i když její rodinu předtím uživatel sbalil
  $effect.pre(() => {
    void selected;
    const family = selectedFamily;
    untrack(() => family !== null && foldedByHand.get(family) === false && foldedByHand.delete(family));
  });
  const familyOpen = (family: string) => foldedByHand.get(family) ?? (!folded || family === selectedFamily);
  // při rozbalování a sbalování zůstane v seznamu na místě to, na co se uživatel dívá
  const keepRow = (key: string | null, change: () => void) =>
    keepInPlace(peopleList, virt, key, (k) => rows.findIndex((r) => r.key === k), change);
  const foldAll = (on: boolean) =>
    keepRow(peopleList && anchorRow(peopleList, `p${selected}`), () => {
      foldedByHand.clear();
      saveFolded((foldChoice = on));
    });
  const foldOne = (family: string, key: string) => keepRow(key, () => foldedByHand.set(family, !familyOpen(family)));
  const allRows = $derived(grouped ? withGroups(filtered, shownSurname, familyKey) : []);
  const rows = $derived(
    grouped
      ? foldable ? openRows(allRows, familyOpen) : allRows
      : filtered.map((p) => ({ person: p, key: `p${p.id}` })),
  );
  // u velkého rodokmenu se vykreslí jen viditelné řádky seznamu
  const virt = new VirtualRows(() => rows, (r) => "group" in r);
  /** Přepne kompaktní seznam; změřené výšky řádků přestanou platit, řádky se změří znovu. */
  function setCompact(on: boolean) {
    virt.reset();
    compact = on;
  }
  // vybraná osoba (i nově přidaná nebo vybraná ve stromu) je v seznamu vidět; seznam se posune
  // jen při změně výběru nebo místa osoby v seznamu, ne při každé úpravě ani při rozbalení a sbalení rodin
  const selectedRow = $derived(selected === null ? -1 : filtered.findIndex((p) => p.id === selected));
  $effect(() => {
    const id = selected;
    void grouped;
    // seznam se znovu vykreslí i po rozbalení z proužku (peopleList)
    if (selectedRow < 0 || id === null || !peopleList) return;
    tick().then(() =>
      requestAnimationFrame(() => {
        if (virt.offsets) virt.reveal(peopleList, `p${id}`);
        else peopleList?.querySelector(`button[data-id="${id}"]`)?.scrollIntoView({ block: "nearest" });
        tick().then(() => clearStickyHead(id));
      }),
    );
  });
  /** Vybraná osoba nesmí zůstat schovaná pod přilepeným nadpisem skupiny nahoře v seznamu. */
  function clearStickyHead(id: number) {
    const list = peopleList;
    const button = list?.querySelector<HTMLElement>(`button[data-id="${id}"]`);
    if (!list || !button) return;
    const top = list.getBoundingClientRect().top;
    // nadpis, který je právě přilepený nahoře (je nejvýš a nad osobou)
    let cover = top;
    for (const g of list.querySelectorAll<HTMLElement>("li.group")) {
      const r = g.getBoundingClientRect();
      if (r.top <= top + 1 && r.bottom > cover) cover = r.bottom;
    }
    const b = button.getBoundingClientRect();
    if (b.top < cover) {
      list.scrollTop -= cover - b.top;
      virt.scrollTop = list.scrollTop;
    }
  }
  const listItems = () => filtered.map((p) => ({ id: p.id, name: fullName(p) }));
  const twins = $derived(tree ? sameNames(tree.people, fullName) : new Set<number>());
  // místo narození a otec se načtou zvlášť, jen když je seznam potřebuje
  let extras = $state(new Map<number, ListExtra>());
  const needExtras = $derived(words.length > 0 || twins.size > 0);
  $effect(() => {
    void tree?.people;
    void treeVersion;
    if (!tree || !needExtras) return;
    invoke<ListExtra[]>("list_extras")
      .then((list) => (extras = new Map(list.map((e) => [e.id, e]))))
      .catch(() => {});
  });
  const fatherOf = (id: number) => extras.get(id)?.father ?? "";
  const placeOf = (id: number) => extras.get(id)?.birth_place ?? "";
  /** Místo narození se ukáže, jen když v něm hledání něco našlo. */
  const placeHit = (p: PersonSummary) => !!placeOf(p.id) && words.some((w) => hasWord(fold(placeOf(p.id)), w));
  const SORTS: { id: SortBy; label: () => string }[] = [
    { id: "name", label: () => t().list.sortName },
    { id: "birth", label: () => t().list.sortBirth },
    { id: "id", label: () => t().list.sortId },
    { id: "filled", label: () => t().list.sortFilled },
  ];

  const kin = $derived(kinOf(card));

  let cardAsked = 0;
  async function showPerson(id: number | null) {
    const asked = ++cardAsked;
    // obnovení téže osoby po úpravě kartu neposouvá, nahoru se jde jen při přechodu na jinou
    const other = id !== card?.person.id;
    selected = id;
    const next = id === null ? null : await invoke<PersonCard | null>("person_card", { id, shown: true }).catch((e) => {
      error = (e as UiError).message ?? String(e);
      return null;
    });
    // mezitím se žádalo o novější kartu: opožděná by ji přepsala starými údaji
    if (asked !== cardAsked) return;
    card = next;
    if (other) document.querySelector(".detail")?.scrollTo({ top: 0 });
  }

  /** Osoba vybraná ve stromu: strom zůstane od osoby `root`, dokud je vybraná `person`. */
  let treeKept = $state<{ person: number; root: number } | null>(null);
  /** Od koho je strom: obvykle od vybrané osoby. */
  const treeRoot = $derived(
    treeKept && treeKept.person === selected && tree?.people.some((p) => p.id === treeKept!.root) ? treeKept.root : selected,
  );
  const treeShown = $derived(view === "tree" && selected !== null);
  /** Strom na celé ploše okna; končí, jakmile je místo stromu vidět něco jiného nebo se vlevo otevře přehled. */
  const treeOnScreen = $derived(!!tree?.people.length && (treeShown || view === "views"));
  const full = $derived(fullTree.on && treeOnScreen);
  $effect(() => {
    if (!treeOnScreen || openFeature?.panel) fullTree.close();
  });
  /** Od koho byl strom u jednotlivých kroků historie, aby ho Zpět a Vpřed vrátily. */
  let historyRoots: number[] = [];
  /** Klik na osobu ve stromu ji jen vybere, strom zůstane stát. */
  function markInTree(id: number, keep = treeRoot) {
    go(id);
    if (keep === null) return;
    treeKept = { person: id, root: keep };
    historyRoots[historyPos] = keep;
  }
  function openFromTree(id: number, keep = treeRoot) {
    markInTree(id, keep);
    view = "card";
  }

  /** Přejde na osobu a zapíše ji do historie. */
  function go(id: number) {
    treeKept = null;
    if (id !== selected) {
      history = [...history.slice(0, historyPos + 1), id];
      historyPos = history.length - 1;
      showPerson(id);
    }
    historyRoots[historyPos] = id;
  }

  function back() {
    jump(historyPos - 1);
  }

  function forward() {
    jump(historyPos + 1);
  }

  /** Skok na osobu z pruhu s cestou na kartě. */
  function jump(index: number) {
    if (index < 0 || index >= history.length) return;
    historyPos = index;
    treeKept = { person: history[index], root: historyRoots[index] ?? history[index] };
    showPerson(history[index]);
  }

  /** Nabídka „Kopírovat“ u fotky nebo označeného textu (pravé tlačítko). */
  let copyMenu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  const copyTextItem = (text: string): MenuItem => ({
    label: t().menu.copy,
    action: () => void navigator.clipboard.writeText(text).catch(() => document.execCommand("copy")),
  });
  let settingsOpen = $state(false);
  /** Oddíl, na kterém se Nastavení otevře (odkazy v nabídce nad seznamem). */
  let settingsAt = $state<string | undefined>();
  /** Okno Historie a zálohy; `path` = čí zálohy (null = všech), `damaged` = soubor nejde otevřít,
      `file` = záloha, kterou uživatel otevřel přímo z její složky. */
  let backups = $state<{ tab: BackupsTab; path: string | null; damaged?: boolean; file?: string } | null>(null);
  /** Rodokmen, který na svém místě není (smazaný, přesunutý, odpojený disk). */
  let missing = $state<string | null>(null);

  /** Chybějící soubor uživatel najde jinde; v naposledy otevřených ho nahradí ten nalezený. */
  async function findMissing() {
    const old = missing;
    const before = treeOpened;
    await openTree();
    if (old && tree && treeOpened !== before && tree.path !== old) recent = forgetFile(old);
  }

  let searchInput = $state<HTMLInputElement | null>(null);
  async function focusSearch() {
    fullTree.close();
    // přehled v levém sloupci ustoupí seznamu osob
    if (openFeature?.panel) {
      openFeature = null;
      await tick();
    }
    // skrytý seznam se pro hledání rozbalí
    if (listHidden) {
      listHidden = false;
      await tick();
    }
    searchInput?.focus();
    searchInput?.select();
  }

  function onKey(e: KeyboardEvent) {
    if (insertSnippet(e)) return;
    // na Macu tyto zkratky obsluhuje systémová lišta
    if (nativeShortcut(e)) return;
    // velikost písma: Ctrl/⌘ + (i s Shiftem), − a 0
    if ((e.metaKey || e.ctrlKey) && !e.altKey) {
      const zoom = e.key === "+" || e.key === "=" ? "in" : e.key === "-" ? "out" : e.key === "0" ? "reset" : null;
      if (zoom) {
        e.preventDefault();
        stepFont(zoom);
        return;
      }
    }
    // tisk; i bez rodokmenu, jinak by se ozval tisk samotného okna
    if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "p") {
      e.preventDefault();
      if (tree) printKey();
      return;
    }
    // Ctrl/⌘+N nový rodokmen, Ctrl/⌘+O otevřít, Ctrl/⌘+, nastavení (jako v nabídce Soubor)
    const cmd = (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey;
    if (cmd && !busy && !document.querySelector("[aria-modal]")) {
      const key = e.key.toLowerCase();
      // rychlý skok na osobu nebo funkci
      if (key === "k") {
        e.preventDefault();
        jumpOpen = true;
        return;
      }
      const run = key === "n" ? newTree : key === "o" ? openTree : key === "," ? () => (settingsOpen = true) : null;
      if (run) {
        e.preventDefault();
        run();
        return;
      }
    }
    if (!tree) return;
    if (e.key === "Escape" && full && !e.defaultPrevented && !escapeTaken()) {
      e.preventDefault();
      fullTree.close();
      return;
    }
    const target = e.target as HTMLElement;
    // klávesa poslaná rovnou oknu nemá prvek
    const typing = target.closest?.("input, textarea, select, [contenteditable]");
    // Zavřít rodokmen: Ctrl+W, nebo Alt+X jako v Ancestry 1 (na Macu ⌘W zavírá celé okno)
    const ctrlW = e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "w";
    const altX = e.altKey && !e.ctrlKey && !e.metaKey && e.code === "KeyX" && !typing;
    if ((ctrlW || altX) && !document.querySelector("[aria-modal]")) {
      e.preventDefault();
      closeTree();
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z" && !typing && !document.querySelector("[aria-modal]")) {
      e.preventDefault();
      historyStep(e.shiftKey ? "redo" : "undo");
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "y" && !typing) {
      e.preventDefault();
      historyStep("redo");
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "f" && !document.querySelector("[aria-modal]")) {
      e.preventDefault();
      focusSearch();
      return;
    }
    if (cmd && e.key.toLowerCase() === "b" && !document.querySelector("[aria-modal]")) {
      e.preventDefault();
      toggleList();
      return;
    }
    if (!e.altKey) return;
    if (e.key === "ArrowLeft") back();
    else if (e.key === "ArrowRight") forward();
    else return;
    e.preventDefault();
  }

  let recent = $state(recentFiles());

  // Nabídky horní lišty (rozložení viz $lib/menu/layout.ts)
  const menus = $derived(
    buildMenus(
      {
        hasTree: !!tree,
        hasPerson: selected !== null,
        busy,
        // okno ukáže i dřívější změny z deníku v souboru, proto jde otevřít vždy
        hasHistory: !!tree,
        undo: tree?.history.undo ?? null,
        redo: tree?.history.redo ?? null,
        recent,
        warnings: tree?.report?.warnings.length ?? 0,
      },
      {
        newTree,
        open: openTree,
        saveAs,
        saveCopy,
        undo: () => historyStep("undo"),
        redo: () => historyStep("redo"),
        close: closeTree,
        openRecent,
        treeInfo: () => (showInfo = true),
        history: () => (backups = { tab: "changes", path: tree?.path ?? null }),
        restore: () => (backups = { tab: "backups", path: tree?.path ?? null }),
        settings: () => (settingsOpen = true),
        feature: (f) => (f.run ? f.run(app) : (openFeature = f)),
        jump: () => (jumpOpen = true),
        printTree: printKey,
        evidence: () => showTreeFor("evidence"),
        coverage: () => showTreeFor("coverage"),
        fanChart: () => showTreeFor("fan"),
        zoom: stepFont,
      },
    ),
  );
  let jumpOpen = $state(false);
  const jumpKey = shortcut("Mod+K");
  /** Nabídka u „+ Osoba ▾“: muž, nebo žena (jako + Muž a + Žena v Ancestry 1). */
  let addMenu = $state<{ x: number; y: number } | null>(null);
  /** Tisk stromu… z nabídky a Ctrl/⌘ P: v okně s tiskem ho spustí, jinak otevře tisk zobrazeného
   *  stromu, vějíře nebo Mých stromů; z karty přejde na strom vybrané osoby. */
  function printKey() {
    const dialog = [...document.querySelectorAll("[aria-modal]")].pop();
    if (dialog) {
      dialog.querySelector<HTMLElement>("[data-print-key]:not(:disabled)")?.click();
      return;
    }
    const shown = [...document.querySelectorAll<HTMLButtonElement>("[data-tree-print]")].find((b) => b.offsetParent && !b.disabled);
    if (shown) shown.click();
    else showTreeFor("print");
  }

  /** Z nabídky: strom vybrané osoby s tiskem, vějíř, Co je doložené, nebo Pokrytí (vyřídí TreeView). */
  function showTreeFor(what: "print" | "fan" | "evidence" | "coverage") {
    if (!openFeature?.panel) openFeature = null;
    treeKept = null;
    view = "tree";
    treeRequest[what] = true;
  }
  // klik na „zbývá“ v Pokrytí: přehled Co mi chybí (generaci si převezme GapsPanel)
  $effect(() => {
    if (missingRequest.filter) openFeature = features.find((f) => f.id === "gaps") ?? null;
  });
  $effect(() => {
    if (nativeMenus) setNativeMenus(menus);
  });
  // pro test shody lišty v okně a systémové lišty na Macu (e2e/menu-sync.test.mjs)
  (window as unknown as { __ataviaNativeMenu?: () => unknown }).__ataviaNativeMenu = () => nativeOutline(menus);
  let openLast = $state(openLastOnStart());

  /** Kam se uloží převáděný soubor (pamatuje se pro druhý pokus s heslem). */
  let convertTo: { from: string; to: string } | null = null;

  async function load(path: string, pw: string | null, quiet = false) {
    const place = await currentPath(path);
    if (!place) return;
    path = place;
    // soubor z Ancestry 1 se převede a hned uloží jako .atavia; původní zůstane beze změny
    let saveTo: string | null = null;
    if (!isAtaviaFile(path)) {
      saveTo = convertTo?.from === path ? convertTo.to : await chooseTreeFile("import", "", path);
      if (!saveTo) return;
      convertTo = { from: path, to: saveTo };
    }
    // rodokmen otevřený na jiném počítači: zeptat se, jinak by se změny navzájem přepsaly
    if (!saveTo && !(await confirmOpenElsewhere(path))) return;
    busy = true;
    opening = true;
    error = "";
    try {
      tree = await switchTree(() => invoke<TreeOverview>("open_tree", { path, password: pw, saveTo }));
      opening = false;
      convertTo = null;
      treeReplaced();
      // přehled vlevo (hledání, kontrola …) patří k původnímu rodokmenu
      openFeature = null;
      recent = rememberFile(tree.path ?? path, tree.name);
      const first = openingPerson(tree);
      if (first !== null) go(first);
      else card = null;
      passwordFor = null;
      password = "";
      passwordError = "";
      featureAfterOpen(app).then((f) => {
        if (f && !openFeature) openFeature = f;
      });
    } catch (e) {
      const err = e as UiError;
      if (err.code === "damaged") {
        backups = { tab: "backups", path, damaged: true };
      } else if (err.code === "password_required" || err.code === "wrong_password") {
        passwordFor = path;
        passwordError = err.code === "wrong_password" ? t().app.wrongPassword : "";
      } else if (err.code === "backup_file") {
        convertTo = null;
        backups = { tab: "backups", path: null, file: path };
      } else if (err.code === "not_found") {
        // zůstává i v naposledy otevřených: zálohy na disku jsou dál
        convertTo = null;
        missing = path;
      } else if (quiet) {
        // poslední rodokmen při spuštění nejde otevřít: jen ho nenabízet
        recent = forgetFile(path);
      } else {
        // převod se nepovedl: příště se program na umístění zeptá znovu
        convertTo = null;
        error = err.message ?? String(e);
      }
    } finally {
      opening = false;
      busy = false;
    }
  }

  async function openRecent(path: string) {
    await load(path, null);
  }

  async function openTree() {
    const path = await open({
      multiple: false,
      directory: false,
      filters: [
        { name: t().app.filterTrees, extensions: ["atavia", "ancestry", "rodz", "rodx", "rod"] },
        { name: t().app.filterAll, extensions: ["*"] },
      ],
    });
    if (typeof path === "string") await load(path, null);
  }

  /** Rodokmen znovu načtený po zamčení, odemčení nebo vypnutí zámku. */
  function lockChanged(next: TreeOverview, message: string) {
    tree = { ...next, report: tree?.report ?? null };
    treeVersion++;
    error = "";
    const same = selected !== null && next.people.some((p) => p.id === selected);
    if (same) showPerson(selected);
    else {
      const first = openingPerson(next);
      if (first !== null) go(first);
    }
    notify(message);
  }

  function saveAs() {
    return saveTreeAs(false);
  }
  /** Uloží rodokmen do jiného souboru a pracuje dál s ním; `withoutLock` = kopie bez zámku. */
  async function saveTreeAs(withoutLock: boolean) {
    if (!tree) return;
    // Testy ovládání podstrčí cestu, nativní okno uložení se v nich ovládat nedá.
    const path = (window as unknown as { __treeSave?: string }).__treeSave ?? await save({
      defaultPath: `${tree.name}.atavia`,
      filters: [{ name: t().app.filterAtavia, extensions: ["atavia"] }],
    });
    if (!path) return;
    busy = true;
    error = "";
    try {
      const report = tree.report;
      tree = { ...(await invoke<TreeOverview>("save_tree_as", { path, withoutLock })), report };
      recent = rememberFile(path, tree.name);
      notify(t().toolbar.saved);
    } catch (e) {
      error = (e as UiError).message ?? String(e);
    } finally {
      busy = false;
    }
  }
  /** Uloží kopii celého rodokmenu do dalšího souboru; otevřený zůstává původní. */
  async function saveCopy() {
    if (!tree || busy) return;
    busy = true;
    error = "";
    try {
      // velký rodokmen se ukládá déle, hláška vydrží, dokud ji nenahradí výsledek
      const saved = await saveTreeCopy(tree.name, () => notify(copyTx().saving, null, 600_000));
      if (saved) notify(copyTx().saved(saved), null, 6000);
    } catch (e) {
      toast = "";
      error = (e as UiError).message ?? String(e);
    } finally {
      busy = false;
    }
  }
  // Samostatné funkce (složky v $lib/features) a to, co jim okno nabízí.
  let openFeature = $state<Feature | null>(null);

  describeWindow(() => ({
    tree,
    where: [`záložka ${view}`, showInfo && "okno Údaje o rodokmenu", openFeature && `okno ${openFeature.id}`].filter(Boolean).join(", "),
  }));

  /** Akce z nabídky na pravém tlačítku u osoby: ukáže osobu a případně předá úkol kartě. */
  function personAction(id: number, where: "card" | "tree", action?: CardAction) {
    // okno přehledu se zavře, přehled v levém sloupci zůstane
    if (!openFeature?.panel) openFeature = null;
    go(id);
    view = where;
    if (action) personMenu.request = { id, action };
  }
  const personMenuItems = $derived.by(() => {
    const id = personMenu.open?.id;
    if (id === undefined) return [];
    const m = t().personMenu;
    return [
      { label: m.openCard, action: () => personAction(id, "card") },
      { label: m.showTree, action: () => personAction(id, "tree") },
      { label: m.addParent, separator: true, action: () => personAction(id, "card", "parent") },
      { label: m.addPartner, action: () => personAction(id, "card", "partner") },
      { label: m.addChild, action: () => personAction(id, "card", "child") },
      { label: id === home ? homeTx().unset : homeTx().set, separator: true, action: () => toggleHome(id) },
      pinItem(id),
      { label: m.delete, separator: true, action: () => personAction(id, "card", "delete") },
      ...(personMenu.open?.extra ?? []),
    ];
  });
  /** Konec nabídky pravého tlačítka ve stromu; smazání nechá otevřený strom. */
  const treePersonItems = (id: number) => [
    { label: id === home ? homeTx().unset : homeTx().set, separator: true, action: () => toggleHome(id) },
    pinItem(id),
    { label: t().personMenu.delete, separator: true, action: () => deleteInTree(id) },
  ];
  async function deleteInTree(id: number) {
    try {
      const target = await invoke<PersonCard | null>("person_card", { id });
      // strom zůstane od téže osoby; po smazání vybrané se vrátí na naposledy zobrazenou
      if (target) await deleteCardPerson(target, (edited, near) => applyEdited(edited, undefined, near));
    } catch (e) {
      error = (e as UiError).message ?? String(e);
    }
  }
  /** Domovská osoba (🏠), na kterou vrátí tlačítko v horní liště. */
  const home = $derived(tree ? homeOf(tree) : null);
  const homePerson = $derived(home === null ? null : (tree?.people.find((p) => p.id === home) ?? null));
  async function toggleHome(id: number) {
    if (!tree) return;
    const off = id === home;
    try {
      await setHome(tree, off ? null : id);
      const p = tree.people.find((x) => x.id === id);
      notify(off ? homeTx().unsetDone : homeTx().setDone(p ? fullName(p) : ""));
    } catch (e) {
      error = (e as UiError).message ?? String(e);
    }
  }
  /** Připnuté osoby: oddíl nad seznamem, při skrytém seznamu tlačítko v levém pruhu. */
  const pinned = $derived(tree ? pinnedOf(tree) : []);
  const isPinned = (id: number) => pinned.some((p) => p.id === id);
  const pinItem = (id: number) => ({ label: isPinned(id) ? pinsTx().unpin : pinsTx().pin, action: () => togglePin(id) });
  async function togglePin(id: number) {
    if (!tree) return;
    const on = !isPinned(id);
    try {
      await setPinned(tree, id, on);
      const p = tree.people.find((x) => x.id === id);
      notify((on ? pinsTx().pinDone : pinsTx().unpinDone)(p ? fullName(p) : ""));
    } catch (e) {
      error = (e as UiError).message ?? String(e);
    }
  }
  function goFromList(id: number) {
    go(id);
  }
  function goHome() {
    if (home === null) notify(homeTx().noHome);
    else {
      go(home);
    }
  }
  /** Akce karty vybrané osoby pro rychlý skok (Ctrl+K): přidání příbuzných, smazání a funkce karty. */
  const personCommands = $derived.by<Command[]>(() => {
    const id = selected;
    if (id === null || !tree) return [];
    const p = tree.people.find((x) => x.id === id);
    if (!p) return [];
    const m = t().personMenu;
    const path = `${jumpTx().cardPath} › ${[p.given, p.surname].filter(Boolean).join(" ")}`;
    const cmd = (label: string, action: () => void): Command => ({ label, path, action });
    return [
      cmd(m.addParent, () => personAction(id, "card", "parent")),
      cmd(m.addPartner, () => personAction(id, "card", "partner")),
      cmd(m.addChild, () => personAction(id, "card", "child")),
      cmd(id === home ? homeTx().unset : homeTx().set, () => toggleHome(id)),
      { ...cmd(pinItem(id).label, pinItem(id).action), words: synonyms().pin },
      ...featuresIn("person", true).map((f) => cmd(f.label, () => { view = "card"; openFeature = f; })),
      cmd(m.delete, () => personAction(id, "card", "delete")),
    ];
  });
  const app: AppApi = {
    get tree() {
      return tree;
    },
    get selected() {
      return selected;
    },
    get version() {
      return treeVersion;
    },
    get people() {
      return tree?.people ?? [];
    },
    go: (id) => {
      view = "card";
      go(id);
    },
    applyEdited,
    showTree: (t) => {
      tree = t;
      if (openFeature?.panel) openFeature = null;
      if (t.path) recent = rememberFile(t.path, t.name);
      treeReplaced();
      const first = openingPerson(t);
      if (first !== null) go(first);
      else card = null;
    },
    saveView: (data, name) => {
      void saveTreeAsView(data, name);
    },
    notify: (text, ms) => notify(text, null, ms),
    error: (m) => (error = m),
    openFeature: (id) => (openFeature = features.find((f) => f.id === id) ?? openFeature),
    openFile: openRecent,
  };
</script>

<svelte:window
  bind:innerWidth={windowWidth}
  onkeydown={onKey}
  oncontextmenu={(e) => {
    // systémová nabídka prohlížeče (Přeložit, Zkontrolovat prvek…) jen v textových polích
    if ((e.target as HTMLElement).closest("input, textarea, [contenteditable]")) return;
    // označený text (třeba v okně Hledat online) jde zkopírovat z vlastní malé nabídky
    const text = window.getSelection()?.toString() ?? "";
    if (!e.defaultPrevented) {
      const photo = photoAt(e);
      const items = photo ? [copyPhotoItem(photo)] : text.trim() ? [copyTextItem(text)] : null;
      if (items) copyMenu = { x: e.clientX, y: e.clientY, items };
    }
    e.preventDefault();
  }}
/>
{#if copyMenu}<ContextMenu {...copyMenu} onclose={() => (copyMenu = null)} />{/if}

<div class="app" class:full>
  <header>
    <Guard where="nabídky" key={treeVersion} float>
    {#if !nativeMenus}<MenuBar menus={menus} />{/if}
    </Guard>
    {#if tree}
      {#if !nativeMenus}<span class="sep"></span>{/if}
      <button onclick={() => historyStep("undo")} disabled={!tree.history.undo} title={tree.history.undo ? withKeys(t().toolbar.undoStep(tree.history.undo)) : t().toolbar.undo} aria-label={t().toolbar.undo} class="glyph"><Icon name="undo" /></button>
      <button onclick={() => historyStep("redo")} disabled={!tree.history.redo} title={tree.history.redo ? withKeys(t().toolbar.redoStep(tree.history.redo)) : t().toolbar.redo} aria-label={t().toolbar.redo} class="glyph"><Icon name="redo" /></button>
      <span class="sep"></span>
      <button onclick={back} disabled={historyPos <= 0} title={withKeys(t().toolbar.backTitle)} aria-label={withKeys(t().toolbar.backTitle)} class="glyph"><Icon name="back" /></button>
      <button onclick={forward} disabled={historyPos >= history.length - 1} title={withKeys(t().toolbar.forwardTitle)} aria-label={withKeys(t().toolbar.forwardTitle)} class="glyph"><Icon name="forward" /></button>
      <button onclick={goHome} title={homePerson ? homeTx().goHome(fullName(homePerson)) : homeTx().noHome} aria-label={homeTx().home} class="glyph home" class:unset={!homePerson}><Icon name="home" /></button>
      <TreeName {tree} onopen={() => (showInfo = true)} />
      <span class="saved" role="img" title={`${t().toolbar.saved.slice(2)}. ${t().toolbar.savedTitle(tree.path ?? "")}`} aria-label={t().toolbar.saved.slice(2)}>✓</span>
    {/if}
    <div class="header-end">
    {#if update}
      <button class="update" onclick={installUpdate} disabled={!!updating} title={update.body ?? ""}>
        {updating ?? (isPortable ? portableTx().download(update.version) : t().toolbar.updateTo(update.version))}
      </button>
    {/if}
    {#if tree}
      <button class="find" onclick={() => (jumpOpen = true)} title={withKeys(t().toolbar.findTitle)}><Icon name="search" /> <span class="find-text">{t().toolbar.find}</span> <kbd>{jumpKey}</kbd></button>
    {/if}
    <!-- s otevřeným rodokmenem je Nastavení dole v levém pruhu -->
    {#if !tree}
      <button onclick={() => (settingsOpen = true)} title={t().toolbar.settings} class="settings-btn"><Icon name="settings" /> {t().toolbar.settings}</button>
    {/if}
    </div>
  </header>
  {#if jumpOpen}
    <Guard part="window" where="rychlý skok" float onclose={() => (jumpOpen = false)}>
    <QuickJump
      people={tree?.people ?? []}
      {menus}
      extra={personCommands}
      onperson={(id, toTree) => {
        if (!openFeature?.panel) openFeature = null;
        go(id);
        view = toTree ? "tree" : "card";
      }}
      onsearch={(text) => {
        searchEverywhere(text);
        openFeature = features.find((f) => f.id === "search") ?? null;
      }}
      onclose={() => (jumpOpen = false)}
    />
    </Guard>
  {/if}
  {#each backgrounds as Background, i (i)}<Guard where={`součást na pozadí ${i}`} float><Background {app} /></Guard>{/each}
  {#if personMenu.open}
    <ContextMenu x={personMenu.open.x} y={personMenu.open.y} items={personMenuItems} onclose={() => (personMenu.open = null)} />
  {/if}
  {#if openFeature && !openFeature.panel}
    <FeatureView feature={openFeature} {app} onclose={() => (openFeature = null)} />
  {/if}
  {#if settingsOpen}
    <Guard part="window" where="Nastavení" float onclose={() => (settingsOpen = false)}>
    <SettingsDialog
      section={settingsAt}
      onclose={() => {
        settingsOpen = false;
        settingsAt = undefined;
        // volba „otevřít poslední rodokmen“ je i v Nastavení
        openLast = openLastOnStart();
      }}
    />
    </Guard>
  {/if}
  {#snippet changes()}
    <HistoryPane
      version={treeVersion}
      people={tree?.people ?? []}
      onclose={() => (backups = null)}
      onchanged={(edited, message) => {
        applyEdited(edited);
        if (message) notify(message);
      }}
      onperson={go}
    />
  {/snippet}
  {#if backups}
    <Guard part="window" where="Historie a zálohy" float onclose={() => (backups = null)}>
    <HistoryAndBackups
      path={backups.path}
      bind:tab={backups.tab}
      damaged={backups.damaged}
      file={backups.file}
      changes={tree && backups.path === tree.path && !backups.damaged ? changes : undefined}
      onclose={() => (backups = null)}
      onrestored={(p) => {
        // ze zálohy je normální rodokmen, mezi naposledy otevřenými ho nahradí
        if (backups?.file) recent = forgetFile(backups.file);
        backups = null;
        load(p, null);
      }}
      onopen={(p) => {
        if (backups?.file) recent = forgetFile(backups.file);
        backups = null;
        if (tree?.path !== p) load(p, null);
      }}
    />
    </Guard>
  {/if}
  {#if showInfo && tree}
    <Guard part="window" where="údaje o rodokmenu" float onclose={() => (showInfo = false)}>
    <TreeInfoDialog
      {tree}
      version={treeVersion}
      onedited={(e) => applyEdited(e)}
      onname={(n) => tree && (tree.name = n || shownWithoutName(tree))}
      onlock={lockChanged}
      onpassword={() => (openFeature = features.find((f) => f.id === "password") ?? null)}
      onerror={(m) => (error = m)}
      onclose={() => (showInfo = false)}
    />
    </Guard>
  {/if}

  {#if error}
    <div class="error">{error} <button class="link" onclick={() => (error = "")}>{t().common.dismiss}</button></div>
  {/if}

  {#snippet missingFile()}
    <MissingFile path={missing!} onrestore={() => (backups = { tab: "backups", path: missing })} onfind={findMissing} onclose={() => (missing = null)} />
  {/snippet}
  {#if missing && tree}{@render missingFile()}{/if}

  {#if tree?.read_only}
    <div class="error read-only">
      {t().app.readOnly}
      <button class="link" onclick={saveAs}>{t().app.readOnlySave}</button>
    </div>
  {/if}

  {#if tree}
    <LockBar {tree} onchanged={lockChanged} onsavecopy={() => saveTreeAs(true)} onerror={(m) => (error = m)} />
    <SmallCopyBar path={tree.path} />
  {/if}

  {#if passwordFor}
    <form
      class="password"
      onsubmit={(e) => {
        e.preventDefault();
        // hláška z minulého pokusu zmizí, aby bylo poznat, že se heslo zkouší znovu
        passwordError = "";
        load(passwordFor!, password);
      }}
    >
      <span>{t().app.passwordProtected}</span>
<!-- svelte-ignore a11y_autofocus -->
      <input type="password" bind:value={password} placeholder={t().app.password} autofocus />
      <button type="submit" disabled={busy}>{t().app.openButton}</button>
      <button type="button" onclick={() => (passwordFor = null)}>{t().common.cancel}</button>
      <!-- poškozený soubor se může tvářit jako chráněný heslem: zálohy musí jít obnovit i odsud -->
      <button
        type="button"
        class="link"
        onclick={() => {
          backups = { tab: "backups", path: passwordFor, damaged: true };
          passwordFor = null;
        }}>{t().app.restoreFromBackup}</button>
      {#if passwordError}<span class="error-text">{passwordError}</span>{/if}
    </form>
  {/if}

  {#if tree}
    <div class="main">
      <SideBar
        active={view === "card" ? "card" : "tree"}
        empty={!tree.people.length}
        listShown={!listHidden && !openFeature?.panel}
        pinned={pinned.map((p) => ({ label: [fullName(p), lifespan(p)].filter(Boolean).join("  "), action: () => goFromList(p.id) }))}
        {menus}
        onview={(v) => {
          // Strom vrátí automatický strom, nebo ručně upravený (Moje stromy), byl-li otevřený naposledy
          view = v === "card" ? "card" : lastTreeView;
        }}
        onlist={listButton}
        onadd={() => addPerson()}
        onsettings={() => (settingsOpen = true)}
      />
      {#if !listHidden || openFeature?.panel}
      <aside style:width="{openFeature?.panel ? panelWidth : shownListWidth}px">
        {#if openFeature?.panel && tree}
          <FeatureView feature={openFeature} {app} onclose={() => (openFeature = null)} />
        {:else}
        <Guard part="list" where="seznam osob" key={treeVersion}>
        <div class="list-head">
          <input
            class="search"
            type="search"
            bind:this={searchInput}
            bind:value={query}
            placeholder={t().list.searchPlaceholder}
            onkeydown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                focusList(peopleList);
              }
            }}
          />
          <span class="split">
            <button onclick={() => addPerson()} title={t().list.addPersonTitle}>{t().list.addPerson}</button>
            <button
              class="add-sex"
              aria-haspopup="menu"
              aria-label={t().list.addPersonSex}
              title={t().list.addPersonSex}
              onclick={(e) => {
                const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
                addMenu = { x: r.left, y: r.bottom + 4 };
              }}>▾</button>
          </span>
          {#if addMenu}
            <ContextMenu
              {...addMenu}
              items={[
                { label: t().list.addMale, action: () => addPerson("Male") },
                { label: t().list.addFemale, action: () => addPerson("Female") },
              ]}
              onclose={() => (addMenu = null)}
            />
          {/if}
        </div>
        <GroupFilter version={treeVersion} />
        <ListTools
          count={t().list.count(filtered.length, tree.people.length)}
          sorts={SORTS}
          bind:sortBy
          bind:sortDesc
          bind:showId
          bind:showFilled
          bind:headings={() => headings, (on) => { virt.reset(); headings = on; }}
          bind:compact={() => compact, setCompact}
          folded={foldable && allRows.filter((r) => "group" in r).length > 1 ? folded : null}
          onfold={foldAll}
          onsettings={(section) => ((settingsAt = section), (settingsOpen = true))}
        />
        <!-- při hledání ustoupí výsledkům -->
        {#if pinned.length && !words.length}<PinnedList people={pinned} {selected} {kin} {compact} {fullName} onselect={goFromList} />{/if}
        <ul class="people" class:compact bind:this={peopleList} use:virt.attach use:listKeys={{ select: (id) => go(id), items: virt.offsets || (foldable && folded) ? listItems : undefined, selected: () => selected, reveal: (id) => virt.reveal(peopleList, `p${id}`) }}>
          {#snippet other(p: PersonSummary)}{@const o = secondSurname(p)}{#if o}{" "}<span class="muted small">{o}</span>{/if}{/snippet}
          {#snippet hl(text: string)}{#each highlight(text, words) as piece}{#if piece.hit}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}{/snippet}
          {#if virt.range.top}<li class="spacer" aria-hidden="true" style:height="{virt.range.top}px"></li>{/if}
          {#key compact}
          {#each virt.visible as row (row.key)}
            {#if "group" in row}
              {@const surname = row.group || t().common.noSurname}
              {#if foldable}
                <li class="group small foldable" data-row={row.key} use:virt.measure={row.key}>
                  <button class="family" class:selected={row.family === selectedFamily} aria-expanded={familyOpen(row.family)} title={surname} data-family={row.family} onclick={() => foldOne(row.family, row.key)}>
                    <span>{surname}</span><span>{row.count}</span>
                  </button>
                </li>
              {:else}
                <li class="group small" aria-hidden="true" use:virt.measure={row.key}><span>{@render hl(surname)}</span><span>{row.count}</span></li>
              {/if}
            {:else}
            {@const p = row.person}
            <li data-row={row.key} use:virt.measure={row.key}>
              <button data-id={p.id} data-name={fullName(p)} class:active={p.id === selected} style={kinStyle(kin, p.id)} title={kinTitle(kin, p.id)} onclick={() => go(p.id)} oncontextmenu={(e) => openPersonMenu(e, p.id)} use:personDrag={p.id}>
                <span class="sex {p.sex}"></span>
                <span class="name">
                  {#if grouped}
                    <!-- celé jméno v každém řádku, i když je příjmení v nadpisu skupiny (Martin: ať je vždy vidět, kdo to je) -->
                    {@const surname = shownSurname(p)}
                    {#if surname}{@render hl(surname)}{" "}{/if}{@render hl(p.given || (surname ? "" : t().common.noName))}
                    {@render other(p)}
                  {:else}
                    {@render hl(fullName(p))}{@render other(p)}
                  {/if}
                </span>
                {#if showId || showFilled || isDirectAncestor(p.id)}
                  <span class="meta small">
                    {#if showId}<span class="muted id">{p.ident}</span>{/if}
                    {#if showFilled}<span class="filled" class:low={p.filled < 50} title={t().list.filledTitle(p.filled)}>{p.filled} %</span>{/if}
                    <!-- přímý předek domovské osoby: tvar, ne barva (barvy už mají příbuzní a pohlaví) -->
                    {#if isDirectAncestor(p.id)}<span class="direct-ancestor" title={marksTx().ancestorTitle} data-mark="ancestor">▲</span>{/if}
                  </span>
                {/if}
                <span class="dates muted small">{@render hl(lifespan(p))}{#if twins.has(p.id) && fatherOf(p.id)}{" · "}{t().list.father(fatherOf(p.id))}{/if}{#if placeHit(p)}{" · "}{@render hl(placeOf(p.id))}{/if}</span>
              </button>
            </li>
            {/if}
          {:else}
            {#if listFilter.value === "recent" && !query.trim()}
              <li class="no-match small muted">{groupsTx().noRecent}</li>
            {/if}
            {#if query.trim()}
              <li class="no-match small">
                <span class="muted">{t().list.noMatch}</span>
                <button class="link" onclick={() => (query = "")}>{t().list.clearSearch}</button>
              </li>
            {/if}
          {/each}
          {/key}
          {#if virt.range.bottom}<li class="spacer" aria-hidden="true" style:height="{virt.range.bottom}px"></li>{/if}
        </ul>
        <KinLegend />
        </Guard>
        {/if}
      </aside>
      {#if openFeature?.panel}
        <Splitter bind:width={panelWidth} initial={PANEL_WIDTH} min={320} max={900} label={t().list.widthLabel} />
      {:else}
        <Splitter bind:width={() => shownListWidth, (w) => (listWidth = w)} initial={LIST_WIDTH} min={200} max={800} label={t().list.widthLabel} />
      {/if}
      {/if}

      <div class="right">
      {#if full}<FullTreeClose />{/if}
      {#if treeRoot !== null && (treeShown || treeKept?.person === selected)}
        <!-- po otevření karty ze stromu zůstane strom skrytý, aby se vrátil přesně tak, jak byl -->
        <div class="tree-slot" hidden={!treeShown}>
          <Guard part="tree" where="strom" key={`${treeRoot} ${treeVersion}`}>
          {#key treeOpened}
          <TreeView
            root={treeRoot}
            marked={selected}
            {home}
            onmark={markInTree}
            version={treeVersion}
            onselect={go}
            onopen={openFromTree}
            onsaveview={saveTreeAsView}
            onopenview={(id) => ((currentView = id), (view = "views"))}
            onnewview={() => ((newViewRequest = true), (view = "views"))}
            people={tree.people}
            customLabels={tree.custom_labels}
            onedited={(e) => applyEdited(e)}
            onerror={(m) => (error = m)}
            personItems={treePersonItems}
          />
          {/key}
          </Guard>
        </div>
      {/if}
      {#if view === "views" && tree.people.length}
        <Guard part="tree" where="ručně upravený strom" key={`${currentView} ${treeVersion}`}>
        {#key treeOpened}
        <ViewEditor
          bind:current={currentView}
          version={treeVersion}
          people={tree.people}
          onselect={go}
          onopen={(id) => {
            go(id);
            view = "card";
          }}
          onchanged={applyEdited}
          onerror={(m) => (error = m)}
          bind:requestNew={newViewRequest}
          onautotree={autoTree}
        />
        {/key}
        </Guard>
      {:else if !treeShown}
      <section class="detail">
        <CardName />
        {#if card}
          <Guard part="card" where="karta osoby" key={card}>
          <PersonCardView
            {card}
            people={tree.people}
            customLabels={tree.custom_labels}
            usesRegistry={tree.uses_registry}
            onselect={go}
            onchanged={applyEdited}
            onerror={(m) => (error = m)}
            onsaveview={saveTreeAsView}
            onfeature={(f) => (openFeature = f)}
            onshowtree={() => ((treeKept = null), (view = "tree"))}
            ontogglehome={() => selected !== null && toggleHome(selected)}
            pinItem={pinItem(card.person.id)}
            trail={{ ids: history, pos: historyPos, back, forward, jump }}
            {home}
          />
          </Guard>
        {:else if tree.people.length === 0}
          <div class="empty-tree">
            <p class="muted">{t().info.noPeople}</p>
            <button class="primary" onclick={() => addPerson()}>{t().info.addFirst}</button>
          </div>
        {/if}
      </section>
      {/if}
      </div>
    </div>
  {:else if starting}
    <p class="opening" role="status">{t().start.opening}</p>
  {:else}
    <div class="empty">
      {#if missing}{@render missingFile()}{/if}
      <h1>Atavia 2</h1>
      <p>{t().start.intro}</p>
      <div class="start-buttons">
        <button class="primary" onclick={openTree} disabled={busy}>{t().start.openTree}</button>
        <button onclick={newTree} disabled={busy}>{t().start.newTree}</button>
      </div>
      {#if recent.length}
        <div class="recent">
          <h2>{t().start.recent}</h2>
          <ul>
            {#each recent as f (f.path)}
              <li>
                <button class="link" onclick={() => openRecent(f.path)} disabled={busy} title={f.path}>
                  <strong>{f.name || fileName(f.path)}</strong>
                  <span>{folderHint(f.path, recent)}/{fileName(f.path)}</span>
                </button>
                <button class="forget" onclick={() => { recent = forgetFile(f.path); if (missing === f.path) missing = null; }} title={t().start.forget} aria-label={t().start.forget}>✕</button>
              </li>
            {/each}
          </ul>
          <label class="auto">
            <input type="checkbox" bind:checked={openLast} onchange={() => setOpenLastOnStart(openLast)} />
            {t().start.openLast}
          </label>
        </div>
      {/if}
      <!-- i když naposledy otevřené chybí: rodokmen se mohl ze seznamu odebrat -->
      {#if !isPortable}<button class="restore" onclick={() => (backups = { tab: "backups", path: null })} disabled={busy}>{t().app.restoreFromBackup}</button>{/if}
    </div>
  {/if}
</div>

{#if creating && tree}
  <Modal title={t().app.newPerson} onclose={() => (creating = null)} wide>
    <PersonEditor
      bind:data={creating}
      customLabels={tree.custom_labels}
      usesRegistry={tree.uses_registry}
      onedited={(e) => applyEdited(e)}
      check={(data) => invoke("check_person", { id: null, data, anchor: null, relative: null })}
    />
    {#snippet footer()}
      <button onclick={() => (creating = null)}>{t().common.cancel}</button>
      <button class="primary" onclick={saveNewPerson}>{t().common.add}</button>
    {/snippet}
  </Modal>
{/if}

{#if tree}
  <datalist id="places">
    {#each tree.places as place}<option value={place}></option>{/each}
  </datalist>
  <!-- nabídky hodnot při psaní (jako v Ancestry 1) -->
  <datalist id="sg-given">{#each tree.suggestions.given as v}<option value={v}></option>{/each}</datalist>
  <datalist id="sg-surname">{#each tree.suggestions.surnames as v}<option value={v}></option>{/each}</datalist>
  <datalist id="sg-surname-male">{#each tree.suggestions.surnames_male ?? tree.suggestions.surnames as v}<option value={v}></option>{/each}</datalist>
  <datalist id="sg-surname-female">{#each tree.suggestions.surnames_female ?? tree.suggestions.surnames as v}<option value={v}></option>{/each}</datalist>
  <datalist id="sg-prefix">{#each tree.suggestions.prefix_titles as v}<option value={v}></option>{/each}</datalist>
  <datalist id="sg-suffix">{#each tree.suggestions.suffix_titles as v}<option value={v}></option>{/each}</datalist>
  {#each Object.entries(tree.suggestions.details) as [kind, values] (kind)}
    <datalist id="sg-detail-{kind}">{#each values as v}<option value={v}></option>{/each}</datalist>
  {/each}
  {#each Object.entries(tree.suggestions.attributes) as [kind, values] (kind)}
    <datalist id="sg-attr-{kind}">{#each values as v}<option value={v}></option>{/each}</datalist>
  {/each}
  {#each Object.entries(tree.suggestions.descriptions) as [kind, values] (kind)}
    <datalist id="sg-desc-{kind}">{#each values as v}<option value={v}></option>{/each}</datalist>
  {/each}
{/if}

{#if opening && !starting}
  <div class="toast slow" role="status">{t().start.opening}</div>
{:else if toast}
  <div class="toast" class:undo={!!toastUndo} role="status">
    {toast}
    {#if toastUndo && tree?.history.undo === toastUndo}
      <button
        onclick={() => {
          toast = "";
          historyStep("undo");
        }}>{t().menu.undo}</button
      >
    {/if}
  </div>
{/if}

<!-- otázka „komu se změna týká“ (rodiče jen jedné osobě, nebo i sourozencům …) -->
<ScopeChoice />

<style>
  /* Barvy, písmo a základní vzhled tlačítek a polí jsou v $lib/theme.css (motivy). */
  .app { display: flex; flex-direction: column; height: 100vh; }
  header {
    display: flex; flex-wrap: wrap; align-items: center; gap: 0.3rem 0.2rem; padding: 0.45rem 0.75rem;
    background: var(--header-bg); border-bottom: 1px solid var(--border); box-shadow: var(--shadow-sm);
    /* nad vším v okně kromě dialogů (20): otevřená nabídka lišty jinak propouštěla táhlo
       seznamu osob a další prvky s vlastní vrstvou */
    position: relative; z-index: 10;
  }
  /* Úzké okno nebo delší texty v jiném jazyce: lišta se zalomí do dalšího řádku,
     tlačítka se ale nelámou uvnitř. */
  header :global(button), header span { white-space: nowrap; }
  /* tlačítka lišty bez rámečku, rámeček jen při najetí */
  header :global(button) { border-color: transparent; background: transparent; padding: 0.3rem 0.55rem; }
  header :global(button:hover:not(:disabled)) { background: var(--hover); }
  header .glyph { padding: 0.35rem 0.45rem; }
  /* domovská osoba není nastavená: tlačítko jen poradí, jak ji nastavit */
  header .glyph.home.unset { opacity: 0.55; }
  header .settings-btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  /* pravá skupina (aktualizace, nastavení) se při zalomení přesune celá */
  .header-end { flex: 1; margin-left: 0.6rem; display: flex; align-items: center; justify-content: flex-end; gap: 0.4rem; }
  header .update, header .update:hover:not(:disabled) { background: var(--ok); color: #fff; border-color: var(--ok); }
  .saved { margin-left: 0.05rem; font-size: 0.8rem; padding: 0.1rem 0.55rem; border-radius: 1rem; color: var(--ok); background: var(--ok-bg); cursor: default; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error { padding: 0.5rem 0.75rem; background: var(--danger-bg); color: var(--danger-ink); }
  .error-text { color: var(--danger); }
  .password { display: flex; align-items: center; gap: 0.5rem; padding: 0.5rem 0.75rem; background: var(--panel); border-bottom: 1px solid var(--border); }
  .main { flex: 1; display: flex; min-height: 0; }
  /* strom na celé ploše okna: zůstane jen plocha stromu, chybová hláška a okna nad ním */
  .full > header, .full > .read-only, .full > :global(.lock-bar), .full .main > :global(:not(.right)),
  .full .right :global(:is(.tree, .fan, .views) > .toolbar), .full .right :global(.tree-settings) { display: none; }
  .full .right { position: relative; }
  aside { width: 22rem; flex: none; display: flex; flex-direction: column; border-right: 1px solid var(--border); background: var(--panel); }
  .list-head { display: flex; gap: 0.4rem; margin: 0.5rem; }
  .search { flex: 1; min-width: 0; }
  .sep { width: 1px; height: 1.2rem; margin: 0 0.35rem; background: var(--border); }
  .empty-tree { text-align: center; margin-top: 4rem; }
  .no-match { display: flex; flex-direction: column; align-items: flex-start; gap: 0.3rem; padding: 0.75rem; }
  .link { border: none; background: transparent; text-decoration: underline; color: inherit; padding: 0 0.3rem; }
  .toast {
    position: fixed; bottom: 1.25rem; left: 50%; transform: translateX(-50%); z-index: 30;
    padding: 0.55rem 1.1rem; border-radius: var(--radius-lg); background: var(--ink); color: var(--panel); font-size: 0.9rem;
    box-shadow: var(--shadow-lg); pointer-events: none;
  }
  /* rychlé otevření proběhne bez hlášky */
  .toast.slow { bottom: auto; top: 45%; font-size: 1rem; animation: opening-in 0.2s 0.4s both; }
  .toast.undo { pointer-events: auto; display: flex; align-items: center; gap: 0.8rem; }
  .toast button { background: transparent; color: inherit; border: 1px solid currentColor; padding: 0.15rem 0.7rem; font-weight: 600; }
  .count { padding: 0 0.75rem 0.25rem; }
  .split { display: inline-flex; }
  .split > button:first-child { border-top-right-radius: 0; border-bottom-right-radius: 0; }
  .split > button.add-sex { border-top-left-radius: 0; border-bottom-left-radius: 0; border-left: none; padding-inline: 0.4rem; }
  /* vypadá jako pole a roste do volného místa; v úzkém okně se text zkrátí, lišta se kvůli němu nezalomí */
  header .find {
    display: inline-flex; align-items: center; gap: 0.4rem; flex: 1 0 auto; width: 9rem; max-width: 21rem; box-sizing: border-box;
    color: var(--muted); border-color: var(--border-strong); background: var(--panel); text-align: left;
  }
  .find-text { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  header .find kbd { font: inherit; font-size: 0.75rem; padding: 0 0.3rem; border: 1px solid var(--border); border-radius: 4px; }
  /* nadpis skupiny (příjmení) zůstává při rolování nahoře, aby bylo vždy vidět, čí jsou jména pod ním */
  aside li.group {
    position: sticky; top: 0; z-index: 1; /* pod horní lištou a jejími nabídkami */ display: flex; justify-content: space-between;
    padding: 0.45rem 0.6rem 0.2rem; background: var(--panel); border-bottom: 1px solid var(--border);
    color: var(--ink); font-weight: 700;
  }
  /* rejstřík rodin: nadpis rodiny rozbalí a sbalí osoby pod ním */
  aside li.group.foldable { padding: 0; }
  aside li.group .family { display: flex; align-items: center; gap: 0.5rem; margin: 0; padding: 0.45rem 0.6rem; border-radius: 0; font: inherit; font-weight: 500; color: inherit; }
  aside li.group .family::before { content: ""; flex: none; border: 0.25rem solid transparent; border-left-color: var(--muted); border-right-width: 0; }
  aside li.group .family[aria-expanded="true"]::before { transform: rotate(90deg); }
  aside li.group .family[aria-expanded="true"] { font-weight: 700; }
  aside li.group .family.selected { color: var(--accent); }
  aside li.group .family span:first-child { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  aside li.group span:last-child { color: var(--muted); font-weight: 600; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  aside mark { background: var(--warn-bg, #ffe28a); color: inherit; border-radius: 2px; }
  .id { font-variant-numeric: tabular-nums; }
  .filled { font-variant-numeric: tabular-nums; color: var(--ok); }
  .filled.low { color: var(--danger); }
  /* scroll-padding: osoba posunutá do pohledu se neschová pod přilepený nadpis skupiny */
  aside ul { list-style: none; margin: 0; padding: 0 0.4rem 0.4rem; overflow-y: auto; flex: 1; scroll-padding-top: 2.2rem; }
  aside li button {
    width: 100%; text-align: left; border: none; border-radius: var(--radius); padding: 0.35rem 0.6rem; margin: 1px 0;
    display: grid; grid-template-columns: 0.6rem 1fr auto; column-gap: 0.5rem; background: transparent;
  }
  aside li button:hover { background: var(--hover); }
  /* okraje tlačítek zůstanou v řádku, aby změřená výška řádku seděla (virtuální seznam) */
  aside ul.people > li:not(.group, .spacer) { display: flow-root; }
  aside ul.people > li.spacer { display: block; padding: 0; margin: 0; }
  aside li button.active { background: var(--selected); box-shadow: inset 3px 0 0 var(--accent); }
  .name { font-family: var(--font-name); }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; margin-top: 0.35rem; grid-column: 1; grid-row: 1 / span 2; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .name { grid-column: 2; grid-row: 1; }
  /* ID a vyplnění vpravo na řádku se jménem */
  .meta { grid-column: 3; grid-row: 1; display: flex; gap: 0.4rem; white-space: nowrap; align-self: baseline; }
  .dates { grid-column: 2 / span 2; grid-row: 2; }
  .direct-ancestor { color: var(--muted); font-size: 0.7rem; }
  /* kompaktní seznam: osoba na jednom řádku, jméno vlevo, roky vpravo (jako v Ancestry 1) */
  ul.compact li button { grid-template-columns: 0.6rem minmax(0, 1fr) auto auto; padding: 0.1rem 0.5rem; margin: 0; align-items: baseline; }
  ul.compact .sex { grid-row: 1; align-self: center; margin-top: 0; }
  ul.compact .name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  ul.compact .dates { grid-column: 4; grid-row: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 12rem; text-align: right; }
  .tree-slot { display: contents; }
  .tree-slot[hidden] { display: none; }
  .right { flex: 1; display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .detail { --detail-y: 1.5rem; --detail-x: 2rem; flex: 1; padding: var(--detail-y) var(--detail-x); overflow-y: auto; }
  .count-badge {
    margin-left: 0.4rem; padding: 0 0.35rem; border-radius: 1rem; font-size: 0.75rem;
    background: var(--warn-bg); color: var(--warn-ink);
  }
  /* text se ukáže jen u rodokmenu, který se otevírá déle; jinak by jen problikl */
  .opening { margin: auto; color: var(--muted); animation: opening-in 0.2s 0.8s both; }
  @keyframes opening-in { from { opacity: 0; } }
  .empty { margin: auto; text-align: center; max-width: 30rem; }
  .empty :global(h1) { font-family: var(--font-name); }
  .start-buttons { display: flex; gap: 0.5rem; justify-content: center; flex-wrap: wrap; }
  .recent { margin-top: 2rem; text-align: left; }
  .recent h2 { font-size: 0.9rem; color: var(--muted); font-weight: 600; margin: 0 0 0.4rem; }
  .recent ul { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: var(--radius-lg); overflow: hidden; background: var(--panel); box-shadow: var(--shadow-sm); }
  .recent li { display: flex; align-items: stretch; border-top: 1px solid var(--border); }
  .recent li:first-child { border-top: none; }
  .recent .link { text-decoration: none; color: inherit; flex: 1; display: flex; flex-direction: column; align-items: flex-start; gap: 0.1rem; border: none; border-radius: 0; background: transparent; padding: 0.5rem 0.75rem; text-align: left; }
  .recent .link:hover { background: var(--hover); box-shadow: none; }
  .recent .link span { font-size: 0.8rem; color: var(--muted); }
  .recent .forget { border: none; border-radius: 0; background: transparent; color: var(--muted); padding: 0 0.75rem; }
  .recent .forget:hover { color: var(--danger); }
  .empty .restore { margin-top: 0.6rem; border: none; background: transparent; padding: 0.2rem 0; color: var(--accent); }
  .recent .auto { display: flex; align-items: center; gap: 0.5rem; margin-top: 0.6rem; font-size: 0.85rem; color: var(--muted); }
</style>
