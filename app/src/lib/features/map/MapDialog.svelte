<script lang="ts" module>
  import type { MapViewState } from "./MapView.svelte";
  /** Stav mapy při posledním přechodu na osobu (do zavření programu). */
  let memory: {
    who: string;
    kinds: string[];
    showPaths: boolean;
    selected: number | null;
    byYear: boolean;
    year: number;
    span: number;
    view: MapViewState | null;
  } | null = null;
</script>

<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Mapa míst rodokmenu: kde se osoby narodily, žily, uzavřely sňatek a zemřely,
  // čáry stěhování. Výběr osob: celý rodokmen, jen vybraná osoba, její předci či potomci, skupina.
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/Modal.svelte";
  import { eventLabel } from "$lib/labels";
  import type { UiError } from "$lib/types";
  import type { FeatureProps } from "../types";
  import MapView from "./MapView.svelte";
  import PlacesDialog from "../places/PlacesDialog.svelte";
  import { KIND_GROUPS, type MapData, type MapPoint } from "./types";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  type Who = "all" | "self" | "ancestors" | "descendants" | "family" | `group:${number}`;
  const KIND_KEYS = [...Object.keys(KIND_GROUPS), "other"];
  /** Rozsah posuvníku roku: vše do roku, nebo jen okno kolem roku (±let). */
  const SPANS = [0, 10, 25];

  // okno si pamatuje, kde uživatel skončil (po přechodu na osobu se zavře)
  const m = memory;
  let who = $state<Who>((m?.who as Who) ?? "all");
  let groups = $state<{ id: number; name: string }[]>([]);
  let kinds = $state<Set<string>>(new Set(m?.kinds ?? KIND_KEYS));
  let showPaths = $state(m?.showPaths ?? true);
  let online = $state(localStorage.getItem("mapOnline") !== "0");
  let data = $state<MapData | null>(null);
  let selected = $state<number | null>(m?.selected ?? null);
  let person = $state<number | null>(null);
  let error = $state("");
  /** Otevřená Správa míst nad mapou (případně rovnou s daným místem). */
  let manage = $state<{ name: string | null } | null>(null);
  let fitKey = $state(0);
  // posuvník roku: jen události do zvoleného roku, přehrávání po letech
  let byYear = $state(m?.byYear ?? false);
  let year = $state(m?.year ?? 0);
  /** 0 = všechno do zvoleného roku, jinak jen události ± tolik let kolem něj. */
  let span = $state(m?.span ?? Number(localStorage.getItem("mapYearSpan") ?? 0));
  $effect(() => localStorage.setItem("mapYearSpan", String(span)));
  let view: MapViewState | null = m?.view ?? null;
  let playing = $state(false);
  let timer: ReturnType<typeof setInterval> | null = null;

  const years = $derived.by(() => {
    const ys = (data?.places ?? []).flatMap((p) => p.events.map((e) => e.year)).filter((y): y is number => y !== null);
    return ys.length ? { min: Math.min(...ys), max: Math.max(...ys) } : null;
  });

  /** Místa s událostmi do zvoleného roku (bez posuvníku všechna). */
  const shownPlaces = $derived.by(() => {
    const all = data?.places ?? [];
    if (!byYear) return all;
    return all
      .map((p) => ({
        ...p,
        events: p.events.filter(
          (e) => e.year !== null && e.year <= year + span && (span === 0 || e.year >= year - span),
        ),
      }))
      .filter((p) => p.events.length > 0);
  });

  invoke<{ id: number; name: string }[]>("list_groups").then((g) => (groups = g)).catch(() => {});

  const points = $derived<MapPoint[]>(
    shownPlaces.map((p) => ({
      id: p.id,
      name: p.name,
      lat: p.lat,
      lon: p.lon,
      count: p.events.length,
      inherited: p.inherited,
    })),
  );
  const paths = $derived.by(() => {
    if (!showPaths) return [];
    let list = data?.paths ?? [];
    if (byYear) {
      // u každé osoby jen místa, kde už do zvoleného roku něco proběhlo
      const reached = new Set(shownPlaces.flatMap((p) => p.events.map((e) => `${e.person}:${p.id}`)));
      list = list
        .map((p) => ({ ...p, places: p.places.filter((id) => reached.has(`${p.person}:${id}`)) }))
        .filter((p) => p.places.length > 1);
    }
    return list.map((p) => ({ ...p, highlight: p.person === person }));
  });
  const place = $derived(shownPlaces.find((p) => p.id === selected) ?? null);

  function setByYear(v: boolean) {
    byYear = v;
    if (v && years && (year < years.min || year > years.max)) year = years.max;
    if (!v) stop();
  }

  function stop() {
    playing = false;
    if (timer) clearInterval(timer);
    timer = null;
  }

  function play() {
    if (!years) return;
    if (playing) return stop();
    byYear = true;
    if (year >= years.max || year < years.min) year = years.min;
    playing = true;
    // celé období zhruba za 15 s, nejvýš o rok za krok
    const stepYears = Math.max(1, Math.round((years.max - years.min) / 150));
    timer = setInterval(() => {
      if (!years || year >= years.max) return stop();
      year = Math.min(years.max, year + stepYears);
    }, 100);
  }

  $effect(() => stop);
  const missingCount = $derived((data?.missing ?? []).reduce((n, m) => n + m[1], 0));

  async function persons(): Promise<number[] | null> {
    if (who === "all") return null;
    if (who.startsWith("group:")) return invoke<number[]>("group_members", { id: Number(who.slice(6)) });
    const me = app.selected;
    if (me === null) return null;
    if (who === "self") return [me];
    const up = who === "descendants" ? [] : await invoke<number[]>("expand_selection", { ids: [me], how: "ancestors" });
    const down = who === "ancestors" ? [] : await invoke<number[]>("expand_selection", { ids: [me], how: "descendants" });
    return [...new Set([me, ...up, ...down])];
  }

  function kindList(): string[] | null {
    if (KIND_KEYS.every((k) => kinds.has(k))) return null;
    const grouped = new Set(Object.values(KIND_GROUPS).flat());
    const out = new Set<string>();
    for (const [k, list] of Object.entries(KIND_GROUPS)) if (kinds.has(k)) list.forEach((x) => out.add(x));
    if (kinds.has("other")) Object.keys(t().labels.events).filter((k) => !grouped.has(k)).forEach((k) => out.add(k));
    return [...out];
  }

  async function load() {
    error = "";
    try {
      data = await invoke<MapData>("map_data", { persons: await persons(), kinds: kindList() });
      if (selected !== null && !data.places.some((p) => p.id === selected)) selected = null;
      fitKey++;
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void who;
    void kinds;
    void app.version;
    load();
  });

  function toggleKind(k: string) {
    const s = new Set(kinds);
    if (s.has(k)) s.delete(k);
    else s.add(k);
    kinds = s;
  }

  function setOnline(v: boolean) {
    online = v;
    localStorage.setItem("mapOnline", v ? "1" : "0");
  }

  function goTo(id: number) {
    memory = { who, kinds: [...kinds], showPaths, selected, byYear, year, span, view };
    onclose();
    app.go(id);
  }
</script>

<Modal title={tx().title} {onclose} full>
  <div class="controls">
    <label>
      {tx().who}
      <select bind:value={who} aria-label={tx().who}>
        <option value="all">{tx().whoAll}</option>
        <option value="self" disabled={app.selected === null}>{tx().whoSelf}</option>
        <option value="ancestors" disabled={app.selected === null}>{tx().whoAncestors}</option>
        <option value="descendants" disabled={app.selected === null}>{tx().whoDescendants}</option>
        <option value="family" disabled={app.selected === null}>{tx().whoFamily}</option>
        {#each groups as g (g.id)}<option value="group:{g.id}">{tx().whoGroup(g.name)}</option>{/each}
      </select>
    </label>
    {#each KIND_KEYS as k}
      <label class="check"><input type="checkbox" checked={kinds.has(k)} onchange={() => toggleKind(k)} /> {tx().kinds[k]}</label>
    {/each}
    <label class="check" title={tx().pathsTitle}><input type="checkbox" bind:checked={showPaths} /> {tx().paths}</label>
    {#if years}
      <span class="years" title={tx().yearTitle}>
        <label class="check"><input type="checkbox" checked={byYear} onchange={(e) => setByYear(e.currentTarget.checked)} /> {tx().year}</label>
        <input
          type="range"
          min={years.min}
          max={years.max}
          bind:value={year}
          oninput={() => (byYear = true)}
          aria-label={tx().yearLabel}
          disabled={!byYear && !playing}
        />
        <strong class="year" data-testid="map-year">{byYear ? year : ""}</strong>
        <select bind:value={span} aria-label={tx().spanLabel} title={tx().spanTitle}>
          {#each SPANS as s (s)}<option value={s}>{s === 0 ? tx().spanAll : tx().spanAround(s)}</option>{/each}
        </select>
        <button onclick={play} title={playing ? tx().stop : tx().play} aria-label={playing ? tx().stop : tx().play}>{playing ? "■" : "▶"}</button>
      </span>
    {/if}
    <label class="check" title={tx().onlineTitle}>
      <input type="checkbox" checked={online} onchange={(e) => setOnline(e.currentTarget.checked)} /> {tx().online}
    </label>
  </div>
  <div class="body">
    <div class="mapbox">
      <MapView {points} {paths} {selected} {online} {fitKey} view={m?.view ?? null} onview={(v) => (view = v)} onselect={(id) => (selected = id)} />
    </div>
    <aside>
      {#if place}
        <h3>{place.name}</h3>
        {#if place.inherited}<p class="hint">{tx().inherited}</p>{/if}
        <ul class="events">
          {#each place.events as e}
            <li>
              <button
                class="link"
                class:active={person === e.person}
                title={tx().showPath}
                onclick={() => (person = person === e.person ? null : e.person)}
              >{e.name || "?"}</button>
              <span class="sub">{eventLabel(e.kind)}{e.year !== null ? ` ${e.year}` : ""}</span>
              <button class="go" title={tx().goTo} onclick={() => goTo(e.person)}>→</button>
            </li>
          {/each}
        </ul>
      {:else if data}
        <p>{tx().summary(shownPlaces.length, byYear ? paths.length : data.paths.length)}</p>
        {#if data.places.length === 0}
          <p class="hint">{tx().empty}<button class="link" onclick={() => (manage = { name: null })}>{tx().placesLink}</button>{tx().emptyAfter}</p>
        {/if}
        {#if data.missing.length}
          <p class="hint">{tx().missing(missingCount)}<button class="link" onclick={() => (manage = { name: null })}>{tx().placesLink}</button>{tx().missingAfter}</p>
          <ul class="missing">
            {#each data.missing.slice(0, 30) as [name, n]}
              <li>
                <button class="link" title={tx().missingItem} onclick={() => (manage = { name })}>{name}</button>
                <span class="sub">{n}×</span>
              </li>
            {/each}
          </ul>
        {/if}
        <p class="hint">{tx().help}</p>
      {/if}
    </aside>
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    {#if online}
      <button class="link osm" onclick={() => openUrl("https://www.openstreetmap.org/copyright")}>{tx().osm}</button>
      <span class="spacer"></span>
    {/if}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

{#if manage}
  <PlacesDialog {app} focusName={manage.name} onlyMissing onclose={() => (manage = null)} />
{/if}

<style>
  .controls { display: flex; flex-wrap: wrap; gap: 0.3rem 0.9rem; align-items: center; margin-bottom: 0.6rem; font-size: 0.9rem; }
  .check { color: var(--muted); }
  .years { display: inline-flex; gap: 0.35rem; align-items: center; }
  .years input[type="range"] { width: 10rem; }
  .year { min-width: 2.6rem; font-variant-numeric: tabular-nums; }
  .body { display: grid; grid-template-columns: 1fr clamp(15rem, 22%, 22rem); grid-template-rows: minmax(0, 1fr); gap: 0.75rem; flex: 1; min-height: 14rem; }
  .mapbox { min-width: 0; min-height: 0; }
  aside { overflow-y: auto; font-size: 0.9rem; }
  h3 { margin: 0 0 0.4rem; font-size: 1rem; }
  ul { list-style: none; margin: 0; padding: 0; }
  .events li { display: flex; gap: 0.35rem; align-items: baseline; padding: 0.1rem 0; }
  .link { border: none; background: transparent; padding: 0; color: var(--accent, inherit); text-decoration: underline; text-align: left; }
  .link.active { font-weight: 600; }
  .hint .link { font-size: inherit; }
  .go { border: none; background: transparent; padding: 0 0.2rem; margin-left: auto; }
  .sub, .hint { color: var(--muted); font-size: 0.8rem; }
  .missing li { font-size: 0.85rem; }
  .spacer { flex: 1; }
  .osm { font-size: 0.8rem; }
  .error { color: var(--danger); }
</style>
