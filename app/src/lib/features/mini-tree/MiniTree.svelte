<script lang="ts">
  // Mini strom v záhlaví karty: rodiče (a tlačítko se sourozenci) nahoře, osoba s partnery uprostřed, děti dole.
  // Každé jméno je odkaz na kartu té osoby, aby bylo pořád vidět, kde v rodině jsem.
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import { personClicked } from "$lib/doubleClick";
  import { displayName, signYear } from "$lib/labels";
  import { shownYear } from "$lib/util";
  import { openPersonMenu } from "$lib/personMenu.svelte";
  import type { PersonCard, PersonRef } from "$lib/types";
  import { cardYears } from "$lib/features/card-edit/prefs.svelte";
  import { t } from "$lib/i18n";
  import { isDirectAncestor } from "$lib/features/marks/marks.svelte";
  import { tx as marksTx } from "$lib/features/marks/texts";
  import { personTitle, fullPersonName } from "$lib/personTitle";
  import { tx } from "./texts";

  let { card, onselect }: { card: PersonCard; onselect: (id: number) => void } = $props();

  /** Kolik dětí a partnerů se ukáže, zbytek je pod „+N“. */
  const MAX_CHILDREN = 6;
  const MAX_PARTNERS = 2;

  const family = $derived(card.parents[0] ?? null);
  const siblings = $derived(family?.siblings.filter((s) => s.id !== card.person.id) ?? []);
  /** Každá osoba jen jednou: dvojice může mít víc svazků (rozvod a nová svatba) a dítě být v obou. */
  function once(people: PersonRef[]): PersonRef[] {
    const seen = new Set<number>();
    return people.filter((p) => !seen.has(p.id) && !!seen.add(p.id));
  }
  const partners = $derived(once(card.unions.map((u) => u.partner).filter((p): p is PersonRef => !!p)));
  const children = $derived(once(card.unions.flatMap((u) => u.children)));

  /** Rok narození (*1860), bez data narození rok úmrtí (†1920). */
  function year(p: PersonRef): string {
    if (!cardYears()) return "";
    const b = shownYear(p.birth);
    if (b) return signYear("*", b);
    const d = shownYear(p.death);
    return d ? signYear("†", d) : "";
  }
  /** U dětí stačí křestní jméno (celé jméno ukáže bublina). */
  function childName(c: PersonRef): string {
    return c.given || displayName(c);
  }

  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  function listMenu(e: MouseEvent, people: PersonRef[]) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = {
      x: r.left,
      y: r.bottom + 4,
      items: people.map((p) => ({ label: [fullPersonName(p), year(p)].filter(Boolean).join(" "), action: () => onselect(p.id) })),
    };
  }

  // spojnice se kreslí podle skutečné polohy jmen (jména mají různou délku)
  let box = $state<HTMLElement | null>(null);
  let lines = $state("");
  let size = $state({ w: 0, h: 0 });
  function draw() {
    if (!box) return;
    const R = box.getBoundingClientRect();
    const rect = (el: Element) => {
      const b = el.getBoundingClientRect();
      return { l: b.left - R.left, r: b.right - R.left, t: b.top - R.top, b: b.bottom - R.top, cx: (b.left + b.right) / 2 - R.left };
    };
    const P = [...box.querySelectorAll("[data-mini=parent]")].map(rect);
    const K = [...box.querySelectorAll("[data-mini=child]")].map(rect);
    const meEl = box.querySelector("[data-mini=me]");
    if (!meEl) return;
    const M = rect(meEl);
    let d = "";
    if (P.length) {
      const y = P[0].b + 6;
      const xs = [...P.map((p) => p.cx), M.cx];
      for (const p of P) d += `M${p.cx} ${p.b}V${y}`;
      d += `M${Math.min(...xs)} ${y}H${Math.max(...xs)}M${M.cx} ${y}V${M.t}`;
    }
    if (K.length) {
      const y = K[0].t - 6;
      const xs = [...K.map((k) => k.cx), M.cx];
      d += `M${M.cx} ${M.b}V${y}M${Math.min(...xs)} ${y}H${Math.max(...xs)}`;
      for (const k of K) d += `M${k.cx} ${y}V${k.t}`;
    }
    lines = d;
    size = { w: R.width, h: R.height };
  }
  $effect(() => {
    void card;
    void cardYears();
    if (!box) return;
    // kreslí se až v dalším snímku, aby změna spojnic nespustila znovu ResizeObserver v témže kroku
    let frame = 0;
    const later = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(draw);
    };
    const ro = new ResizeObserver(later);
    ro.observe(box);
    later();
    return () => {
      ro.disconnect();
      cancelAnimationFrame(frame);
    };
  });
</script>

{#snippet chip(p: PersonRef, kind: string, label: string)}
  <button
    class="mt-chip {p.sex}"
    data-mini={kind}
    data-person={p.id}
    onclick={(e) => {
      // druhý klik dvojkliku už patří nové kartě, nesmí na ní otevřít dalšího příbuzného
      personClicked(e);
      onselect(p.id);
    }}
    oncontextmenu={(e) => openPersonMenu(e, p.id)}
    title={personTitle(p, isDirectAncestor(p.id) && marksTx().ancestorTitle, t().dialogs.goToCard)}
  >{label}{#if year(p)}<span class="yr">{year(p)}</span>{/if}</button>
{/snippet}

<div class="mini" bind:this={box} aria-label={tx().family} data-mini-tree>
  <svg class="lines" width={size.w} height={size.h} aria-hidden="true"><path d={lines} /></svg>
  {#if family?.father || family?.mother || siblings.length}
    <div class="row">
      <!-- sourozenci jsou děti týchž rodičů: tlačítko stojí v řádku rodičů -->
      {#if siblings.length}
        <button class="mt-chip extra" onclick={(e) => listMenu(e, siblings)} data-mini="siblings">{tx().siblings(siblings.length)} ▾</button>
      {/if}
      {#if family?.father}{@render chip(family.father, "parent", displayName(family.father))}{/if}
      {#if family?.mother}{@render chip(family.mother, "parent", displayName(family.mother))}{/if}
    </div>
  {/if}
  <div class="row">
    <span class="mt-chip me {card.person.sex}" data-mini="me" title={personTitle(card.person)}>{displayName(card.person)}{#if year(card.person)}<span class="yr">{year(card.person)}</span>{/if}</span>
    {#each partners.slice(0, MAX_PARTNERS) as p (p.id)}{@render chip(p, "partner", `∞ ${displayName(p)}`)}{/each}
    {#if partners.length > MAX_PARTNERS}
      <button class="mt-chip extra" title={tx().moreTitle} onclick={(e) => listMenu(e, partners.slice(MAX_PARTNERS))}>{tx().more(partners.length - MAX_PARTNERS)}</button>
    {/if}
  </div>
  {#if children.length}
    <div class="row">
      {#each children.slice(0, MAX_CHILDREN) as c (c.id)}{@render chip(c, "child", childName(c))}{/each}
      {#if children.length > MAX_CHILDREN}
        <button class="mt-chip extra" title={tx().moreTitle} onclick={(e) => listMenu(e, children.slice(MAX_CHILDREN))}>{tx().more(children.length - MAX_CHILDREN)}</button>
      {/if}
    </div>
  {/if}
</div>
{#if menu}<ContextMenu {...menu} onclose={() => (menu = null)} />{/if}

<style>
  .mini { position: relative; max-width: 100%; display: flex; flex-direction: column; align-items: center; gap: 0.75rem; min-width: 0; }
  .lines { position: absolute; inset: 0; pointer-events: none; overflow: visible; }
  .lines path { stroke: var(--border-strong); stroke-width: 1.3; fill: none; }
  .row { position: relative; display: flex; flex-wrap: wrap; justify-content: center; gap: 0.3rem; }
  .mt-chip {
    font: inherit; font-size: 0.8rem; line-height: 1.3; padding: 0.15rem 0.4rem; white-space: nowrap;
    border: var(--line) solid var(--border-strong); border-left: 3px solid var(--unknown); border-radius: 0.4rem;
    background: var(--panel-2); color: var(--ink); cursor: pointer; max-width: 16rem; overflow: hidden; text-overflow: ellipsis;
  }
  .mt-chip.Male { border-left-color: var(--male); }
  .mt-chip.Female { border-left-color: var(--female); }
  .mt-chip:hover { background: color-mix(in srgb, var(--accent) 14%, var(--panel-2)); }
  .mt-chip.me {
    cursor: default; font-weight: 600; font-size: 0.85rem;
    background: color-mix(in srgb, var(--accent) 18%, var(--panel)); border-color: var(--accent);
  }
  .mt-chip.extra { color: var(--muted); border-left-color: var(--border-strong); }
  .yr { margin-left: 0.25em; color: var(--muted); font-weight: 400; font-variant-numeric: tabular-nums; }
</style>
