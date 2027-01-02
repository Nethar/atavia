<script lang="ts">
  import { tx, type Role } from "./texts";
  // Co se výběrem ztratí: na kolik částí se rozpadne a komu bude chybět rodič, partner nebo
  // dítě (příkaz `selection_cutoff`). Chybějící osoby jde odsud rovnou přidat.
  import { invoke } from "@tauri-apps/api/core";
  import { bySex, lifespan } from "$lib/labels";
  import { t } from "$lib/i18n";
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import type { PersonSummary } from "$lib/types";
  import { VirtualRows } from "$lib/virtualRows.svelte";
  import { errorText } from "$lib/util";

  interface Missing {
    id: number;
    parent_of: number[];
    partner_of: number[];
    child_of: number[];
  }
  interface Cutoff {
    missing: Missing[];
    parts: { person: number; people: number }[];
    part_count: number;
    parts_in_tree: number;
    join: number[];
  }
  type Filter = "all" | "parents" | "partners" | "children";

  let {
    people,
    selected = $bindable(),
    onerror,
  }: { people: PersonSummary[]; selected: Set<number>; onerror: (m: string) => void } = $props();

  let cutoff = $state.raw<Cutoff | null>(null);
  let wanted = $state<Filter>("all");
  /** Poslední přidání, které jde vzít zpět. */
  let added = $state.raw<number[]>([]);

  // Počítá se znovu po každé změně výběru; do té doby zůstává vidět předchozí stav, aby panel
  // neblikal. Běží nejvýš jeden výpočet, změny během něj se spojí do dalšího.
  let running = false;
  let waiting: number[] | null = null;
  async function refresh(ids: number[]) {
    waiting = ids;
    if (running) return;
    running = true;
    while (waiting) {
      const now: number[] = waiting;
      waiting = null;
      try {
        const result = now.length ? await invoke<Cutoff>("selection_cutoff", { ids: now }) : null;
        if (!waiting) cutoff = result;
      } catch (e) {
        onerror(errorText(e));
      }
    }
    running = false;
  }
  $effect(() => void refresh([...selected]));

  const byId = $derived(new Map(people.map((p) => [p.id, p])));
  const name = (id: number, surnameFirst = false) => {
    const p = byId.get(id);
    const parts = p ? [p.given, shownSurname(p)] : [];
    return (surnameFirst ? parts.reverse() : parts).filter(Boolean).join(" ") || t().common.noName;
  };

  const LISTS = { parents: "parent_of", partners: "partner_of", children: "child_of" } as const;
  const inFilter = (m: Missing, f: Filter) => f === "all" || m[LISTS[f]].length > 0;
  const counts = $derived(
    (["all", "parents", "partners", "children"] as const).map((f) => ({
      f,
      n: cutoff?.missing.filter((m) => inFilter(m, f)).length ?? 0,
    })),
  );
  // zúžení, ve kterém po přidání nikdo nezbyl, se samo zruší
  const filter = $derived(counts.find((c) => c.f === wanted)?.n ? wanted : "all");
  // výška řádku závisí na počtu vypsaných vztahů, proto je v klíči
  const rows = $derived(
    (cutoff?.missing ?? [])
      .filter((m) => inFilter(m, filter))
      .map((m) => ({ m, key: `p${m.id}:${Object.values(LISTS).map((l) => m[l].length).join(":")}` })),
  );
  const virt = new VirtualRows(() => rows, () => false);
  let listEl = $state<HTMLElement | null>(null);
  $effect(() => {
    void filter;
    listEl?.scrollTo({ top: 0 });
    virt.scrollTop = 0;
  });

  /** Komu osoba bude chybět, po jednom řádku na vztah. */
  function losses(m: Missing): string[] {
    const sex = byId.get(m.id)?.sex ?? "Unknown";
    const line = (role: Role, ids: number[]) => {
      if (!ids.length) return [];
      const names = ids.slice(0, 3).map((id) => name(id)).join(", ");
      return [tx().loses(role, ids.length > 3 ? `${names} ${tx().andMore(ids.length - 3)}` : names, ids.length)];
    };
    return [
      ...line(bySex(sex, "father", "mother", "parent") as Role, m.parent_of),
      ...line(bySex(sex, "husband", "wife", "partner") as Role, m.partner_of),
      ...line(bySex(sex, "son", "daughter", "child") as Role, m.child_of),
    ];
  }

  function add(ids: number[]) {
    added = ids.filter((id) => !selected.has(id));
    selected = new Set([...selected, ...ids]);
  }
  function takeBack() {
    const back = new Set(added);
    selected = new Set([...selected].filter((id) => !back.has(id)));
    added = [];
  }
  const canTakeBack = $derived(added.length > 0 && added.every((id) => selected.has(id)));
</script>

<section class="cutoff" aria-label={tx().whoMissing}>
  <div class="inner">
    {#if !selected.size || !cutoff}
      {#if !selected.size}<p class="muted">{tx().pickFirst}</p>{/if}
    {:else}
      {@const c = cutoff}
      {#if c.part_count > 1}
        {@const cut = c.part_count > c.parts_in_tree}
        <div class="state" class:warn={cut}>
          <strong>{cut ? tx().falls(c.part_count) : tx().apart(c.part_count)}</strong>
          <ul>
            {#each c.parts as part (part.person)}
              <li>{tx().part(name(part.person), part.people - 1)}</li>
            {/each}
            {#if c.part_count > c.parts.length}<li>{tx().moreParts(c.part_count - c.parts.length)}</li>{/if}
          </ul>
          {#if !cut}<div>{tx().apartWhy}</div>{:else if c.parts_in_tree > 1}<div>{tx().partly}</div>{/if}
          {#if c.join.length}
            <button class="join" onclick={() => add(c.join)}>
              {c.join.length === 1 ? tx().joinOne(name(c.join[0])) : tx().joinMany(c.join.length)}
            </button>
          {/if}
        </div>
      {:else if selected.size > 1}
        <div class="state ok"><strong>✓ {tx().together}</strong></div>
      {/if}

      <h4>{tx().whoMissing}</h4>
      {#if c.missing.length}
        <div class="bar">
          {#each counts.filter((x) => x.n) as { f, n } (f)}
            <button class="chip" class:on={filter === f} aria-pressed={filter === f} onclick={() => (wanted = f)}>{tx().filters[f]} {n}</button>
          {/each}
          <button class="all" onclick={() => add(rows.map((r) => r.m.id))}>{tx().addAll(rows.length)}</button>
        </div>
        <ul class="list" aria-label={tx().whoMissing} bind:this={listEl} use:virt.attach>
          {#if virt.range.top}<li aria-hidden="true" style:height="{virt.range.top}px"></li>{/if}
          {#each virt.visible as { m, key } (key)}
            {@const p = byId.get(m.id)}
            <li class="row" use:virt.measure={key}>
              <span class="sex {p?.sex}"></span>
              <div class="who">
                <strong>{name(m.id, true)}</strong>
                <span class="muted small">{p ? lifespan(p) : ""}</span>
                {#each losses(m) as line, i (i)}<div class="muted small">{line}</div>{/each}
              </div>
              <button aria-label={tx().addPerson(name(m.id))} onclick={() => add([m.id])}>{tx().add}</button>
            </li>
          {/each}
          {#if virt.range.bottom}<li aria-hidden="true" style:height="{virt.range.bottom}px"></li>{/if}
        </ul>
      {:else}
        <p class="muted">{tx().nobodyMissing}</p>
      {/if}
      {#if canTakeBack}
        <p class="muted small undo">
          {added.length === 1 ? tx().added(name(added[0])) : tx().addedMany(added.length)}
          <button class="link" onclick={takeBack}>{tx().takeBack}</button>
        </p>
      {/if}
    {/if}
  </div>
</section>

<style>
  /* výšku určuje výběr osob vlevo, seznam chybějících se do ní vejde a posouvá se sám */
  .cutoff { position: relative; min-width: 0; }
  .inner { position: absolute; inset: 0; display: flex; flex-direction: column; }
  @media (max-width: 52rem) {
    .inner { position: static; }
    .list { max-height: 18rem; }
  }
  .state { flex: none; border: 1px solid var(--border); background: var(--panel-2); border-radius: var(--radius); padding: 0.5rem 0.75rem; margin-bottom: 0.7rem; }
  .state ul { margin: 0.2rem 0 0.3rem; padding-left: 1.2rem; }
  .warn { background: var(--warn-bg); color: var(--warn-ink); border-color: var(--warn-border); }
  .ok { background: var(--ok-bg); color: var(--ok); border-color: transparent; }
  .join { max-width: 100%; margin-top: 0.2rem; color: var(--ink); }
  h4 { margin: 0 0 0.4rem; font-size: 1rem; }
  .bar { flex: none; display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; margin-bottom: 0.5rem; }
  .chip { border-radius: 99px; padding: 0.15rem 0.7rem; font-size: 0.9rem; }
  .chip.on { border-color: var(--accent); color: var(--accent); }
  .all { margin-left: auto; }
  .list { list-style: none; margin: 0; padding: 0; min-height: 0; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  .row { display: grid; grid-template-columns: 0.6rem minmax(0, 1fr) auto; gap: 0.6rem; align-items: center; padding: 0.45rem 0.6rem; }
  .row + .row { border-top: 1px solid var(--border); }
  .who { overflow-wrap: anywhere; }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); align-self: start; margin-top: 0.4rem; }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .undo { flex: none; margin: 0.5rem 0 0; }
  .link { border: none; background: none; padding: 0; color: var(--accent); }
  p { margin: 0; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
</style>
