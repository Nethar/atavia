<script lang="ts">
  import { announceDeleted } from "$lib/deleted.svelte";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Správa míst: údaje místa (druh, nadřazené místo, souřadnice, další názvy),
  // sloučení variant téhož místa a mazání nepoužitých míst. Každá změna je krok
  // historie, jde tedy vrátit tlačítkem Zpět.
  import { invoke } from "@tauri-apps/api/core";
  import { tick, untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { eventLabel } from "$lib/labels";
  import type { Edited, UiError } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { fold } from "../search/api";
  import { hasWord } from "$lib/wordMatch";
  import { formatCoords, parseCoords } from "./coords";
  import { mapyUrl } from "./mapy";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { errorText } from "$lib/util";
  import { VirtualRows } from "$lib/virtualRows.svelte";
  import {
    PLACE_KINDS,
    type AddressHit,
    type CoordinateItem,
    type CoordinateProposal,
    type GazetteerHit,
    type PlaceData,
    type PlaceInfo,
    type PlaceTown,
    type PlaceUse,
    type TownRename,
  } from "./types";

  let {
    app,
    onclose,
    focusName = null,
    onlyMissing = false,
  }: FeatureProps & {
    /** Otevře rovnou místo tohoto jména (z mapy: místo bez souřadnic). */
    focusName?: string | null;
    /** Seznam hned zúžený na místa bez souřadnic. */
    onlyMissing?: boolean;
  } = $props();

  let places = $state.raw<PlaceInfo[]>([]);
  let variants = $state.raw<number[][]>([]);
  let current = $state<number | null>(null);
  let query = $state("");
  let onlyVariants = $state(false);
  let noCoords = $state(untrack(() => onlyMissing));
  /** Seznam seskupený podle obce (volba se pamatuje). */
  let byTown = $state(localStorage.getItem("placesByTown") === "1");
  /** Nejpoužívanější místa nahoře místo abecedy (volba se pamatuje). */
  let byCount = $state(localStorage.getItem("placesByCount") === "1");
  let towns = $state.raw<PlaceTown[]>([]);
  /** Rozbalené obce v seskupeném seznamu. */
  let open = $state<Set<string>>(new Set());
  // přejmenování obce: nový název a náhled změn
  let renaming = $state<string | null>(null);
  let renameTo = $state("");
  let renamePlan = $state<TownRename[] | null>(null);
  let renameBusy = $state(false);
  /** Návrhy obcí pro všechna místa bez souřadnic (tečky v seznamu, karta „Kde to je?“). */
  let suggestions = $state.raw<CoordinateProposal[]>([]);
  /** Místa, u kterých uživatel kartu odmítl („nechat bez polohy“). */
  let dismissed = $state<Set<number>>(new Set());
  /** Místa se souřadnicemi, která dostala nový název: poloha se nabídne znovu podle něj
   *  (`null` = seznam obcí nový název nezná). */
  let renamed = $state<Map<number, CoordinateProposal | null>>(new Map());
  let error = $state("");

  // formulář vybraného místa
  let form = $state<PlaceData>(empty());
  let parentName = $state("");
  let coordsText = $state("");
  let uses = $state<PlaceUse[]>([]);
  let mergeChecked = $state<Set<number>>(new Set());
  let mergeName = $state("");
  // karta „Kde to je?“: volba obce, ruční hledání, přesná adresa přes internet
  let choice = $state(0);
  let showAll = $state(false);
  let searching = $state(false);
  let searchText = $state("");
  let hits = $state<GazetteerHit[] | null>(null);
  let nest = $state(true);
  /** Potvrzená obec platí i pro ostatní místa téže obce bez souřadnic. */
  let withSame = $state(true);
  let addresses = $state<AddressHit[] | null>(null);
  let addressBusy = $state(false);
  let addressChoice = $state(0);
  let lastDone = $state("");
  /** Právě ručně zadaná poloha: nabídne se i ostatním místům téže obce (`base`). */
  let typed = $state<{ id: number; lat: number; lon: number; base: string } | null>(null);
  /** Karta detailu místa; zůstává stejná i při přepnutí na jiné místo. */
  let tab = $state<"location" | "details" | "merge" | "uses">("location");
  // hromadné doplnění
  let proposals = $state.raw<CoordinateProposal[] | null>(null);
  let accepted = $state<Set<number>>(new Set());
  let picked = $state<Map<number, number>>(new Map());
  let nestAll = $state(true);

  const byId = $derived(new Map(places.map((p) => [p.id, p])));
  const place = $derived(current === null ? null : (byId.get(current) ?? null));
  const variantOf = $derived.by(() => {
    const m = new Map<number, number[]>();
    for (const g of variants) for (const id of g) m.set(id, g);
    return m;
  });
  const filtered = $derived.by(() => {
    const q = fold(query.trim());
    return places.filter(
      (p) =>
        (!q ||
          hasWord(fold(p.data.name), q) ||
          p.data.names.some((n) => hasWord(fold(n.name), q))) &&
        (!onlyVariants || variantOf.has(p.id)) &&
        (!noCoords || p.data.lat === null),
    );
  });
  /** Při „jen variantách“ drží varianty téhož místa pohromadě. */
  const shown = $derived.by(() => {
    // řazení je stálé, při stejném počtu zůstává abeceda
    if (!onlyVariants) return byCount ? [...filtered].sort((a, b) => b.events - a.events) : filtered;
    const ids = new Set(filtered.map((p) => p.id));
    const sum = (g: number[]) => g.reduce((n, id) => n + (byId.get(id)?.events ?? 0), 0);
    const sets = byCount ? [...variants].sort((a, b) => sum(b) - sum(a)) : variants;
    return sets.flat().filter((id) => ids.has(id)).map((id) => byId.get(id)!);
  });
  const townOf = $derived(new Map(towns.map((t) => [t.place, t.town])));
  /** Seskupený seznam: obce s místy (obec s jediným stejnojmenným místem je jen místo). */
  const groups = $derived.by(() => {
    if (!byTown) return [];
    const m = new Map<string, PlaceInfo[]>();
    for (const p of shown) {
      const town = townOf.get(p.id) ?? p.data.name;
      const list = m.get(town);
      if (list) list.push(p);
      else m.set(town, [p]);
    }
    return [...m.entries()]
      .map(([town, list]) => ({
        town,
        list,
        events: list.reduce((n, p) => n + p.events, 0),
        single: list.length === 1 && list[0].data.name === town,
      }))
      .sort((a, b) => (byCount ? b.events - a.events : 0) || a.town.localeCompare(b.town, "cs"));
  });
  /** Řádky seznamu: místa, u seskupení i nadpisy obcí a místa rozbalených obcí. */
  type Row = { key: string; place: PlaceInfo; inner: boolean } | { key: string; town: string; count: number; events: number; expanded: boolean };
  const rows = $derived.by((): Row[] => {
    if (!byTown) return shown.map((p) => ({ key: `p${p.id}`, place: p, inner: false }));
    return groups.flatMap((g): Row[] => {
      if (g.single) return [{ key: `p${g.list[0].id}`, place: g.list[0], inner: false }];
      const expanded = open.has(g.town) || !!query.trim();
      const head: Row = { key: `t${g.town}`, town: g.town, count: g.list.length, events: g.events, expanded };
      return expanded ? [head, ...g.list.map((p): Row => ({ key: `p${p.id}`, place: p, inner: true }))] : [head];
    });
  });
  // seznam má všechna místa, u velkého rodokmenu se kreslí jen viditelné řádky
  const virt = new VirtualRows(() => rows, () => false);
  let listEl = $state<HTMLElement | null>(null);

  /** Po změně hledání nebo filtru začíná seznam znovu nahoře. */
  function toTop() {
    listEl?.scrollTo({ top: 0 });
    virt.scrollTop = 0;
  }

  const suggestionOf = $derived(new Map(suggestions.map((p) => [p.place, p])));
  const suggestion = $derived(current === null ? null : (suggestionOf.get(current) ?? renamed.get(current) ?? null));
  /** Možnosti v kartě: ruční hledání, jinak návrh (u víc obcí všechny). */
  const cardHits = $derived<GazetteerHit[]>(
    searching ? (hits ?? []) : suggestion ? (suggestion.ambiguous ? suggestion.options : [suggestion.hit]) : [],
  );
  /** Číslo domu v názvu vybraného místa (i když ho seznam obcí nezná). */
  const house = $derived(place ? houseNumber(place) : null);
  const showCard = $derived(
    !!place && (place.data.lat === null || renamed.has(place.id)) && !dismissed.has(place.id),
  );
  /** Ostatní místa téže obce, která ještě nemají souřadnice (další domy, obec sama). Při ručním
   *  hledání stačí stejný název i nadřazené místo, jinak musí obec patřit i k jejich návrhu. */
  const sameTown = $derived.by(() => {
    const hit = cardHits[choice];
    if (!place || !showCard || !hit) return [];
    return withoutCoords(place, baseOf(place)).filter((p) => {
      const own = suggestionOf.get(p.id);
      const offered = !!own && [own.hit, ...own.options].some((h) => h.lat === hit.lat && h.lon === hit.lon);
      return offered || (searching && p.data.parent === place.data.parent);
    });
  });
  /** Místa, která potvrzení karty doplní kromě vybraného. */
  const alsoFill = $derived(withSame ? sameTown : []);
  /** Je mezi doplňovanými místy dům, který se dá zařadit pod obec? */
  const canNest = $derived(
    !!place && [place, ...alsoFill].some((p) => houseNumber(p) !== null && p.data.parent === null),
  );
  /** Ostatní místa obce, kterým jde dát právě ručně zadanou polohu. */
  const typedSame = $derived(
    place && typed?.id === place.id
      ? withoutCoords(place, typed.base).filter((p) => p.data.parent === place.data.parent)
      : [],
  );
  const pending = $derived(suggestions.length);
  const coords = $derived(parseCoords(coordsText));
  const coordsBad = $derived(coordsText.trim() !== "" && coords === null);
  const ownVariants = $derived(
    current === null ? [] : (variantOf.get(current) ?? []).filter((id) => id !== current),
  );
  const mergeExtra = $derived.by(() => {
    const name = mergeName.trim();
    if (!name) return null;
    const p = places.find((x) => x.data.name === name);
    return p && p.id !== current ? p : null;
  });

  function empty(): PlaceData {
    return { name: "", kind: "", lat: null, lon: null, parent: null, note: "", names: [] };
  }

  /** „Sloupnice 303“, „Sloupnice č.p. 303“ → „Sloupnice“ a „303“ (bez čísla null). */
  function splitHouse(name: string): { base: string; house: string | null } {
    const m = /^(.*\p{L}.*?)[\s,]+(?:(?:č\.?\s*p\.?|č\.?\s*ev\.?|č\.)\s*)?(\d+(?:\/\d+)?\p{L}?)$/iu.exec(name.trim());
    return m ? { base: m[1], house: m[2] } : { base: name.trim(), house: null };
  }

  function proposalOf(p: PlaceInfo): CoordinateProposal | null {
    return suggestionOf.get(p.id) ?? renamed.get(p.id) ?? null;
  }

  function houseNumber(p: PlaceInfo): string | null {
    return proposalOf(p)?.house ?? splitHouse(p.data.name).house;
  }

  /** Název obce v názvu místa, bez čísla domu. */
  function baseOf(p: PlaceInfo): string {
    return proposalOf(p)?.base_name ?? splitHouse(p.data.name).base;
  }

  /** Jiná místa s obcí tohoto názvu, která nemají souřadnice (kromě ponechaných bez polohy). */
  function withoutCoords(than: PlaceInfo, base: string) {
    const b = fold(base);
    return places.filter(
      (p) => p.id !== than.id && p.data.lat === null && !dismissed.has(p.id) && fold(baseOf(p)) === b,
    );
  }

  async function loadTowns() {
    towns = await invoke<PlaceTown[]>("place_towns").catch(() => []);
  }

  async function toggleByTown() {
    localStorage.setItem("placesByTown", byTown ? "1" : "0");
    if (byTown) await loadTowns();
  }

  function toggleTown(town: string) {
    const next = new Set(open);
    if (next.has(town)) next.delete(town);
    else next.add(town);
    open = next;
  }

  async function startRename(town: string) {
    if (!(await flush())) return;
    proposals = null;
    renaming = town;
    renameTo = town;
    renamePlan = null;
  }

  // náhled přejmenování se počítá při psaní nového názvu
  $effect(() => {
    const town = renaming;
    const to = renameTo.trim();
    if (town === null || !to || to === town) {
      renamePlan = null;
      return;
    }
    const timer = setTimeout(() => {
      invoke<TownRename[]>("town_rename_preview", { town, name: to })
        .then((plan) => {
          if (renaming === town && renameTo.trim() === to) renamePlan = plan;
        })
        .catch((e) => (error = errorText(e)));
    }, 200);
    return () => clearTimeout(timer);
  });

  async function confirmRename() {
    if (renaming === null || renameBusy) return;
    renameBusy = true;
    // chyba uložení okno nezasekne: zůstane otevřené s hláškou a jde znovu nebo zrušit
    const ok = await run("town_rename", { town: renaming, name: renameTo.trim() }, tx().renamed);
    renameBusy = false;
    if (ok) {
      const to = renameTo.trim();
      renaming = null;
      renamePlan = null;
      open = new Set([...open].filter((t) => t !== to).concat(to));
    }
  }

  async function loadSuggestions() {
    suggestions = await invoke<CoordinateProposal[]>("place_coord_proposals", { place: null }).catch(() => []);
  }

  async function reload() {
    try {
      [places, variants] = await Promise.all([
        invoke<PlaceInfo[]>("places_overview"),
        invoke<number[][]>("place_variants"),
      ]);
      if (byTown) await loadTowns();
      // návrhy obcí se dopočítají vedle, okno na ně nečeká
      loadSuggestions();
      if (current !== null && !byId.has(current)) current = null;
      const focus = untrack(() => focusName);
      const first = current === null && focus ? places.find((p) => p.data.name === focus) : undefined;
      await select(current ?? first?.id ?? (byCount ? shown[0]?.id : undefined) ?? places[0]?.id ?? null);
      if (first) {
        await tick();
        virt.reveal(listEl, `p${first.id}`);
        await tick();
        document.querySelector(".list button.active")?.scrollIntoView({ block: "nearest" });
      }
    } catch (e) {
      error = errorText(e);
    }
  }
  reload();

  async function select(id: number | null) {
    current = id;
    if (typed?.id !== id) typed = null;
    hits = null;
    searching = false;
    showAll = false;
    choice = 0;
    nest = true;
    withSame = true;
    addresses = null;
    addressChoice = 0;
    error = "";
    mergeChecked = new Set();
    mergeName = "";
    const p = id === null ? null : byId.get(id);
    form = p ? structuredClone($state.snapshot(p.data)) : empty();
    parentName = p?.data.parent != null ? (byId.get(p.data.parent)?.data.name ?? "") : "";
    parentOrig = parentName;
    coordsText = p ? formatCoords(p.data.lat, p.data.lon) : "";
    uses = id === null ? [] : await invoke<PlaceUse[]>("place_uses", { place: id }).catch(() => []);
  }

  /** Provede úpravu v jádře a promítne ji do okna; vrátí nový přehled míst. */
  /** `deleted`: smazané místo (oznámení s tlačítkem Zpět místo `done`). */
  async function run(cmd: string, args: Record<string, unknown>, done: string, deleted?: string) {
    error = "";
    try {
      const edited = await trackSave(
        () => ({ title: tx().title, lines: place ? [place.data.name] : [] }),
        () => invoke<Edited<PlaceInfo[]>>(cmd, args),
      );
      app.applyEdited(edited);
      places = edited.value;
      variants = await invoke<number[][]>("place_variants");
      if (byTown) await loadTowns();
      await loadSuggestions();
      if (deleted) announceDeleted(deleted, edited);
      else app.notify(done);
      return true;
    } catch (e) {
      error = errorText(e);
      return false;
    }
  }

  /** Název jako v jádře (mezery se slučují). */
  const normName = (n: string) => n.split(/\s+/).filter(Boolean).join(" ");
  /** Jiné místo, kterému už patří nově napsaný název (nabídne se sloučení). */
  const nameTaken = $derived.by(() => {
    if (!place) return undefined;
    const n = normName(form.name);
    if (!n || n === place.data.name) return undefined;
    return places.find((p) => p.id !== place.id && p.data.name === n);
  });

  /** Název nadřazeného místa, jak byl při výběru místa (pro poznání změny). */
  let parentOrig = "";

  /** Liší se formulář od uloženého místa? */
  function dirty(): boolean {
    if (!place) return false;
    const d = place.data;
    const names = (n: PlaceData["names"]) => JSON.stringify(n.filter((x) => x.name.trim()));
    return (
      form.name.trim() !== d.name ||
      form.kind !== d.kind ||
      form.note.trim() !== d.note ||
      parentName.trim() !== parentOrig ||
      coordsText.trim() !== formatCoords(d.lat, d.lon) ||
      names($state.snapshot(form.names)) !== names(d.names)
    );
  }

  /** Uloží rozepsaný detail místa (při zavření okna, přepnutí místa a před jinou akcí). */
  async function flush(): Promise<boolean> {
    return !dirty() || (await save(false));
  }

  /** Před zavřením okna nebo přepnutím místa: uloží, co jde. Okno se nikdy nezasekne –
   *  když se změna uložit nedá (název jiného místa, špatné souřadnice …), zahodí se
   *  a zobrazí se upozornění, co se neuložilo. */
  async function flushOrDrop() {
    if (!dirty() || (await save(false))) return;
    const name = place?.data.name ?? "";
    const reason = error;
    error = "";
    app.notify(tx().notSaved(name, reason));
  }

  async function close() {
    await flushOrDrop();
    onclose();
  }

  async function choose(id: number) {
    // při hledání variant je hned vidět, co se dá sloučit
    if (onlyVariants) tab = "merge";
    renaming = null;
    if (id === current) return;
    await flushOrDrop();
    lastDone = "";
    await select(id);
  }

  /** Nový název patří jinému místu: sloučit toto místo do něj (ostatní změny se nejdřív uloží). */
  async function mergeIntoTaken() {
    const target = nameTaken;
    if (!target || !place) return;
    const id = place.id;
    form.name = place.data.name;
    if (!(await flush())) return;
    if (await run("place_merge", { target: target.id, others: [id] }, tx().merged)) await select(target.id);
  }

  /** Ukládání místa jdou po sobě, aby se dvě současná nepřepsala. */
  let saving: Promise<unknown> = Promise.resolve();
  function inTurn<T>(job: () => Promise<T>): Promise<T> {
    const next = saving.then(job);
    saving = next.catch(() => {});
    return next;
  }

  const save = (reselect = true) => inTurn(() => saveForm(reselect));

  async function saveForm(reselect: boolean): Promise<boolean> {
    if (current === null) return true;
    if (coordsBad) {
      error = tx().coordsBad;
      return false;
    }
    if (nameTaken) {
      error = tx().nameTakenAsk(nameTaken.data.name);
      return false;
    }
    let parent: number | null = null;
    const pname = parentName.trim();
    if (pname) {
      const found = places.find((p) => p.data.name === pname);
      if (found) parent = found.id;
      else {
        if (!(await run("place_add", { data: { ...empty(), name: pname } }, tx().saved))) return false;
        parent = places.find((p) => p.data.name === pname)?.id ?? null;
      }
    }
    const data: PlaceData = {
      ...$state.snapshot(form),
      parent,
      lat: coords?.lat ?? null,
      lon: coords?.lon ?? null,
      names: form.names.filter((n) => n.name.trim()),
    };
    const id = current;
    const before = place?.data;
    if (!(await run("place_update", { id, data }, tx().saved))) return false;
    if (before) await afterUpdate(id, before);
    if (reselect) await select(id);
    return true;
  }

  /** Po uložení místa: s novým názvem se poloha hledá znovu, ručně změněná poloha platí. */
  async function afterUpdate(id: number, before: PlaceData) {
    const now = byId.get(id)?.data;
    if (!now) return;
    const next = new Map(renamed);
    if (now.lat !== before.lat || now.lon !== before.lon) next.delete(id);
    else if (now.name !== before.name && now.lat !== null) {
      const [found] = await invoke<CoordinateProposal[]>("place_coord_proposals", { place: id }).catch(() => []);
      // poloha, která novému názvu odpovídá, zůstane bez ptaní
      const same = (h: GazetteerHit) => Math.abs(h.lat - now.lat!) < 0.0005 && Math.abs(h.lon - now.lon!) < 0.0005;
      if (found && [found.hit, ...found.options].some(same)) next.delete(id);
      else next.set(id, found ?? null);
    }
    renamed = next;
    if (now.name !== before.name) {
      dismissed = new Set([...dismissed].filter((x) => x !== id));
      lastDone = "";
    }
  }

  /** Přepne kartu detailu. Před Polohou se uloží nový název, aby se hledalo podle něj;
   *  když uložit nejde (prázdný název, název jiného místa), zůstane karta s názvem. */
  async function openTab(next: typeof tab) {
    if (next === "location" && place && normName(form.name) !== place.data.name && !coordsBad) {
      if (!(await save())) return;
    }
    tab = next;
  }

  /** Pole s názvem na kartě Údaje a názvy, název označený k přepsání. */
  async function editName() {
    tab = "details";
    await tick();
    const input = document.querySelector<HTMLInputElement>("#place-name");
    input?.focus();
    input?.select();
  }

  async function addPlace() {
    if (!(await flush())) return;
    const base = tx().newPlaceName;
    let name = base;
    for (let i = 2; places.some((p) => p.data.name === name); i++) name = `${base} ${i}`;
    if (await run("place_add", { data: { ...empty(), name } }, tx().saved)) {
      query = "";
      onlyVariants = false;
      noCoords = false;
      await select(places.find((p) => p.data.name === name)?.id ?? null);
      // nové místo hned čeká na svůj název
      await editName();
    }
  }

  async function merge() {
    if (current === null || !(await flush())) return;
    const others = [...mergeChecked];
    if (mergeExtra) others.push(mergeExtra.id);
    const id = current;
    if (others.length && (await run("place_merge", { target: id, others }, tx().merged))) select(id);
  }

  async function remove() {
    if (current === null) return;
    const name = places.find((x) => x.id === current)?.data.name ?? "";
    if (await run("place_delete", { id: current }, tx().deleted, name)) select(places[0]?.id ?? null);
  }

  function toggle(id: number) {
    const s = new Set(mergeChecked);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    mergeChecked = s;
  }

  function year(v: string): number | null {
    const n = parseInt(v, 10);
    return Number.isFinite(n) ? n : null;
  }

  /** Ruční hledání obce v seznamu obcí („Ne, jiná obec…“). */
  async function startSearch() {
    searching = true;
    searchText = suggestion?.base_name ?? place?.data.name.replace(/[\s,]+(?:č\.?\s*p\.?\s*)?\d+\p{L}?$/iu, "") ?? "";
    await findCoords();
  }

  async function findCoords() {
    choice = 0;
    showAll = false;
    hits = await invoke<GazetteerHit[]>("place_lookup", { query: searchText }).catch(() => []);
  }

  function hitArea(hit: GazetteerHit) {
    return [hit.district, hit.region, hit.country].filter(Boolean).join(", ");
  }

  /** Doplnění pro místo: obec ze seznamu obcí, případně přesná adresa; dům pod obec. */
  function item(id: number, hasHouse: boolean, hit: GazetteerHit, nestIt: boolean, exact?: AddressHit): CoordinateItem {
    const p = byId.get(id);
    const under = hasHouse && nestIt && p?.data.parent == null && p?.data.name !== hit.name;
    return {
      place: id,
      lat: exact?.lat ?? hit.lat,
      lon: exact?.lon ?? hit.lon,
      kind: hasHouse ? "address" : hit.kind,
      municipality: under ? { name: hit.name, lat: hit.lat, lon: hit.lon, kind: hit.kind } : null,
    };
  }

  /** Ručně zadané souřadnice se uloží hned: karta „Kde to je?“ zmizí a ukáže se potvrzení.
   *  Ukládá se jen poloha, ostatní údaje můžou být rozepsané. */
  const saveCoords = () => inTurn(storeCoords);

  async function storeCoords() {
    if (!place || (coordsText.trim() !== "" && !coords)) return;
    const { id, data } = place;
    if (coordsText.trim() === formatCoords(data.lat, data.lon)) return;
    const base = baseOf(place);
    const next = { ...$state.snapshot(data), lat: coords?.lat ?? null, lon: coords?.lon ?? null };
    if (!(await run("place_update", { id, data: next }, tx().saved))) return;
    await afterUpdate(id, data);
    if (current !== id) return;
    const now = byId.get(id)?.data;
    if (now?.lat == null || now.lon === null) {
      lastDone = "";
      typed = null;
      return;
    }
    coordsText = formatCoords(now.lat, now.lon);
    lastDone = tx().located(now.name, coordsText);
    typed = { id, lat: now.lat, lon: now.lon, base };
  }

  /** Po opuštění pole se chvíli počká, aby se tlačítko, na které se právě kliká, neposunulo. */
  function coordsLeft() {
    const id = current;
    setTimeout(() => {
      if (current === id) saveCoords();
    }, 250);
  }

  /** Dá ručně zadanou polohu i ostatním místům téže obce. */
  async function useTyped() {
    if (!typed || !place || !typedSame.length) return;
    const { lat, lon } = typed;
    const name = place.data.name;
    const items = typedSame.map((p) => ({
      place: p.id, lat, lon, kind: houseNumber(p) !== null ? "address" : "", municipality: null,
    }));
    if (await run("place_set_coords", { items }, tx().coordsAdded)) {
      lastDone = tx().located(tx().withOthers(name, items.length), formatCoords(lat, lon));
      typed = null;
    }
  }

  /** Potvrzení v kartě: uloží se hned (jde vrátit tlačítkem Zpět). */
  async function confirm(exact?: AddressHit) {
    if (current === null || !place) return;
    const hit = cardHits[choice];
    if (!hit && !exact) return;
    const id = current;
    const name = place.data.name;
    // přesná adresa patří jen vybranému domu, obec i ostatním místům téže obce
    const others = exact ? [] : alsoFill;
    const items = [
      hit
        ? item(id, house !== null, hit, nest, exact)
        : { place: id, lat: exact!.lat, lon: exact!.lon, kind: "address", municipality: null },
      ...others.map((p) => item(p.id, houseNumber(p) !== null, hit!, nest)),
    ];
    if (!(await flush())) return;
    if (await run("place_set_coords", { items }, tx().coordsAdded)) {
      typed = null;
      renamed = new Map([...renamed].filter(([x]) => x !== id));
      lastDone = tx().done(tx().withOthers(name, others.length), exact ? exact.label : `${hit!.name} (${hitArea(hit!)})`);
      select(id);
    }
  }

  async function findAddress() {
    if (!place) return;
    addressBusy = true;
    error = "";
    try {
      addresses = await invoke<AddressHit[]>("place_lookup_address", { query: place.data.name });
      addressChoice = 0;
    } catch (e) {
      error = errorText(e);
    } finally {
      addressBusy = false;
    }
  }

  function dismiss() {
    if (current === null) return;
    dismissed = new Set([...dismissed, current]);
  }

  async function openProposals() {
    if (!proposals && !(await flush())) return;
    error = "";
    try {
      proposals = await invoke<CoordinateProposal[]>("place_coord_proposals", { place: null });
      accepted = new Set(proposals.filter((p) => !p.ambiguous).map((p) => p.place));
      picked = new Map();
    } catch (e) {
      error = errorText(e);
    }
  }

  function toggleProposal(id: number) {
    const s = new Set(accepted);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    accepted = s;
  }

  function toggleGroup(ids: number[], on: boolean) {
    const s = new Set(accepted);
    for (const id of ids) {
      if (on) s.add(id);
      else s.delete(id);
    }
    accepted = s;
  }

  function pick(id: number, index: number) {
    picked = new Map(picked).set(id, index);
    accepted = new Set([...accepted, id]);
  }

  function chosenHit(p: CoordinateProposal) {
    return p.ambiguous ? (p.options[picked.get(p.place) ?? 0] ?? p.hit) : p.hit;
  }

  const sure = $derived((proposals ?? []).filter((p) => !p.ambiguous));
  const unsure = $derived((proposals ?? []).filter((p) => p.ambiguous));
  const notFound = $derived(
    proposals ? places.filter((p) => p.data.lat === null && !proposals!.some((x) => x.place === p.id)) : [],
  );

  async function applyProposals() {
    const items = (proposals ?? [])
      .filter((p) => accepted.has(p.place))
      .map((p) => item(p.place, p.house !== null, chosenHit(p), nestAll));
    if (items.length && (await run("place_set_coords", { items }, tx().coordsAdded))) {
      await openProposals();
      select(current);
    }
  }

  function openMapy() {
    if (!place) return;
    const c = parseCoords(coordsText);
    const [lat, lon] = c ? [c.lat, c.lon] : [null, null];
    openUrl(mapyUrl({ name: form.name.trim() || place.data.name, lat, lon, parents: place.parents })).catch(
      (e) => (error = String(e)),
    );
  }

  async function goTo(id: number) {
    if (!(await flush())) return;
    onclose();
    app.go(id);
  }
</script>

{#snippet placeItem(p: PlaceInfo, key: string, inner: boolean)}
  <li class:inner use:virt.measure={key}>
    <button
      class:active={p.id === current}
      class:variant={onlyVariants && variants.some((g) => g[0] === p.id)}
      role="option"
      aria-selected={p.id === current}
      onclick={() => choose(p.id)}
    >
      <span
        class="dot"
        class:has={p.data.lat !== null}
        class:wait={p.data.lat === null && suggestionOf.has(p.id)}
        title={p.data.lat !== null ? tx().hasCoords : suggestionOf.has(p.id) ? tx().waiting : tx().notFound}
      ></span>
      <span class="name">{p.data.name}</span>
      <span class="n" title={tx().usesTitle}>{p.events}×</span>
    </button>
  </li>
{/snippet}

<Modal title={tx().title} onclose={close} wide>
  <div class="layout">
    <section class="list">
      <input type="search" placeholder={tx().filter} bind:value={query} oninput={toTop} aria-label={tx().filter} />
      <label title={tx().onlyVariantsTitle}><input type="checkbox" bind:checked={onlyVariants} onchange={() => (toTop(), onlyVariants && (tab = "merge"))} /> {tx().onlyVariants}</label>
      <label><input type="checkbox" bind:checked={noCoords} onchange={toTop} /> {tx().noCoords}</label>
      <label title={tx().byTownTitle}><input type="checkbox" data-option="by-town" bind:checked={byTown} onchange={() => (toTop(), toggleByTown())} /> {tx().byTown}</label>
      <label title={tx().byCountTitle}><input type="checkbox" data-option="by-count" bind:checked={byCount} onchange={() => (toTop(), localStorage.setItem("placesByCount", byCount ? "1" : "0"))} /> {tx().byCount}</label>
      <ul role="listbox" aria-label={tx().title} bind:this={listEl} use:virt.attach>
        {#if virt.range.top}<li aria-hidden="true" style:height="{virt.range.top}px"></li>{/if}
        {#each virt.visible as row (row.key)}
          {#if "place" in row}
            {@render placeItem(row.place, row.key, row.inner)}
          {:else}
            <li class="town" data-town={row.town} use:virt.measure={row.key}>
              <button class="town-head" aria-expanded={row.expanded} title={tx().expand} onclick={() => toggleTown(row.town)}>
                <span class="caret" aria-hidden="true">{row.expanded ? "▾" : "▸"}</span>
                <span class="name">{row.town} <span class="n">({row.count})</span></span>
                {#if byCount}<span class="n" title={tx().usesTitle}>{row.events}×</span>{/if}
              </button>
              <button class="rename" title={tx().renameTown} aria-label={tx().renameTown} onclick={() => startRename(row.town)}>✎</button>
            </li>
          {/if}
        {/each}
        {#if virt.range.bottom}<li aria-hidden="true" style:height="{virt.range.bottom}px"></li>{/if}
      </ul>
      <div class="count">{tx().count(shown.length)}</div>
      <div class="legend">
        <span><i class="dot has"></i>{tx().legendHas}</span>
        <span><i class="dot wait"></i>{tx().waiting}</span>
        <span><i class="dot"></i>{tx().notFound}</span>
      </div>
      <button class:primary={pending > 0} title={tx().fillCoordsTitle} onclick={openProposals}>{tx().fillCoords(pending)}</button>
      <button onclick={addPlace}>{tx().newPlace}</button>
    </section>

    <section class="detail">
      {#if error && !nameTaken}<p class="error" role="alert">{error}</p>{/if}
      {#if renaming !== null}
        <h3>{tx().renameHeading(renaming)}</h3>
        <div class="merge">
          <input data-field="town-name" aria-label={tx().newTownName} placeholder={tx().newTownName} bind:value={renameTo}
            onkeydown={(e) => e.key === "Enter" && renamePlan?.length && confirmRename()} />
        </div>
        {#if renamePlan}
          {#if renamePlan.length}
            <p class="hint">{tx().renamePreview}</p>
            <ul class="uses rename-plan">
              {#each renamePlan as r (r.place)}
                <li><span>{r.old}</span> → <strong>{r.new}</strong>{#if r.merge} <span class="tag">{tx().willMerge}</span>{/if}</li>
              {/each}
            </ul>
          {:else}
            <p class="hint">{tx().renameNothing}</p>
          {/if}
        {/if}
        <div class="merge">
          <button class="primary" disabled={!renamePlan?.length || renameBusy} onclick={confirmRename}>{tx().renameDo(renamePlan?.length ?? 0)}</button>
          <button onclick={() => ((renaming = null), (renamePlan = null))}>{tx().cancel}</button>
        </div>
      {:else if proposals}
        <button class="link" onclick={() => (proposals = null)}>{tx().back}</button>
        <h3>{tx().proposalsTitle}</h3>
        {#if proposals.length}
          <p class="hint">{tx().proposalsHint}</p>
          <table class="proposals">
            <thead>
              <tr><th></th><th>{tx().colPlace}</th><th>{tx().colTown}</th></tr>
            </thead>
            <tbody>
              {#if sure.length}
                <tr class="group">
                  <td><input type="checkbox" checked={sure.every((p) => accepted.has(p.place))} aria-label={tx().groupSure(sure.length)}
                    onchange={(e) => toggleGroup(sure.map((p) => p.place), e.currentTarget.checked)} /></td>
                  <td colspan="2">{tx().groupSure(sure.length)}</td>
                </tr>
              {/if}
              {#each sure as p (p.place)}
                <tr>
                  <td><input type="checkbox" checked={accepted.has(p.place)} onchange={() => toggleProposal(p.place)} aria-label={p.place_name} /></td>
                  <td>{p.place_name} <span class="n">{p.events}×</span></td>
                  <td>
                    {p.hit.name} <span class="sub">{p.hit.district || p.hit.region}</span>
                    {#if p.house}<span class="tag" title={tx().houseTagTitle}>{tx().houseTag}</span>{/if}
                  </td>
                </tr>
              {/each}
              {#if unsure.length}
                <tr class="group"><td></td><td colspan="2">{tx().groupUnsure(unsure.length)}</td></tr>
              {/if}
              {#each unsure as p (p.place)}
                <tr>
                  <td><input type="checkbox" checked={accepted.has(p.place)} onchange={() => toggleProposal(p.place)} aria-label={p.place_name} /></td>
                  <td>{p.place_name} <span class="n">{p.events}×</span></td>
                  <td>
                    <select aria-label={tx().colTown} value={picked.get(p.place) ?? 0} onchange={(e) => pick(p.place, +e.currentTarget.value)}>
                      {#each p.options as o, i}<option value={i}>{o.name} · {o.district || o.region}</option>{/each}
                    </select>
                    {#if p.house}<span class="tag" title={tx().houseTagTitle}>{tx().houseTag}</span>{/if}
                  </td>
                </tr>
              {/each}
              {#if notFound.length}
                <tr class="group"><td></td><td colspan="2">{tx().groupNotFound(notFound.length)}</td></tr>
                <tr><td></td><td colspan="2" class="sub">{notFound.slice(0, 30).map((p) => p.data.name).join(", ")}{notFound.length > 30 ? " …" : ""}</td></tr>
              {/if}
            </tbody>
          </table>
          <div class="row end">
            <label class="check"><input type="checkbox" bind:checked={nestAll} /> {tx().nestAll}</label>
            <span class="spacer"></span>
            <button class="primary" disabled={accepted.size === 0} onclick={applyProposals}>{tx().applyCoords(accepted.size)}</button>
          </div>
        {:else}
          <p class="hint">{tx().proposalsNone}</p>
        {/if}
        <p class="sub">{tx().source}</p>
      {:else if !place}
        <p class="hint">{tx().nothingSelected}</p>
      {:else}
        <div class="heading">
          <h2 class="title">{place.data.name}</h2>
          <button class="rename" data-action="rename" title={tx().renamePlace} onclick={editName}>✎ {tx().renamePlace}</button>
        </div>
        <div class="sub">{tx().usedCount(place.events, place.persons)}{#if place.parents.length} · {place.parents.join(" › ")}{/if}</div>
        {#if lastDone}
          <p class="done" role="status">✔ {lastDone}</p>
        {/if}

        <div class="tabs" role="tablist" aria-label={tx().title}>
          <button role="tab" aria-selected={tab === "location"} class:active={tab === "location"} onclick={() => openTab("location")}>
            {tx().tabLocation}{#if place.data.lat === null} <span class="dot" class:wait={!!suggestion}></span>{/if}
          </button>
          <button role="tab" aria-selected={tab === "details"} class:active={tab === "details"} onclick={() => openTab("details")}>
            {tx().tabDetails}{#if form.names.length} <span class="n">{form.names.length}</span>{/if}
          </button>
          <button role="tab" aria-selected={tab === "merge"} class:active={tab === "merge"} onclick={() => openTab("merge")}>
            {tx().tabMerge}{#if ownVariants.length} <span class="badge">{ownVariants.length}</span>{/if}
          </button>
          <button role="tab" aria-selected={tab === "uses"} class:active={tab === "uses"} onclick={() => openTab("uses")}>
            {tx().tabUses} <span class="n">{uses.length}</span>
          </button>
        </div>
        {#if tab === "location"}
        {#if typed && typedSame.length}
          <!-- samostatná karta na místě „Kde to je?“, aby nesplynula se zeleným potvrzením -->
          <div class="card" role="group" aria-label={tx().sameTitle} data-card="same-town">
            <h4>{tx().sameTitle}</h4>
            <p class="question">
              {tx().sameAsk(typed.base)}
              <span class="sub">{typedSame.slice(0, 12).map((p) => p.data.name).join(" · ")}{typedSame.length > 12 ? " …" : ""}</span>
            </p>
            <div class="row actions">
              <button class="primary" onclick={useTyped}>{tx().sameTown(typedSame.length, typed.base)}</button>
              <button onclick={() => (typed = null)}>{tx().sameNo}</button>
            </div>
          </div>
        {/if}
        {#if showCard}
          <div class="card" role="group" aria-label={tx().whereTitle}>
            <h4>{tx().whereTitle}</h4>
            {#if searching}
              <div class="row">
                <input type="search" bind:value={searchText} aria-label={tx().searchTown} placeholder={tx().searchTown}
                  onkeydown={(e) => e.key === "Enter" && findCoords()} />
                <button onclick={findCoords}>{tx().find}</button>
              </div>
            {/if}
            {#if cardHits.length === 1 && !searching}
              <p class="question">
                {tx().isIt(cardHits[0].name)}
                <span class="sub">{hitArea(cardHits[0])}{#if house}{" · "}{tx().houseSplit(house)}{/if}</span>
              </p>
            {:else if cardHits.length > 1}
              {#if !searching}<p class="question">{tx().manyTowns(suggestion?.base_name ?? place.data.name)}</p>{/if}
              <div class="options" role="radiogroup">
                {#each cardHits.slice(0, showAll ? cardHits.length : 5) as hit, i}
                  <label>
                    <input type="radio" name="town" checked={choice === i} onchange={() => (choice = i)} />
                    <b>{hit.name}</b> <span class="sub">· {hitArea(hit)}{#if i === 0 && suggestion?.nearest && !searching}{" – "}{tx().nearest}{/if}</span>
                  </label>
                {/each}
                {#if !showAll && cardHits.length > 5}
                  <button class="link" onclick={() => (showAll = true)}>{tx().more(cardHits.length - 5)}</button>
                {/if}
              </div>
            {:else if searching && hits}
              <p class="sub">{tx().noHits}</p>
            {:else if !searching}
              <p class="question">{tx().notInList}</p>
            {/if}
            <div class="row actions">
              {#if cardHits.length}
                <button class="primary" onclick={() => confirm()}>
                  {cardHits.length === 1 && !searching ? tx().yesItIs(cardHits[0].name) : tx().useChosen}
                </button>
              {/if}
              {#if !searching}<button onclick={startSearch}>{cardHits.length ? tx().otherTown : tx().searchTown}</button>{/if}
              <button title={tx().mapy} onclick={openMapy}>mapy.com</button>
              <button class="quiet" onclick={dismiss}>{place.data.lat === null ? tx().leave : tx().keepLocation}</button>
            </div>
            {#if sameTown.length && !addresses?.length}
              <label class="check" data-option="same-town">
                <input type="checkbox" bind:checked={withSame} />
                {tx().sameTown(sameTown.length, baseOf(place))}
                <span class="sub names">{sameTown.slice(0, 12).map((p) => p.data.name).join(" · ")}{sameTown.length > 12 ? " …" : ""}</span>
              </label>
            {/if}
            {#if canNest && cardHits.length}
              <label class="check">
                <input type="checkbox" bind:checked={nest} />
                {alsoFill.length ? tx().nestAll : tx().nest(place.data.name, cardHits[choice]?.name ?? "")}
              </label>
            {/if}
            <div class="online">
              {#if addresses}
                {#if addresses.length}
                  <div class="options" role="radiogroup">
                    {#each addresses as a, i}
                      <label><input type="radio" name="address" checked={addressChoice === i} onchange={() => (addressChoice = i)} /> {a.label}</label>
                    {/each}
                  </div>
                  <span class="sub">{tx().addressToday}</span>
                  <button class="primary" onclick={() => confirm(addresses![addressChoice])}>{tx().useAddress}</button>
                {:else}
                  <span class="sub">{tx().noAddress}</span>
                {/if}
              {:else}
                <button class="link" disabled={addressBusy} onclick={findAddress}>
                  🌐 {house ? tx().findHouse(house) : tx().findAddress}
                </button>
                <span class="sub">{tx().onlineNote(place.data.name)}</span>
              {/if}
            </div>
            <p class="sub">{tx().source}</p>
          </div>
        {/if}

        <div class="grid">
          <label for="place-coords">{tx().coords}</label>
          <div>
            <div class="row">
              <input
                id="place-coords"
                bind:value={coordsText}
                placeholder={tx().coordsPlaceholder}
                title={tx().coordsHint}
                class:bad={coordsBad}
                onchange={coordsLeft}
                onkeydown={(e) => e.key === "Enter" && saveCoords()}
                oninput={(e) => (e as unknown as InputEvent).inputType === "insertFromPaste" && saveCoords()}
              />
              <button title={tx().mapy} onclick={openMapy}>mapy.com</button>
            </div>
            <div class="sub">{coordsBad ? tx().coordsBad : tx().coordsHint}</div>
          </div>
        </div>
        {:else if tab === "details"}
        <div class="grid">
          <label for="place-name">{tx().name}</label>
          <input id="place-name" bind:value={form.name} title={tx().nameHint} class:bad={!!nameTaken} />
          {#if nameTaken}
            <div class="taken" role="alert">
              <span>{tx().nameTakenAsk(nameTaken.data.name)}</span>
              <button class="primary" onclick={mergeIntoTaken}>{tx().mergeWithIt}</button>
              <button onclick={() => place && (form.name = place.data.name)}>{tx().revertName}</button>
            </div>
          {/if}
          <label for="place-kind">{tx().kind}</label>
          <select id="place-kind" bind:value={form.kind}>
            <option value="">—</option>
            {#each PLACE_KINDS as k}<option value={k}>{tx().kinds[k]}</option>{/each}
          </select>
          <label for="place-parent">{tx().parent}</label>
          <div>
            <input id="place-parent" list="place-parents" bind:value={parentName} title={tx().parentHint} />
          </div>
          <label for="place-note">{tx().note}</label>
          <textarea id="place-note" rows="2" bind:value={form.note}></textarea>
        </div>
        <h3>{tx().names}</h3>
        <p class="hint">{tx().namesHint}</p>
        {#if form.names.length}
          <table class="names">
            <thead>
              <tr><th>{tx().altName}</th><th>{tx().lang}</th><th>{tx().fromYear}</th><th>{tx().toYear}</th><th></th></tr>
            </thead>
            <tbody>
              {#each form.names as n, i}
                <tr>
                  <td><input bind:value={n.name} aria-label={tx().altName} /></td>
                  <td><input class="lang" bind:value={n.lang} placeholder={tx().langPlaceholder} aria-label={tx().lang} /></td>
                  <td>
                    <input class="year" inputmode="numeric" value={n.from_year ?? ""} aria-label={tx().fromYear}
                      oninput={(e) => (n.from_year = year(e.currentTarget.value))} />
                  </td>
                  <td>
                    <input class="year" inputmode="numeric" value={n.to_year ?? ""} aria-label={tx().toYear}
                      oninput={(e) => (n.to_year = year(e.currentTarget.value))} />
                  </td>
                  <td><button class="x" title={tx().removeName} onclick={() => form.names.splice(i, 1)}>✕</button></td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
        <button onclick={() => form.names.push({ name: "", lang: "", from_year: null, to_year: null })}>{tx().addName}</button>

        {:else if tab === "merge"}
        {#if !ownVariants.length}
          <p class="hint">{tx().mergeNone}</p>
        {:else}
          <p class="hint">{tx().variantsHint}</p>
          {#each ownVariants as id (id)}
            {@const v = byId.get(id)}
            {#if v}
              <label class="check">
                <input type="checkbox" checked={mergeChecked.has(id)} onchange={() => toggle(id)} />
                {v.data.name} <span class="n">{v.events}×</span>
              </label>
            {/if}
          {/each}
        {/if}
        <div class="merge">
          <input list="place-parents" bind:value={mergeName} placeholder={tx().mergeWithPlaceholder}
            aria-label={tx().mergeWith} title={tx().mergeWith} />
          <button
            disabled={mergeChecked.size + (mergeExtra ? 1 : 0) === 0}
            onclick={merge}
          >{tx().merge(mergeChecked.size + (mergeExtra ? 1 : 0))}</button>
        </div>

        {:else}
        {#if uses.length}
          <ul class="uses">
            {#each uses as u}
              <li>
                <button class="link" onclick={() => goTo(u.person)}>{u.name || "?"}</button>
                <span class="sub">{eventLabel(u.kind)}{u.date ? ` ${u.date}` : ""}{u.place ? ` · ${u.place}` : ""}</span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="hint">{tx().unused}</p>
        {/if}
        {/if}
        <datalist id="place-parents">
          {#each places as p (p.id)}{#if p.id !== current}<option value={p.data.name}></option>{/if}{/each}
        </datalist>

      {/if}
    </section>
  </div>
  {#snippet footer()}
    {#if place}
      <button class="danger" disabled={place.events > 0} title={tx().deleteTitle} onclick={remove}>{tx().deletePlace}</button>
      <span class="spacer"></span>
    {/if}
    <button class="primary" onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  /* okno (max. 90 % výšky) se vejde i na nízkou obrazovku; seznam i detail se posouvají každý zvlášť */
  .layout {
    display: grid; grid-template-columns: 16rem 1fr; grid-template-rows: minmax(0, 1fr); gap: 1rem;
    height: min(36rem, calc(90vh - 10.5rem)); min-height: 10rem;
  }
  /* řádek mřížky nesmí růst s obsahem: posouvá se jen seznam míst, hledání, legenda a tlačítka zůstanou vidět
     (vejde-li se sloupec ani s nejmenším seznamem, posune se celý sloupec, ne okno) */
  .list { display: flex; flex-direction: column; gap: 0.35rem; min-width: 0; min-height: 0; overflow-y: auto; }
  .list > :not(ul) { flex: none; }
  .list label { font-size: 0.85rem; color: var(--muted); }
  ul { list-style: none; margin: 0; padding: 0; }
  .list ul { flex: 1 1 0; overflow-y: auto; min-height: 3rem; border: 1px solid var(--border); border-radius: 0.4rem; }
  .list li button {
    display: flex; width: 100%; gap: 0.4rem; align-items: baseline; text-align: left;
    border: none; border-radius: 0; background: transparent; padding: 0.25rem 0.5rem;
  }
  .list li button.active { background: var(--accent-soft, rgb(0 0 0 / 0.08)); font-weight: 600; }
  .list li button.variant { border-top: 1px solid var(--border); }
  .list li.inner button { padding-left: 1.6rem; }
  .list li.town { display: flex; align-items: baseline; border-top: 1px solid var(--border); }
  .list li.town .town-head { flex: 1; min-width: 0; font-weight: 600; }
  .list li.town .rename { width: auto; flex: none; padding: 0.25rem 0.5rem; color: var(--muted); }
  .list li.town .rename:hover { color: var(--accent); }
  .caret { width: 0.8rem; flex: none; color: var(--muted); }
  .name { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .n, .sub, .count { color: var(--muted); font-size: 0.8rem; }
  .dot { width: 0.55rem; height: 0.55rem; border-radius: 50%; flex: none; border: 1.5px solid var(--muted); box-sizing: border-box; align-self: center; display: inline-block; }
  .dot.has { background: #3a9a4a; border-color: #3a9a4a; }
  .dot.wait { background: #e29a1f; border-color: #e29a1f; }
  .legend { display: flex; flex-wrap: wrap; gap: 0.2rem 0.7rem; font-size: 0.75rem; color: var(--muted); }
  .legend span { display: flex; gap: 0.3rem; align-items: center; }
  .heading { display: flex; align-items: baseline; justify-content: space-between; gap: 0.6rem; }
  .heading .title { min-width: 0; overflow-wrap: anywhere; }
  .heading .rename { flex: none; border: none; background: transparent; padding: 0.1rem 0.3rem; color: var(--muted); font-size: 0.85rem; }
  .heading .rename:hover { color: var(--accent); }
  h2.title { margin: 0; font-size: 1.25rem; }
  .card { border: 2px solid #e29a1f; background: color-mix(in srgb, #e29a1f 9%, var(--bg, #fff)); border-radius: 0.6rem; padding: 0.7rem 0.9rem; margin: 0.8rem 0; display: flex; flex-direction: column; gap: 0.45rem; }
  .card h4 { margin: 0; font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.04em; color: #a86a00; }
  .question { margin: 0; font-size: 1.02rem; display: flex; flex-direction: column; gap: 0.15rem; }
  .options label { display: block; padding: 0.1rem 0; }
  .actions { flex-wrap: wrap; }
  .quiet { margin-left: auto; }
  .online { border-top: 1px dashed color-mix(in srgb, #e29a1f 50%, transparent); padding-top: 0.45rem; display: flex; flex-direction: column; gap: 0.3rem; align-items: flex-start; }
  .done { margin: 0.5rem 0; padding: 0.4rem 0.7rem; border: 1.5px solid #3a9a4a; border-radius: 0.5rem; background: color-mix(in srgb, #3a9a4a 8%, var(--bg, #fff)); }
  .tag { font-size: 0.72rem; background: var(--accent-soft, #e6eef7); border-radius: 0.6rem; padding: 0.05rem 0.45rem; white-space: nowrap; }
  tr.group td { font-weight: 600; background: var(--accent-soft, rgb(0 0 0 / 0.04)); }
  table.proposals th { text-align: left; font-weight: normal; color: var(--muted); font-size: 0.8rem; }
  table.proposals select { max-width: 16rem; }
  table.proposals td:nth-child(2) { width: 40%; }
  .row.end { align-items: center; }
  .detail { min-width: 0; min-height: 0; overflow-y: auto; padding-right: 0.3rem; }
  .grid { display: grid; grid-template-columns: auto 1fr; gap: 0.4rem 0.75rem; align-items: start; }
  .grid > label { padding-top: 0.3rem; color: var(--muted); font-size: 0.9rem; }
  .grid input, .grid select, .grid textarea { width: 100%; box-sizing: border-box; }
  input.bad { border-color: var(--danger); }
  h3 { font-size: 0.95rem; margin: 1rem 0 0.3rem; }
  .hint { margin: 0 0 0.4rem; color: var(--muted); font-size: 0.85rem; }
  table.names { border-collapse: collapse; margin-bottom: 0.4rem; }
  table.names th { text-align: left; font-weight: normal; color: var(--muted); font-size: 0.8rem; }
  table.names td { padding: 0.1rem 0.2rem 0.1rem 0; }
  .lang { width: 3.5rem; }
  .year { width: 4.5rem; }
  .x { border: none; background: transparent; }
  .check { display: block; font-size: 0.9rem; }
  .check .names { display: block; padding-left: 1.5rem; }
  .merge { display: flex; gap: 0.4rem; margin-top: 0.4rem; }
  .merge input { flex: 1; }
  .uses li { display: flex; gap: 0.5rem; align-items: baseline; }
  .link { border: none; background: transparent; padding: 0; color: var(--accent, inherit); text-decoration: underline; text-align: left; }
  .spacer { flex: 1; }
  .danger:not(:disabled) { color: var(--danger); }
  .row { display: flex; gap: 0.4rem; }
  .tabs { display: flex; gap: 0.25rem; margin: 0.7rem 0 0.8rem; border-bottom: 1px solid var(--border); flex-wrap: wrap; }
  .tabs button { border: none; border-bottom: 2px solid transparent; border-radius: 0; background: transparent; padding: 0.3rem 0.6rem; display: flex; gap: 0.35rem; align-items: center; }
  .tabs button.active { border-bottom-color: var(--accent); font-weight: 600; }
  .badge { font-size: 0.72rem; background: #e29a1f; color: #fff; border-radius: 0.6rem; padding: 0 0.4rem; }
  .row input { flex: 1; }
  table.proposals { border-collapse: collapse; margin: 0.4rem 0; width: 100%; }
  table.proposals td { padding: 0.15rem 0.4rem 0.15rem 0; vertical-align: baseline; font-size: 0.9rem; }
  .error { color: var(--danger); }
  .taken { grid-column: 2; display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem; color: var(--danger); font-size: 0.9rem; }
</style>
