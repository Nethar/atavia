<script lang="ts">
  // Pruh pod záhlavím karty: kudy jsem se ke kartě proklikal (Zpět/Vpřed a posledních pár osob)
  // a vpravo čím je osoba domovské osobě 🏠, s cestou přes rodokmen.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import Icon from "$lib/Icon.svelte";
  import { personClicked } from "$lib/doubleClick";
  import { withKeys } from "$lib/keys";
  import { displayName } from "$lib/labels";
  import type { PersonRef, PersonSummary } from "$lib/types";
  import { personTitle } from "$lib/personTitle";
  import { tx } from "./texts";
  import type { Trail } from "./trail";

  let {
    current,
    people,
    trail,
    home,
    onselect,
    onrelation,
  }: {
    current: PersonRef;
    people: PersonSummary[];
    trail: Trail;
    home: number | null;
    onselect: (id: number) => void;
    /** Otevře Příbuzní a vztahy na vztahu k domovské osobě. */
    onrelation: () => void;
  } = $props();

  interface Step { person: PersonRef; link: string; edge: string }
  interface Relationship { name: string; blood: boolean; path: Step[] }

  /** Kolik předchozích osob cesta ukáže. */
  const SHOWN = 4;
  const byId = $derived(
    new Map<number, PersonRef>(people.map((p) => [p.id, { ...p, name: [p.given, p.surname].filter(Boolean).join(" "), portrait: null }])),
  );
  const crumbs = $derived.by(() => {
    const from = Math.max(0, trail.pos - SHOWN);
    return trail.ids.slice(from, trail.pos + 1).map((id, i) => ({ id, index: from + i, prev: from + i > 0 ? trail.ids[from + i - 1] : null }));
  });

  // čím je osoba té předchozí na cestě („syn“, „manželka“); počítá se jednou a pamatuje
  const rel = new Map<string, string>();
  let relTick = $state(0);
  $effect(() => {
    for (const c of crumbs) {
      if (c.prev === null || c.prev === c.id) continue;
      const key = `${c.prev}>${c.id}`;
      if (rel.has(key)) continue;
      rel.set(key, "");
      invoke<Relationship | null>("relationship", { from: c.prev, to: c.id })
        .then((r) => {
          rel.set(key, r?.name ?? "");
          relTick++;
        })
        .catch(() => {});
    }
  });
  function linkOf(prev: number | null, id: number): string {
    void relTick;
    return prev === null ? "" : (rel.get(`${prev}>${id}`) ?? "");
  }

  // vztah k domovské osobě
  let toHome = $state<Relationship | null>(null);
  $effect(() => {
    const id = current.id;
    const h = home;
    toHome = null;
    if (h === null || h === id) return;
    invoke<Relationship | null>("relationship", { from: h, to: id })
      .then((r) => {
        if (current.id === id && home === h) toHome = r;
      })
      .catch(() => {});
  });
  /** Cesta od domovské osoby; dlouhá se uprostřed zkrátí na „…“. */
  const homePath = $derived.by(() => {
    const steps = toHome?.path ?? [];
    if (steps.length <= 7) return steps.map((s) => s.person);
    return [...steps.slice(0, 3), null, ...steps.slice(-3)].map((s) => s?.person ?? null);
  });
  function given(p: PersonRef): string {
    return p.given || displayName(p);
  }
</script>

<div class="pathbar" data-path-bar>
  <button class="glyph" onclick={trail.back} disabled={trail.pos <= 0} title={withKeys(t().toolbar.backTitle)} aria-label={withKeys(t().toolbar.backTitle)}><Icon name="back" /></button>
  <button class="glyph" onclick={trail.forward} disabled={trail.pos >= trail.ids.length - 1} title={withKeys(t().toolbar.forwardTitle)} aria-label={withKeys(t().toolbar.forwardTitle)}><Icon name="forward" /></button>
  <span class="crumbs" title={tx().pathTitle}>
    <span class="muted">{tx().path}</span>
    {#if trail.pos - SHOWN > 0}<span class="muted">… ›</span>{/if}
    {#each crumbs as c, i (c.index)}
      {@const p = c.id === current.id ? current : byId.get(c.id)}
      {#if p}
        {#if i > 0}<span class="muted">›</span>{/if}
        {#if c.index === trail.pos}
          <strong data-crumb={c.id} title={personTitle(p)}>{displayName(p)}</strong>
        {:else}
          <button class="link" data-crumb={c.id} title={personTitle(p, t().dialogs.goToCard)} onclick={(e) => (personClicked(e), trail.jump(c.index))}>{displayName(p)}</button>
        {/if}
        {#if linkOf(c.prev, c.id)}<span class="muted small">({linkOf(c.prev, c.id)})</span>{/if}
      {/if}
    {/each}
  </span>
  {#if home !== null}
    <span class="home" data-home-rel>
      {#if home === current.id}
        <span class="muted">{tx().homeIs}</span>
      {:else if toHome}
        <span class="muted">🏠 {tx().homeRel}</span> <button class="link rel" data-home-relation onclick={onrelation} title={tx().homeRelTitle}>{toHome.name}</button>
        <span class="muted">·</span>
        {#each homePath as p, i}
          {#if i > 0}<span class="muted">›</span>{/if}
          {#if p === null}<span class="muted">…</span>
          {:else if p.id === current.id}<span title={personTitle(p)}>{given(p)}</span>
          {:else}<button class="link" onclick={(e) => (personClicked(e), onselect(p.id))} title={personTitle(p, t().dialogs.goToCard)}>{given(p)}</button>{/if}
        {/each}
      {/if}
    </span>
  {/if}
</div>

<style>
  .pathbar {
    display: flex; flex-wrap: wrap; align-items: center; gap: 0.35rem 0.75rem; font-size: 0.85rem;
    padding: 0.35rem 0.6rem; border: var(--line) solid var(--border); border-radius: 0.6rem; background: var(--panel-2);
  }
  .glyph { padding: 0.1rem 0.4rem; line-height: 1; }
  .crumbs, .home { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0.35rem; min-width: 0; }
  .home { margin-left: auto; }
  .link {
    border: none; background: transparent; color: var(--accent); padding: 0; font: inherit; cursor: pointer;
    text-decoration: var(--link-decoration);
  }
  .rel { font-weight: 600; text-align: left; }
  .link:hover { background: transparent; text-decoration: underline; }
  .muted { color: var(--muted); }
  .small { font-size: 0.8rem; }
</style>
