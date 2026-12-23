<script lang="ts">
  // Zmenšení obrázků uložených bez ztrát (hlavně výřezů matrik u pramenů) v celém rodokmenu.
  // Napřed spočítá skutečnou úsporu, převede až po potvrzení.
  import { onDestroy, onMount } from "svelte";
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import type { Edited } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { api, errorText, sizeLabel, type ShrinkItem, type ShrinkPlan, type Shrunk } from "./api";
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
  let sources = $state(true);
  let others = $state(false);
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

  const group = (atSource: boolean) => {
    const items = (plan?.items ?? []).filter((m) => m.at_source === atSource && after[m.id] !== undefined);
    const sum = (f: (m: ShrinkItem) => number) => items.reduce((n, m) => n + f(m), 0);
    return { ids: items.map((m) => m.id), before: sum((m) => m.size), after: sum((m) => after[m.id]) };
  };
  const ready = $derived(!!plan && measured >= plan.items.length);
  const atSources = $derived(group(true));
  const rest = $derived(group(false));
  const free = $derived(plan && plan.free >= MIN_FREE ? plan.free : 0);
  const chosen = $derived([...(sources ? [atSources] : []), ...(others ? [rest] : [])]);
  const ids = $derived(chosen.flatMap((g) => g.ids));
  const saving = $derived(chosen.reduce((n, g) => n + g.before - g.after, 0) + free);
  const nothing = $derived(ready && !atSources.ids.length && !rest.ids.length && !free);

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

{#snippet row(g: { ids: number[]; before: number; after: number }, label: string)}
  <span class="name">{label} <span class="muted">({g.ids.length})</span></span>
  <span class="sizes">{sizeLabel(g.before)} → <strong>{sizeLabel(g.after)}</strong></span>
{/snippet}

<!-- během převodu okno zavřít nejde, výsledek by nebylo kde ukázat -->
<Modal title={tx().title} onclose={() => !working && onclose()}>
  {#if result}
    <p role="status">{tx().done(result.count)}</p>
    <p class="total">{tx().treeSize} {sizeLabel(result.before)} → <strong>{sizeLabel(result.after)}</strong></p>
    {#if result.count}<p class="muted">{plan?.backup ? tx().undoBackup : tx().undoOnly}</p>{/if}
  {:else if !ready}
    <p role="status">{tx().measuring(measured, plan?.items.length ?? 0)}</p>
    <progress max={plan?.items.length || 1} value={measured}></progress>
  {:else if nothing}
    <p>{tx().nothing}</p>
  {:else}
    <p>{tx().intro}</p>
    {#if atSources.ids.length}
      <label><input type="checkbox" bind:checked={sources} disabled={working} /> {@render row(atSources, tx().atSources)}</label>
    {/if}
    {#if rest.ids.length}
      <label><input type="checkbox" bind:checked={others} disabled={working} /> {@render row(rest, tx().others)}</label>
      <p class="muted hint">{tx().othersHint}</p>
    {/if}
    {#if free}<p class="free"><span class="name">{tx().free}</span> <span class="sizes">{sizeLabel(free)}</span></p>{/if}
    <p class="total">{tx().treeSize} {sizeLabel(plan?.total ?? 0)} → <strong>{tx().about(sizeLabel(Math.max(0, (plan?.total ?? 0) - saving)))}</strong></p>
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
  label, .free { display: flex; gap: 0.5rem; align-items: baseline; margin: 0 0 0.5rem; }
  .name { flex: 1; }
  .sizes { white-space: nowrap; font-variant-numeric: tabular-nums; }
  .hint { margin: -0.2rem 0 0.8rem 1.6rem; font-size: 0.85rem; }
  .total { padding-top: 0.6rem; border-top: 1px solid var(--border); }
  .muted { color: var(--muted); }
  progress { width: 100%; }
</style>
