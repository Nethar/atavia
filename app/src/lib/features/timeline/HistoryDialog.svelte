<script lang="ts">
  // Úprava historických událostí v pozadí časové osy: výchozí lze vypnout,
  // vlastní přidat, upravit a odebrat. Vlastní události si pamatuje počítač (localStorage),
  // ty se zaškrtnutím „jen pro tento rodokmen“ se uloží do souboru rodokmenu (jdou vrátit).
  import Modal from "$lib/Modal.svelte";
  import CountryChoice from "../countries/CountryChoice.svelte";
  import { countries } from "../countries/state.svelte";
  import type { AppApi } from "../types";
  import { tx } from "./texts";
  import { defaultEvents, loadStored, loadTreeEvents, parseYear, saveStored, saveTreeEvents } from "./history";
  import type { HistoryEvent } from "./types";

  let { app, onclose, onchange }: { app: AppApi; onclose: () => void; onchange: () => void } = $props();

  type Row = HistoryEvent & { tree: boolean };
  const stored = loadStored();
  let off = $state<string[]>(stored.off);
  let custom = $state<Row[]>(stored.custom.map((e) => ({ ...e, tree: false })));
  let savedTree = "[]";
  loadTreeEvents().then((list) => {
    savedTree = JSON.stringify(list);
    custom = [...list.map((e) => ({ ...e, tree: true })), ...custom];
  });

  const plain = ({ tree: _, ...e }: Row): HistoryEvent => e;
  async function persist() {
    const rows = $state.snapshot(custom) as Row[];
    saveStored({ off: $state.snapshot(off), custom: rows.filter((e) => !e.tree).map(plain) });
    const tree = rows.filter((e) => e.tree).map(plain);
    if (JSON.stringify(tree) !== savedTree) {
      savedTree = JSON.stringify(tree);
      try {
        app.applyEdited(await saveTreeEvents(tree));
      } catch (e) {
        app.notify(String((e as { message?: string })?.message ?? e));
      }
    }
    onchange();
  }

  function toggle(id: string, on: boolean) {
    off = on ? off.filter((x) => x !== id) : [...off, id];
    persist();
  }

  function add() {
    custom = [...custom, { id: `c${Date.now()}`, from: "", to: "", name: "", color: "#0f766e", tree: false }];
  }

  function remove(i: number) {
    custom = custom.filter((_, j) => j !== i);
    persist();
  }

  const bad = (raw: string, end: boolean, optional: boolean) =>
    raw.trim() === "" ? !optional : parseYear(raw, end) === null;
</script>

<Modal title={tx().historyDialog} {onclose}>
  <h3>{tx().defaults}</h3>
  <CountryChoice {onchange} />
  <ul class="defaults">
    {#each defaultEvents(countries()) as e (e.id)}
      <li>
        <label>
          <input type="checkbox" checked={!off.includes(e.id)} onchange={(ev) => toggle(e.id, ev.currentTarget.checked)} />
          <span class="swatch" style:background={e.color}></span>
          {tx().events[e.id]}
          <span class="sub">{e.from.slice(0, 4)}{e.to ? `–${e.to.slice(0, 4)}` : ""}</span>
        </label>
      </li>
    {/each}
  </ul>
  <h3>{tx().custom}</h3>
  <!-- každá událost na dvou řádcích (název, pod ním data, barva a volba), aby se okno nemuselo posouvat do stran -->
  {#each custom as e, i (e.id)}
    <div class="event">
      <div class="top">
        <input class="name" bind:value={e.name} onchange={persist} placeholder={tx().eventName} aria-label={tx().eventName} />
        <button onclick={() => remove(i)}>{tx().remove}</button>
      </div>
      <div class="fields">
        <label>{tx().eventFrom}
          <input class="date" class:bad={bad(e.from, false, false)} bind:value={e.from} onchange={persist}
            title={bad(e.from, false, false) ? tx().badDate : tx().dateHint} aria-label={tx().eventFrom} />
        </label>
        <label title={tx().eventToHint}>{tx().eventTo}
          <input class="date" class:bad={bad(e.to, true, true)} bind:value={e.to} onchange={persist}
            title={bad(e.to, true, true) ? tx().badDate : tx().eventToHint} aria-label={tx().eventTo} />
        </label>
        <label>{tx().eventColor} <input type="color" bind:value={e.color} onchange={persist} aria-label={tx().eventColor} /></label>
        <label class="check" title={tx().onlyThisTreeHint}>
          <input type="checkbox" bind:checked={e.tree} onchange={persist} aria-label={tx().onlyThisTree} /> {tx().onlyThisTree}
        </label>
      </div>
    </div>
  {/each}
  <p><button onclick={add}>{tx().addEvent}</button> <span class="sub">{tx().dateHint}</span></p>
  <p class="sub">{tx().whereStored}</p>
  {#snippet footer()}
    <button class="primary" onclick={onclose}>{tx().close}</button>
  {/snippet}
</Modal>

<style>
  h3 { margin: 0.4rem 0; font-size: 0.95rem; }
  ul { list-style: none; margin: 0; padding: 0; columns: 2; font-size: 0.88rem; }
  li { break-inside: avoid; padding: 0.05rem 0; }
  .swatch { display: inline-block; width: 0.7rem; height: 0.7rem; border-radius: 2px; vertical-align: middle; }
  .sub { color: var(--muted); font-size: 0.8rem; }
  .event { border: 1px solid var(--border); border-radius: var(--radius); padding: 0.4rem 0.5rem; margin: 0.3rem 0; display: flex; flex-direction: column; gap: 0.35rem; }
  .top { display: flex; gap: 0.4rem; }
  .name { flex: 1; min-width: 0; }
  .fields { display: flex; flex-wrap: wrap; gap: 0.35rem 0.9rem; align-items: center; font-size: 0.88rem; color: var(--muted); }
  .fields label { display: inline-flex; align-items: center; gap: 0.3rem; }
  .fields .check { color: var(--ink); }
  .date { width: 7rem; }
  .bad { border-color: var(--danger); }
</style>
