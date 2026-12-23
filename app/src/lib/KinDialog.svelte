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
    person: PersonRef;
    people: PersonSummary[];
    tab?: "kin" | "relation";
    /** Osoba, ke které se má vztah rovnou ukázat (řádek „Rodiče jsou příbuzní“). */
    initialOther?: number | null;
    onselect: (id: number) => void;
    onsaveview?: (data: ViewData, name: string) => void;
    onclose: () => void;
  } = $props();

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
    list = null;
    invoke<PersonRef[]>("kin", { person: person.id, kind: k })
      .then((l) => {
        if (k === kind) list = l;
      })
      .catch((e) => (error = errorText(e)));
  });

  // vztah k jiné osobě
  let other = $state<number | null>(untrack(() => initialOther));
  let there = $state<Relationship | null | undefined>(undefined);
  let back = $state<Relationship | null>(null);
  $effect(() => {
    const o = other;
    there = undefined;
    back = null;
    if (o === null) return;
    Promise.all([
      invoke<Relationship | null>("relationship", { from: person.id, to: o }),
      invoke<Relationship | null>("relationship", { from: o, to: person.id }),
    ])
      .then(([a, b]) => {
        if (o !== other) return;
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
      text: t().kin.viewComment(otherRef.name, there.name, person.name),
      x: 0,
      y: Math.max(...data.boxes.map((b) => b.y)) + BOX_H + 40,
    });
    onsaveview(data, t().kin.viewName(person.name, otherRef.name));
    onclose();
  }
</script>

<Modal title={t().kin.title(person.name)} {onclose} wide>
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
        {#if list === null}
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
        <PersonPicker {people} exclude={[person.id]} bind:selected={other} {showId} />
      </div>
      <div class="answer">
        {#if other === null}
          <p class="muted">{t().kin.pickHint}</p>
        {:else if there === undefined}
          <p class="muted">{t().kin.searching}</p>
        {:else if there === null || !otherRef}
          <p>{t().kin.notRelated}</p>
        {:else}
          <p class="big">{t().kin.is(otherRef.name)} <strong>{there.name}</strong></p>
          <p class="muted small">{t().kin.fromView(person.name)}</p>
          {#if back}
            <p>{t().kin.is(person.name)} <strong>{back.name}</strong> <span class="muted small">{t().kin.fromView(otherRef.name)}</span></p>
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
</style>
