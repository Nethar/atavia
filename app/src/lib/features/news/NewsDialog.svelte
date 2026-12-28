<script lang="ts" module>
  import { SvelteSet } from "svelte/reactivity";
  /** Rozbalené boxy zůstanou, i když se okno zavře kvůli kartě osoby. */
  const open = new SvelteSet<number>();
</script>

<script lang="ts">
  // Co přibylo: zjednodušený strom předků, u kterých se za poslední dny něco našlo.
  // Starší stav rodokmenu se bere ze zálohy; do rodokmenu se nic nezapisuje.
  import { invoke } from "@tauri-apps/api/core";
  import { textWidth } from "$lib/boxStyle";
  import Modal from "$lib/Modal.svelte";
  import PrintDialog from "$lib/PrintDialog.svelte";
  import ZoomCorner from "$lib/tree/ZoomCorner.svelte";
  import { wheelPan } from "$lib/tree/wheel";
  import { save } from "$lib/fileDialog";
  import { t } from "$lib/i18n";
  import { displayName, eventLabel } from "$lib/labels";
  import { errorText, safeFileName } from "$lib/util";
  import { homeOf } from "../home-person/home";
  import type { PersonCard } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { branches, captions, excess, place } from "./layout";
  import { branchCaptions, curiosities } from "./facts";
  import { CAPTION_ROOM, newsImage, pillWidth, screenLegend, screenTree, sizeOf, type Drawing, type Look } from "./svg";
  import { tx } from "./texts";
  import type { NewsOther, NewsReport } from "./types";

  let { app, onclose }: FeatureProps = $props();

  let look = $state<Look>(localStorage.getItem("newsLook") === "evidence" ? "evidence" : "plain");
  $effect(() => localStorage.setItem("newsLook", look));
  // předci domovské osoby, nebo jejího partnera a dětí, nebo osoby vybrané v seznamu
  const home = $derived(homeOf(app.tree));
  let family = $state.raw<number[]>([]);
  $effect(() => {
    void app.version;
    if (home === null) return void (family = []);
    invoke<PersonCard | null>("person_card", { id: home }).then(
      (c) => (family = (c?.unions ?? []).flatMap((u) => [...(u.partner ? [u.partner.id] : []), ...u.children.map((k) => k.id)])),
      () => (family = []),
    );
  });
  const roots = $derived([...new Set([home, ...family, app.selected].filter((x) => x !== null))]);
  let picked = $state<number | null>(null);
  const root = $derived(picked !== null && roots.includes(picked) ? picked : (home ?? app.selected));

  /** Časy záloh od nejstarší; Atavia je drží asi měsíc. */
  let backups = $state.raw<string[] | null>(null);
  /** Jen zálohy, proti kterým se strom liší (`null` = ještě se procházejí). */
  let steps = $state.raw<string[] | null>(null);
  /** Pořadí zálohy na posuvníku a ta, se kterou se opravdu porovnává (změní se až po puštění). */
  let slider = $state(0);
  let chosen = $state("");
  const time = (utc: string) => new Date(utc.replace(" ", "T") + "Z").getTime();
  /** Naposledy zvolené stáří, poprvé tři dny. */
  const savedAge = () => Number(localStorage.getItem("newsAge")) || 3 * 86400e3;
  function nearest(list: string[]) {
    const off = (x: string) => Math.abs(Date.now() - time(x) - savedAge());
    return list.reduce((best, x) => (off(x) < off(best) ? x : best), list[0] ?? "");
  }
  $effect(() => {
    const path = app.tree?.path;
    if (!path) return void (backups = []);
    invoke<{ created: string }[]>("list_backups", { path }).then(
      (l) => {
        backups = l.map((b) => b.created).sort();
        chosen = nearest(backups);
      },
      () => (backups = []),
    );
  });
  let search = 0;
  $effect(() => {
    void app.version;
    if (root === null) return;
    const mine = ++search;
    steps = null;
    invoke<string[]>("tree_news_steps", { person: root }).then(
      (list) => {
        if (mine !== search) return;
        // ze stejných záloh zůstává nejnovější, takže se zobrazený strom nezmění
        const i = list.findIndex((x) => x >= chosen);
        slider = i < 0 ? Math.max(0, list.length - 1) : i;
        if (list.length) chosen = list[slider];
        steps = list;
      },
      () => mine === search && (steps = []),
    );
  });
  const shownStep = $derived(steps?.[slider] ?? chosen);
  function choose() {
    if (!steps || chosen === steps[slider]) return;
    chosen = steps[slider];
    open.clear();
    localStorage.setItem("newsAge", String(Date.now() - time(chosen)));
  }
  function local(utc: string) {
    const d = new Date(utc.replace(" ", "T") + "Z");
    const day = t().dates.numeric(d.getDate(), d.getMonth() + 1, d.getFullYear());
    return { day, time: `${day} ${d.getHours()}:${String(d.getMinutes()).padStart(2, "0")}` };
  }

  const nameOf = (id: number) => {
    const p = app.people.find((x) => x.id === id);
    return p ? [p.given, p.surname].filter(Boolean).join(" ") || t().common.noName : "";
  };

  let report = $state.raw<NewsReport | null>(null);
  let loading = $state(true);
  let error = $state("");
  let request = 0;
  /** Už spočítaná porovnání, platí do další úpravy rodokmenu. */
  let known = new Map<string, NewsReport | null>();
  let knownVersion = -1;
  $effect(() => {
    if (app.version !== knownVersion) known = new Map();
    knownVersion = app.version;
    if (root === null || !backups) return;
    const mine = ++request;
    const key = `${root} ${chosen}`;
    error = "";
    if (!chosen || known.has(key)) {
      report = known.get(key) ?? null;
      loading = false;
      return;
    }
    loading = true;
    const cache = known;
    invoke<NewsReport | null>("tree_news", { person: root, since: chosen })
      .then((r) => {
        cache.set(key, r);
        if (mine === request) report = r;
      })
      .catch((e) => mine === request && (error = errorText(e)))
      .finally(() => mine === request && (loading = false));
  });

  const news = $derived(report?.news ?? null);
  let all = $state(false);
  const inTree = $derived((news?.nodes.length ?? 0) > 1);
  // výběr větví je pro oba vzhledy stejný, měří se podle jednoduchých boxů
  const arrange = (tree: Parameters<typeof place>[0], l: Look) => place(l === "plain" ? withoutWeddings(tree) : tree, sizeOf(l), pillWidth);
  type Tree = Parameters<typeof place>[0];
  const withoutWeddings = (b: Tree): Tree => ({ item: b.item, up: b.up.map(withoutWeddings) });
  const drawing = $derived.by((): Drawing | null => {
    const tree = news && inTree ? branches(news, (b) => excess(arrange(b, "plain")), all, open) : null;
    if (!tree || !news) return null;
    const layout = arrange(tree, look);
    return { layout, look, captions: captions(layout, branchCaptions(news), (x) => textWidth(x, true)) };
  });
  const layout = $derived(drawing?.layout ?? null);
  const legend = $derived(drawing && screenLegend(drawing));
  /** Kolik nových předků strom ukazuje, když ne všechny. */
  const partial = $derived.by(() => {
    if (!layout || !news || !layout.boxes.some((b) => b.item.hidden.fresh)) return "";
    const fresh = layout.boxes.filter((b) => b.item.node.status !== "known").length;
    return tx().partial(fresh, news.nodes.filter((n) => n.status !== "known").length);
  });
  /** Je co ukázat nebo zase schovat? */
  const hiding = $derived(all || open.size > 0 || !!layout?.boxes.some((b) => b.item.hidden.fresh || b.item.hidden.gained));
  const facts = $derived(news ? curiosities(news) : []);
  const summary = $derived(news ? tx().summary(news.summary) : "");
  const since = $derived(report ? local(report.since) : { day: "", time: "" });

  // ---- další lidé ----
  let listOpen = $state(false);
  const FIRST = 100;
  let wholeList = $state(false);
  const groups = $derived.by(() => {
    const others = news?.others ?? [];
    const cut = (l: NewsOther[]) => ({ total: l.length, rows: wholeList ? l : l.slice(0, FIRST) });
    return { people: cut(others.filter((o) => o.new)), facts: cut(others.filter((o) => !o.new)) };
  });
  const gainsOf = (o: NewsOther) =>
    (["birth", "marriage", "death"] as const).flatMap((k) => (o[k] ? [`${eventLabel(k).toLowerCase()}: ${tx().gains[o[k]]}`] : [])).join(", ");
  const showList = $derived(!!news?.others.length && (listOpen || !inTree));

  function go(id: number) {
    app.go(id);
    onclose();
  }

  // ---- posun a zoom ----
  let canvas = $state<HTMLElement | null>(null);
  let width = $state(0);
  let height = $state(0);
  let view = $state({ x: 0, y: 0, scale: 1 });
  function fit() {
    if (!layout || !width) return;
    const scale = Math.min(1, (width - 40) / layout.width, (height - 30) / (layout.height + CAPTION_ROOM));
    view = { scale, x: (width - layout.width * scale) / 2, y: (height - (layout.height - CAPTION_ROOM) * scale) / 2 };
  }
  $effect(() => {
    void [layout, width, height];
    fit();
  });
  function zoom(factor: number, x = width / 2, y = height / 2) {
    const scale = Math.min(3, Math.max(0.05, view.scale * factor));
    const f = scale / view.scale;
    view = { scale, x: x - (x - view.x) * f, y: y - (y - view.y) * f };
  }
  function onwheel(e: WheelEvent) {
    e.preventDefault();
    const r = canvas!.getBoundingClientRect();
    if (e.ctrlKey || e.metaKey) return zoom(Math.exp(-e.deltaY * 0.01), e.clientX - r.left, e.clientY - r.top);
    const { dx, dy } = wheelPan(e);
    view = { ...view, x: view.x - dx, y: view.y - dy };
  }
  let drag: { x: number; y: number; from: typeof view; moved: boolean } | null = null;
  function onpointerdown(e: PointerEvent) {
    if (e.button === 0) drag = { x: e.clientX, y: e.clientY, from: view, moved: false };
  }
  function onpointermove(e: PointerEvent) {
    if (!drag) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    if (!drag.moved) (e.currentTarget as Element).setPointerCapture(e.pointerId);
    drag.moved = true;
    view = { ...view, x: drag.from.x + dx, y: drag.from.y + dy };
  }
  // klik přijde až po puštění tlačítka
  const onpointerup = () => void setTimeout(() => (drag = null));
  function onclick(e: MouseEvent) {
    if (drag?.moved) return;
    const box = (e.target as Element).closest<SVGElement>("[data-person], [data-unfold]");
    if (box?.dataset.unfold) open.add(Number(box.dataset.unfold));
    else if (box?.dataset.person) go(Number(box.dataset.person));
  }

  // ---- obrázek a tisk ----
  const docTitle = $derived(tx().docTitle(since.day));
  const image = $derived(drawing && newsImage(drawing, summary, [...(partial ? [partial] : []), ...facts]));
  let printing = $state(false);
  let saving = $state(false);
  async function saveImage() {
    const title = docTitle;
    const path = await save({ defaultPath: `${safeFileName(title, tx().title)}.png`, filters: [{ name: t().tree.pngFilter, extensions: ["png"] }] });
    if (!path || !image) return;
    saving = true;
    error = "";
    try {
      const options = { paper: "A4", orientation: "auto", layout: "fit", margin_mm: 10, title };
      // dvojnásobné rozlišení, aby písmo zůstalo ostré i po zvětšení
      await invoke("export_svg", { svg: image.svg({ title }), format: "png", options, pngScale: 2, pngDpi: 192, path });
      app.notify(tx().saved);
    } catch (e) {
      error = errorText(e);
    } finally {
      saving = false;
    }
  }
</script>

{#snippet people(title: string, group: { total: number; rows: NewsOther[] })}
  {#if group.total}
    <h3>{title}</h3>
    <ul>
      {#each group.rows as o (o.person.id)}
        <li><button class="link" onclick={() => go(o.person.id)}>{displayName(o.person)}</button>{#if gainsOf(o)}<small>{gainsOf(o)}</small>{/if}</li>
      {/each}
    </ul>
    {#if group.rows.length < group.total}<button onclick={() => (wholeList = true)}>{tx().showAll(group.total)}</button>{/if}
  {/if}
{/snippet}

<Modal title={tx().title} {onclose} huge>
  <div class="news">
  <div class="top">
    {#if backups && backups.length > 1}
      <!-- stejně široké i při hledání a s jednou zálohou, aby se lišta nehýbala -->
      <label class="since" title={tx().sinceTitle}>{tx().period}
        <input type="range" min="0" max={Math.max(1, (steps?.length ?? 0) - 1)} step="1" bind:value={slider} disabled={!steps || steps.length < 2} onchange={choose} aria-valuetext={local(shownStep).time} />
        <span class="when">{#if steps}<strong>{local(shownStep).time}</strong> <span class="muted">{tx().ago(Math.max(0, Math.round((Date.now() - time(shownStep)) / 3600e3)))}</span>{:else}<span class="muted">{tx().searching}</span>{/if}</span>
      </label>
    {/if}
    {#if roots.length > 1}
      <label>{tx().ancestorsOf}
        <select value={root} onchange={(e) => { picked = Number(e.currentTarget.value); open.clear(); }}>
          {#each roots as id (id)}<option value={id}>{nameOf(id)}</option>{/each}
        </select>
      </label>
    {/if}
    <div class="periods" role="group" aria-label={tx().look}>
      {#each ["plain", "evidence"] as const as l (l)}<button class:active={look === l} aria-pressed={look === l} onclick={() => (look = l)}>{tx().looks[l]}</button>{/each}
    </div>
    <label class="check" class:off={!hiding} title={tx().allTitle}>
      <input type="checkbox" checked={all} disabled={!hiding} onchange={(e) => { all = e.currentTarget.checked; open.clear(); }} /> {tx().all}
    </label>
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  {#if root === null}
    <p class="muted">{tx().noPerson}</p>
  {:else if loading && !report}
    <p class="muted">{tx().loading}</p>
  {:else if !report}
    {#if !error}<p class="muted">{tx().noBackup}</p>{/if}
  {:else if news}
    <p class="summary">
      <strong data-news-summary>{summary || tx().nothing}</strong>
      {#if news.others.length && inTree}<button class:active={listOpen} aria-pressed={listOpen} title={tx().othersTitle} onclick={() => (listOpen = !listOpen)}>{tx().others(news.others.length)}</button>{/if}
      {#if backups?.length === 1}<span class="muted">{tx().since(since.time)}</span>{/if}
    </p>
    {#if summary}
      <div class="main" class:stale={loading}>
        <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
        <div class="canvas" bind:this={canvas} bind:clientWidth={width} bind:clientHeight={height} {onwheel} {onpointerdown} {onpointermove} {onpointerup} onpointercancel={onpointerup} {onclick}>
          {#if layout}
            <svg><g transform="translate({view.x} {view.y}) scale({view.scale})">{@html screenTree(drawing!)}</g></svg>
          {:else}
            <p class="muted">{tx().nothingInTree}{#if roots.length > 1}{" "}{tx().otherPerson}{/if}</p>
          {/if}
        </div>
        {#if layout}<ZoomCorner scale={view.scale} onzoom={zoom} onreset={() => zoom(1 / view.scale)} onfit={fit} help={tx().help} />{/if}
        {#if showList}
          <aside aria-label={tx().othersTitle}>
            {@render people(tx().newPeople(groups.people.total), groups.people)}
            {@render people(tx().newFacts(groups.facts.total), groups.facts)}
          </aside>
        {/if}
      </div>
      {#if legend}<svg class="legend" viewBox="0 0 {legend.width} {legend.height}" style:width="{legend.width}px">{@html legend.svg}</svg>{/if}
      {#if partial || facts.length}
        <ul class="facts">
          {#if partial}<li>{partial} {tx().partialHint}</li>{/if}
          {#each facts as f, i (i)}<li>{f}</li>{/each}
        </ul>
      {/if}
    {/if}
  {/if}
  </div>
  {#snippet footer()}
    <button onclick={saveImage} disabled={!image || saving}>{tx().saveImage}</button>
    <button onclick={() => (printing = true)} disabled={!image}>{t().tree.printExport}</button>
  {/snippet}
</Modal>
{#if printing && image}<PrintDialog source={image} defaultTitle={docTitle} onclose={() => (printing = false)} />{/if}

<style>
  /* okno má stálou výšku a strom zabere, co zbude po textech */
  .news { display: flex; flex-direction: column; height: calc(90vh - 10rem); }
  .news > * { flex: none; }
  .top { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem 1.2rem; }
  .periods { display: inline-flex; }
  .periods button { border-radius: 0; margin-left: calc(-1 * var(--line)); }
  .periods button:first-child { border-radius: var(--radius) 0 0 var(--radius); margin-left: 0; }
  .periods button:last-child { border-radius: 0 var(--radius) var(--radius) 0; }
  button.active { background: var(--selected); border-color: var(--accent); position: relative; }
  label { display: inline-flex; align-items: center; gap: 0.4rem; font-size: 0.9rem; }
  .summary { display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem 0.8rem; margin: 0.6rem 0; }
  .muted { color: var(--muted); font-size: 0.9rem; }
  .error { color: var(--danger); }
  .main { position: relative; display: flex; flex: 1; min-height: 14rem; border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; }
  .main.stale { opacity: 0.6; }
  .canvas { flex: 1; min-width: 0; position: relative; overflow: hidden; background: var(--canvas); touch-action: none; user-select: none; -webkit-user-select: none; cursor: grab; }
  .canvas > svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  .canvas > p { margin: 1rem; }
  .canvas :global(.box) { cursor: pointer; }
  .canvas :global(.box:hover > rect:first-child) { filter: brightness(0.95); }
  .legend { display: block; max-width: 100%; margin-top: 0.6rem; }
  .facts { columns: 26rem; column-gap: 2rem; margin-top: 0.4rem; color: var(--muted); font-size: 0.9rem; }
  .since input { width: 10rem; accent-color: var(--accent); }
  .when { width: 14.2rem; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .top select { max-width: 10rem; }
  .check.off { opacity: 0.5; }
  aside { width: 17rem; overflow-y: auto; padding: 0.2rem 0.9rem 4rem; border-left: 1px solid var(--border); background: var(--panel); }
  h3 { margin: 0.8rem 0 0.3rem; font-size: 0.95rem; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { padding: 0.15rem 0; }
  li small { display: block; color: var(--muted); }
  .link { border: none; background: none; padding: 0; color: var(--accent); text-align: left; }
</style>
