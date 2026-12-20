<script lang="ts">
  // Úprava historických událostí v pozadí časové osy: výchozí lze vypnout,
  // vlastní přidat, upravit a odebrat. Vlastní události si pamatuje počítač (localStorage),
  // ty se zaškrtnutím „jen pro tento rodokmen“ se uloží do souboru rodokmenu (jdou vrátit).
  import Modal from "$lib/Modal.svelte";
  import type { AppApi } from "../types";
  import { tx } from "./texts";
  import { DEFAULT_EVENTS, loadStored, loadTreeEvents, parseYear, saveStored, saveTreeEvents } from "./history";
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
  <ul class="defaults">
    {#each DEFAULT_EVENTS as e (e.id)}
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
  {#if custom.length}
    <table>
      <thead>
        <tr><th>{tx().eventName}</th><th>{tx().eventFrom}</th><th title={tx().eventToHint}>{tx().eventTo}</th><th>{tx().eventColor}</th><th title={tx().onlyThisTreeHint}>{tx().onlyThisTree}</th><th></th></tr>
      </thead>
      <tbody>
        {#each custom as e, i (e.id)}
          <tr>
            <td><input class="name" bind:value={e.name} onchange={persist} aria-label={tx().eventName} /></td>
            <td>
              <input class="date" class:bad={bad(e.from, false, false)} bind:value={e.from} onchange={persist}
                title={bad(e.from, false, false) ? tx().badDate : tx().dateHint} aria-label={tx().eventFrom} />
            </td>
            <td>
              <input class="date" class:bad={bad(e.to, true, true)} bind:value={e.to} onchange={persist}
                title={bad(e.to, true, true) ? tx().badDate : tx().eventToHint} aria-label={tx().eventTo} />
            </td>
            <td><input type="color" bind:value={e.color} onchange={persist} aria-label={tx().eventColor} /></td>
            <td class="center"><input type="checkbox" bind:checked={e.tree} onchange={persist} title={tx().onlyThisTreeHint} aria-label={tx().onlyThisTree} /></td>
            <td><button onclick={() => remove(i)}>{tx().remove}</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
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
  table { border-collapse: collapse; font-size: 0.88rem; }
  th { text-align: left; font-weight: normal; color: var(--muted); }
  td { padding: 0.1rem 0.2rem; }
  .name { width: 14rem; }
  .date { width: 7rem; }
  .bad { border-color: var(--danger); }
  .center { text-align: center; }
</style>
