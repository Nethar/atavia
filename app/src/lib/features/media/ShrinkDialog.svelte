<script lang="ts">
  // Zmenšení obrázků uložených bez ztrát (hlavně výřezů matrik u pramenů) a velkých JPG v celém rodokmenu.
  // Napřed spočítá skutečnou úsporu, převede až po potvrzení.
  import { onDestroy, onMount } from "svelte";
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import type { Edited } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { api, errorText, sizeUnit, type ShrinkGroup, type ShrinkItem, type ShrinkPlan, type Shrunk } from "./api";
  import { savings } from "./shrinkSheet";
  import { tx } from "./shrinkTexts";

  let { app, onclose }: FeatureProps = $props();

  /** Kolik obrázků se měří jedním voláním (aby šel vidět průběh). */
  const BATCH = 8;
  /** Menší prázdné místo v souboru za zmínku nestojí. */
  const MIN_FREE = 1_000_000;

  let plan = $state.raw<ShrinkPlan | null>(null);
  /** Velikost po převodu podle čísla obrázku; jen ty, kterým převod pomůže. */
  let after = $state<Record<number, number>>({});
  let measured = $state(0);
  /** Výřezy ze schránky se nabídnou rovnou, u ostatních může jít o přesný originál z disku
      a JPG se dalším uložením nepatrně zhorší. */
  const chosen = $state<Record<ShrinkGroup, boolean>>({ clipping: true, source: false, other: false, source_jpeg: false, other_jpeg: false });
  let working = $state(false);
  let result = $state<Shrunk | null>(null);
  let alive = true;
  onDestroy(() => (alive = false));

  onMount(async () => {
    try {
      const found = await api.shrinkPlan();
      plan = found;
      for (let i = 0; alive && i < found.items.length; i += BATCH) {
        const ids = found.items.slice(i, i + BATCH).map((m) => m.id);
        const sizes = await api.shrinkMeasure(ids);
        ids.forEach((id, k) => {
          const size = sizes[k];
          if (size != null) after[id] = size;
        });
        measured += ids.length;
      }
    } catch (e) {
      if (!alive) return;
      app.error(errorText(e));
      onclose();
    }
  });

  const isJpeg = (key: ShrinkGroup) => key === "source_jpeg" || key === "other_jpeg";
  const ready = $derived(!!plan && measured >= plan.items.length);
  const groups = $derived(
    (["clipping", "source", "other", "source_jpeg", "other_jpeg"] as const)
      .map((key) => {
        const items = (plan?.items ?? []).filter((m) => m.group === key && after[m.id] !== undefined);
        const sum = (f: (m: ShrinkItem) => number) => items.reduce((n, m) => n + f(m), 0);
        return { key, on: chosen[key], ids: items.map((m) => m.id), before: sum((m) => m.size), after: sum((m) => after[m.id]) };
      })
      .filter((g) => g.ids.length),
  );
  const free = $derived(plan && plan.free >= MIN_FREE ? plan.free : 0);
  const ids = $derived(groups.flatMap((g) => (g.on ? g.ids : [])));
  const nothing = $derived(ready && !groups.length && !free);

  const unit = $derived(sizeUnit(plan?.total ?? 0));
  const size = $derived(unit.label);
  const numbers = $derived(savings(groups, free, plan?.stored_size ?? 0, plan?.total ?? 0, unit.step));
  /** Fotky a soubory, kterým převod nepomůže. */
  const others = $derived((plan?.stored ?? 0) - groups.reduce((n, g) => n + g.ids.length, 0));
  /** Velikost v jednotce tabulky z bajtů. */
  const exact = (bytes: number) => size(Math.round(bytes / unit.step));

  async function shrink() {
    working = true;
    try {
      const edited = await api.shrink(ids);
      app.applyEdited(edited as Edited<unknown>);
      result = edited.value;
      if (result.compact_error) app.error(tx().compactFailed(result.compact_error));
    } catch (e) {
      app.error(errorText(e));
    } finally {
      working = false;
    }
  }
</script>

{#snippet table()}
  <table>
    <thead><tr><th></th><th>{tx().count}</th><th>{tx().size}</th><th>{tx().saves}</th></tr></thead>
    <tbody>
      {#each groups as g, i (g.key)}
        <tr>
          <td>
            <label><input type="checkbox" bind:checked={chosen[g.key]} disabled={working} /> {tx()[g.key]}</label>
            {#if !g.on && !isJpeg(g.key)}<p class="muted hint">{tx().originalHint}</p>{/if}
          </td>
          <td>{g.ids.length}</td>
          <td>{size(numbers.groups[i].size)}</td>
          <td class:off={!g.on}>{size(numbers.groups[i].saves)}</td>
        </tr>
      {/each}
      {#if free}<tr><td class="plain">{tx().free}</td><td></td><td>{size(numbers.free)}</td><td>{size(numbers.free)}</td></tr>{/if}
      {#if others}<tr><td class="plain">{tx().others}</td><td>{others}</td><td>{size(numbers.others)}</td><td></td></tr>{/if}
      <tr><td class="plain">{tx().data}</td><td></td><td>{size(numbers.data)}</td><td></td></tr>
    </tbody>
    <tfoot>
      <tr><th scope="row">{tx().whole}</th><td></td><td>{size(numbers.total)}</td><td>{size(numbers.saved)}</td></tr>
    </tfoot>
  </table>
{/snippet}

<!-- během převodu okno zavřít nejde, výsledek by nebylo kde ukázat -->
<Modal title={tx().title} onclose={() => !working && onclose()}>
  {#if result}
    <p role="status">{tx().done(result.count)}</p>
    {#if result.after < result.before}<p class="outcome">{tx().shrunk(exact(result.before), exact(result.after))}</p>{/if}
    {#if result.count < ids.length}<p>{tx().left(ids.length - result.count)}</p>{/if}
    {#if result.count}<p class="muted">{plan?.backup ? tx().undoBackup : tx().undoOnly}</p>{/if}
  {:else if !ready}
    <p role="status">{tx().measuring(measured, plan?.items.length ?? 0)}</p>
    <progress max={plan?.items.length || 1} value={measured}></progress>
  {:else if nothing}
    <p>{tx().nothing}</p>
  {:else}
    {#if groups.some((g) => !isJpeg(g.key))}<p>{tx().intro}</p>{/if}
    {@render table()}
    <p class="outcome">{numbers.saved ? tx().will(size(numbers.total), size(numbers.after)) : tx().choose}</p>
    {#if groups.some((g) => isJpeg(g.key))}<p class="muted">{tx().jpegHint}</p>{/if}
    <p class="muted">{tx().keeps} {plan?.backup ? tx().backupFirst : tx().undoFirst}</p>
  {/if}
  {#snippet footer()}
    {#if result || nothing}
      <button class="primary" onclick={onclose}>{t().common.close}</button>
    {:else}
      <button onclick={onclose} disabled={working}>{t().common.cancel}</button>
      <button class="primary" onclick={shrink} disabled={!ready || working || (!ids.length && !free)}>{working ? tx().working : tx().shrink}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  p { margin: 0 0 0.8rem; }
  table { width: 100%; margin: 0 0 0.8rem; border-collapse: collapse; }
  th, td { padding: 0.3rem 0 0.3rem 1rem; text-align: right; vertical-align: top; white-space: nowrap; font-variant-numeric: tabular-nums; }
  th:first-child, td:first-child { padding-left: 0; text-align: left; white-space: normal; }
  thead th { color: var(--muted); font-size: 0.85rem; font-weight: normal; }
  tfoot th, tfoot td { border-top: 1px solid var(--border); font-weight: 600; }
  label { display: flex; gap: 0.5rem; align-items: baseline; }
  .plain, .hint { padding-left: 1.6rem !important; }
  .hint { margin: 0.1rem 0 0; font-size: 0.85rem; }
  .muted, .off { color: var(--muted); }
  .outcome { font-weight: 600; }
  progress { width: 100%; }
</style>
