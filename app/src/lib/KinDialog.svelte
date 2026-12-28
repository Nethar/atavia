<script lang="ts">
  import { t } from "$lib/i18n";
  // Příbuzní osoby (bratři, tety, bratranci, švagři…) a vztah k jiné osobě
  // s pojmenováním a cestou přes rodokmen.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import PersonChip from "./PersonChip.svelte";
  import PersonPicker from "./PersonPicker.svelte";
  import { BOX_H, BOX_W } from "./treeLayout";
  import { emptyView, GAP_X, GAP_Y, newKey, type ViewData } from "./viewLayout";
  import type { PersonRef, PersonSummary, UiError } from "./types";
  import { errorText, listShowsIds } from "$lib/util";
  import { shownSurname } from "./nameDisplay.svelte";
  import { lifespan } from "./labels";
  import { tx } from "./features/relationship/texts";

  interface PathStep {
    person: PersonRef;
    link: string;
    /** Druh kroku: „parent“ (o generaci výš), „child“, „partner“. */
    edge: string;
  }
  interface Relationship {
    name: string;
    blood: boolean;
    path: PathStep[];
    common_ancestors: PersonRef[];
  }

  let {
    person,
    people,
    tab = $bindable("kin"),
    initialOther = null,
    onselect,
    onsaveview,
    onclose,
  }: {
    /** Osoba, od které se vychází; null = vybere se až v okně (nabídka Přehledy). */
    person: { id: number } | null;
    people: PersonSummary[];
    tab?: "kin" | "relation";
    /** Osoba, ke které se má vztah rovnou ukázat (řádek „Rodiče jsou příbuzní“). */
    initialOther?: number | null;
    onselect: (id: number) => void;
    onsaveview?: (data: ViewData, name: string) => void;
    onclose: () => void;
  } = $props();

  // První osoba jde v okně změnit; druhá je ta, ke které se vztah hledá.
  let first = $state<number | null>(untrack(() => person?.id ?? null));
  let other = $state<number | null>(untrack(() => initialOther));
  /** Kterou z obou osob mění seznam vlevo. */
  let slot = $state<"first" | "other">(untrack(() => (person ? "other" : "first")));
  const byId = $derived(new Map(people.map((p) => [p.id, p])));
  const nameOf = (id: number | null) => {
    const p = id === null ? undefined : byId.get(id);
    return (p && [p.given, shownSurname(p)].filter(Boolean).join(" ")) || t().common.noName;
  };
  const yearsOf = (id: number | null) => {
    const p = id === null ? undefined : byId.get(id);
    return p ? lifespan(p) : "";
  };
  const firstName = $derived(nameOf(first));

  const KINDS: { group: string; items: string[] }[] = [
    { group: "closest", items: ["parents", "partners", "siblings", "brothers", "sisters", "children", "sons", "daughters"] },
    { group: "grand", items: ["grandparents", "grandfathers", "grandmothers", "grandchildren", "grandsons", "granddaughters"] },
    { group: "wider", items: ["uncles_and_aunts", "uncles", "aunts", "cousins", "male_cousins", "female_cousins", "nephews_and_nieces", "nephews", "nieces"] },
    { group: "inlaw", items: ["parents_in_law", "sons_in_law", "daughters_in_law", "brothers_in_law", "sisters_in_law"] },
    { group: "lines", items: ["ancestors", "descendants"] },
  ];
  const remembered = localStorage.getItem("kin") ?? "cousins";
  let kind = $state(remembered);
  let list = $state<PersonRef[] | null>(null);
  let error = $state("");

  $effect(() => {
    localStorage.setItem("kin", kind);
    const k = kind;
    const f = first;
    list = null;
    if (f === null) return;
    invoke<PersonRef[]>("kin", { person: f, kind: k })
      .then((l) => {
        if (k === kind && f === first) list = l;
      })
      .catch((e) => (error = errorText(e)));
  });

  // vztah k jiné osobě
  let there = $state<Relationship | null | undefined>(undefined);
  let back = $state<Relationship | null>(null);
  $effect(() => {
    const f = first;
    const o = other;
    there = undefined;
    back = null;
    if (f === null || o === null) return;
    Promise.all([
      invoke<Relationship | null>("relationship", { from: f, to: o }),
      invoke<Relationship | null>("relationship", { from: o, to: f }),
    ])
      .then(([a, b]) => {
        if (f !== first || o !== other) return;
        there = a;
        back = b;
      })
      .catch((e) => (error = errorText(e)));
  });

  // ID rozliší osoby stejného jména; jen když je zapnuté v seznamu osob
  const showId = listShowsIds();
  const idents = $derived(new Map(showId ? people.map((p) => [p.id, p.ident]) : []));

  const otherRef = $derived(there?.path.at(-1)?.person ?? null);

  function go(id: number) {
    onselect(id);
    onclose();
  }

  /** Cesta jako uložené zobrazení: generace pod sebou, partneři vedle sebe. */
  function saveView() {
    if (!there || !onsaveview || !otherRef) return;
    const data = emptyView();
    let level = 0;
    let x = 0;
    there.path.forEach((s, i) => {
      if (i > 0) {
        if (s.edge === "parent") level--;
        else if (s.edge === "child") level++;
        x += s.edge === "parent" || s.edge === "child" ? (BOX_W + GAP_X) / 2 : BOX_W + GAP_X;
      }
      data.boxes.push({ key: newKey("b"), person: s.person.id, x: Math.round(x), y: level * (BOX_H + GAP_Y) });
    });
    const minY = Math.min(...data.boxes.map((b) => b.y));
    for (const b of data.boxes) b.y -= minY;
    data.comments.push({
      key: newKey("c"),
      text: t().kin.viewComment(otherRef.name, there.name, firstName),
      x: 0,
      y: Math.max(...data.boxes.map((b) => b.y)) + BOX_H + 40,
    });
    onsaveview(data, t().kin.viewName(firstName, otherRef.name));
    onclose();
  }
</script>

{#snippet slotButton(which: "first" | "other", id: number | null, label: string)}
  <button class="slot" class:on={slot === which} aria-pressed={slot === which} data-slot={which} title={tx().change} onclick={() => (slot = which)}>
    <span class="slot-label">{label}</span>
    {#if id === null}
      <span class="slot-name empty">{tx().none}</span>
    {:else}
      <span class="slot-name">{nameOf(id)}</span>
      {#if yearsOf(id)}<span class="slot-years">{yearsOf(id)}</span>{/if}
    {/if}
  </button>
{/snippet}

<Modal title={first === null ? tx().title : t().kin.title(firstName)} {onclose} wide>
  <div class="tabs">
    <button class:on={tab === "kin"} onclick={() => (tab = "kin")}>{t().kin.tabKin}</button>
    <button class:on={tab === "relation"} onclick={() => (tab = "relation")}>{t().kin.tabRelation}</button>
  </div>
  {#if error}<p class="error-text">{error}</p>{/if}

  {#if tab === "kin"}
    <div class="kin">
      <select bind:value={kind} size="14" aria-label={t().kin.kindLabel}>
        {#each KINDS as g (g.group)}
          <optgroup label={t().kin.groups[g.group]}>
            {#each g.items as value (value)}<option {value}>{t().kin.kinds[value]}</option>{/each}
          </optgroup>
        {/each}
      </select>
      <div class="result">
        {#if first === null}
          <p class="muted">{tx().pickFirst}</p>
        {:else if list === null}
          <p class="muted">{t().kin.searching}</p>
        {:else if list.length === 0}
          <p class="muted">{t().kin.noneFound}</p>
        {:else}
          <p class="muted small">{t().kin.found(list.length)}</p>
          <div class="chips">
            {#each list as p (p.id)}<PersonChip person={p} onselect={go} />{/each}
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <div class="relation" class:ids={showId}>
      <div class="pick">
        <div class="slots" role="group" aria-label={tx().slots}>
          {@render slotButton("first", first, tx().first)}
          {@render slotButton("other", other, tx().second)}
        </div>
        {#if slot === "first"}
          <PersonPicker {people} exclude={other === null ? [] : [other]} bind:selected={first} {showId} />
        {:else}
          <PersonPicker {people} exclude={first === null ? [] : [first]} bind:selected={other} {showId} />
        {/if}
      </div>
      <div class="answer">
        {#if first === null || other === null}
          <p class="muted">{first === null ? tx().pickFirst : t().kin.pickHint}</p>
        {:else if there === undefined}
          <p class="muted">{t().kin.searching}</p>
        {:else if there === null || !otherRef}
          <p>{t().kin.notRelated}</p>
        {:else}
          <p class="big">{t().kin.is(otherRef.name)} <strong>{there.name}</strong></p>
          <p class="muted small">{t().kin.fromView(firstName)}</p>
          {#if back}
            <p>{t().kin.is(firstName)} <strong>{back.name}</strong> <span class="muted small">{t().kin.fromView(otherRef.name)}</span></p>
          {/if}
          {#if there.common_ancestors.length}
            <p class="small muted">{t().kin.commonAncestors}</p>
            <div class="chips">{#each there.common_ancestors as a (a.id)}<PersonChip person={a} onselect={go} />{/each}</div>
          {/if}
          <p class="small muted">{t().kin.path}</p>
          <ol class="path">
            {#each there.path as s, i (i)}
              <li>
                {#if s.link}<span class="link-word">{s.link}</span>{/if}
                <PersonChip person={s.person} ident={idents.get(s.person.id)} onselect={go} />
              </li>
            {/each}
          </ol>
        {/if}
      </div>
    </div>
  {/if}

  {#snippet footer()}
    {#if tab === "relation" && there && onsaveview}
      <button onclick={saveView} title={t().kin.saveViewTitle}>{t().kin.saveView}</button>
    {/if}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .tabs { display: flex; gap: 0.25rem; margin-bottom: 0.75rem; border-bottom: 1px solid var(--border); }
  .tabs button { border: none; border-radius: 0; background: transparent; color: var(--muted); padding: 0.5rem 0.75rem; box-shadow: inset 0 -2px 0 transparent; }
  .tabs button.on { color: var(--ink); font-weight: 600; box-shadow: inset 0 -2px 0 var(--accent); }
  .kin, .relation { display: grid; grid-template-columns: 15rem 1fr; gap: 1rem; min-height: 22rem; }
  .relation.ids { grid-template-columns: 21rem 1fr; }
  .kin select { width: 100%; height: 22rem; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error-text { color: var(--danger); }
  .big { font-size: 1.1rem; margin-bottom: 0; }
  .path { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.3rem; }
  .path li { display: flex; align-items: center; gap: 0.5rem; }
  .link-word { min-width: 5.5rem; text-align: right; font-size: 0.85rem; color: var(--muted); }
  .link-word::after { content: " ↓"; }
  .answer { min-width: 0; }
  .slots { display: flex; flex-direction: column; gap: 0.35rem; margin-bottom: 0.6rem; }
  .slot {
    display: flex; flex-direction: column; align-items: flex-start; gap: 0.05rem; width: 100%; min-width: 0;
    padding: 0.35rem 0.6rem; text-align: left; background: var(--panel); border: 1px solid var(--border);
  }
  .slot.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 10%, var(--panel)); }
  .slot-label, .slot-years { font-size: 0.8rem; color: var(--muted); }
  .slot-name { font-weight: 600; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .slot-name.empty { font-weight: 400; color: var(--muted); }
</style>
