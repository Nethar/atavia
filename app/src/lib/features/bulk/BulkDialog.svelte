<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  import { tx as gtx } from "../groups/texts";
  import { tx as stx } from "../search/texts";
  // Hromadné úpravy: vyplnění údaje nebo smazání vybraných osob. Obojí je jeden krok
  // historie, jde vrátit tlačítkem Zpět.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import type { Edited, PersonSummary } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { FILL_FIELDS, errorText, type FillField, type FillReport } from "../search/api";
  import { announceDeleted } from "$lib/deleted.svelte";
  import { takePeople } from "../search/handOver";
  import PeopleSelection from "./PeopleSelection.svelte";
  import { CHANGES, OUTCOMES, isPeriod, outcome, type FieldValue, type Outcome } from "./plan";

  let { app, onclose }: FeatureProps = $props();
  // na začátku osoby z podrobného hledání, jinak vybraná osoba z hlavního okna
  const start = untrack(() => takePeople() ?? (app.selected !== null ? [app.selected] : []));
  let selected = $state<Set<number>>(new Set(start));
  let tab = $state<"fill" | "delete">("fill");
  let field = $state<FillField>("birth_place");
  let value = $state("");
  let error = $state("");
  let info = $state("");

  const fieldLabel = $derived(stx().fillLower[field] ?? field);
  const text = $derived(value.trim());
  // při každém otevření zapnuté: přepsat vyplněné údaje musí být vědomá volba
  let onlyEmpty = $state(true);

  // ── Náhled: co osoby mají dnes a co se stane ──
  let today = $state.raw<Map<number, FieldValue> | null>(null);
  $effect(() => {
    const f = field;
    void app.version;
    let current = true;
    invoke<FieldValue[]>("field_values", { field: f })
      .then((rows) => current && (today = new Map(rows.map((r) => [r.person, r]))))
      .catch((e) => current && (error = errorText(e)));
    return () => (current = false);
  });
  const outcomeOf = (p: PersonSummary) => outcome(field, text, onlyEmpty, p.living, today?.get(p.id));
  const counts = $derived.by(() => {
    const n = Object.fromEntries(OUTCOMES.map((o) => [o, 0])) as Record<Outcome, number>;
    if (today && text) for (const p of app.people) if (selected.has(p.id)) n[outcomeOf(p)]++;
    return n;
  });
  const changes = $derived(CHANGES.reduce((sum, o) => sum + counts[o], 0));
  /** Seznam zúžený na jeden výsledek (kliknutím na počet). */
  let shown = $state<Outcome | null>(null);
  $effect(() => {
    if (shown && !counts[shown]) shown = null;
  });
  const only = $derived.by(() => {
    const o = shown;
    return tab === "fill" && o ? (p: PersonSummary) => selected.has(p.id) && outcomeOf(p) === o : null;
  });

  /** Vybere všechny, komu údaj chybí a komu ho jde vyplnit. */
  function pickMissing() {
    selected = new Set(app.people.filter((p) => outcome(field, "", true, p.living, today?.get(p.id)) === "fill").map((p) => p.id));
  }

  async function fill() {
    error = "";
    info = "";
    try {
      const edited = await invoke<Edited<FillReport>>("fill_field", { persons: [...selected], field, value, onlyEmpty });
      app.applyEdited(edited as Edited<unknown>);
      const r = edited.value;
      const parts = [gtx().changed(r.changed)];
      if (r.skipped_locked) parts.push(gtx().skippedLocked(r.skipped_locked));
      if (r.skipped_living) parts.push(gtx().skippedLiving(r.skipped_living));
      if (r.skipped_filled) parts.push(tx().skippedFilled(r.skipped_filled));
      info = parts.join(" ");
    } catch (e) {
      error = errorText(e);
    }
  }

  async function remove() {
    error = "";
    try {
      const edited = await invoke<Edited<number>>("delete_persons", { ids: [...selected] });
      app.applyEdited(edited as Edited<unknown>);
      announceDeleted(tx().deleted(edited.value), edited, true);
      onclose();
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<Modal title={tx().title} {onclose} wide>
  <div class="tabs" role="tablist">
    <button role="tab" aria-selected={tab === "fill"} class:active={tab === "fill"} onclick={() => (tab = "fill")}>{tx().tabFill}</button>
    <button role="tab" aria-selected={tab === "delete"} class:active={tab === "delete"} onclick={() => (tab = "delete")}>{tx().tabDelete}</button>
  </div>
  {#if tab === "fill"}
    <form
      class="fill"
      onsubmit={(e) => {
        e.preventDefault();
        if (changes) fill();
      }}
    >
      <label>{tx().field}
        <select bind:value={field}>
          {#each FILL_FIELDS as f}<option value={f}>{stx().fill[f]}</option>{/each}
        </select>
      </label>
      <label class="grow">{tx().fieldText}
        <input bind:value={value} aria-label={tx().fieldTextLabel} list={field.endsWith("place") || field === "residence" ? "places" : `sg-attr-${field}`} />
      </label>
    </form>
    <label class="empty"><input type="checkbox" bind:checked={onlyEmpty} /> {tx().onlyEmpty}</label>
    {#if !onlyEmpty}<p class="muted small">{isPeriod(field) ? tx().willAppend : tx().willReplace}</p>{/if}
  {/if}
  <h4>{tx().who}</h4>
  {#if tab === "fill"}
    <PeopleSelection people={app.people} bind:selected onerror={(m) => (error = m)} {only}>
      {#snippet picks()}
        <button onclick={pickMissing} disabled={!today}>{tx().pickMissing(fieldLabel)}</button>
      {/snippet}
      {#snippet above()}
        <div class="plan" aria-live="polite">
          {#if !text}
            <span class="muted small">{tx().enterText}</span>
          {:else}
            {#each OUTCOMES.filter((o) => counts[o]) as o (o)}
              <button class="chip {o}" class:on={shown === o} aria-pressed={shown === o} title={tx().showOnly} onclick={() => (shown = shown === o ? null : o)}>
                {tx().outcomes[o](counts[o])}
              </button>
            {/each}
          {/if}
        </div>
      {/snippet}
      {#snippet head()}
        <span>{tx().person}</span><span>{tx().today}</span><span>{tx().after}</span>
      {/snippet}
      {#snippet cells(p)}
        {@const o = outcomeOf(p)}
        {@const now = today?.get(p.id)?.values.join("; ") ?? ""}
        {@const on = selected.has(p.id) && !!text && !!today}
        <span class="now" class:gone={on && o === "replace"} title={now}>{now || "–"}</span>
        <span class="then {on ? o : ''}">
          {#if !on}
            <span class="muted">{now || "–"}</span>
          {:else if CHANGES.includes(o)}
            {#if o === "append"}+ {/if}{text}
          {:else}
            <span class="muted">{tx().why[o]}</span>
          {/if}
        </span>
      {/snippet}
    </PeopleSelection>
  {:else}
    <PeopleSelection people={app.people} bind:selected onerror={(m) => (error = m)} />
  {/if}
  {#if info}<p class="info">{info}</p>{/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
    {#if tab === "fill"}
      <button class="primary" disabled={!changes} onclick={fill}>{tx().fillSelected(changes)}</button>
    {:else}
      <button class="danger" disabled={!selected.size} onclick={remove}>{tx().deleteSelected(selected.size)}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .tabs { display: flex; gap: 0.25rem; margin-bottom: 0.75rem; border-bottom: 1px solid var(--border); }
  .tabs button { border: none; border-bottom: 2px solid transparent; border-radius: 0; background: transparent; padding: 0.3rem 0.7rem; }
  .tabs button.active { border-bottom-color: var(--accent); font-weight: 600; }
  .fill { display: flex; gap: 0.6rem; align-items: end; flex-wrap: wrap; }
  .fill label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
  .fill .grow { flex: 1; min-width: 12rem; }
  .empty { display: block; margin-top: 0.6rem; }
  p.small { margin: 0.25rem 0 0; }
  .now, .then { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .gone { text-decoration: line-through; color: var(--muted); }
  .then.fill, .then.append { color: var(--ok); font-weight: 600; }
  .then.replace { color: var(--warn-ink); background: var(--warn-bg); border-radius: 0.25rem; padding-inline: 0.3rem; font-weight: 600; justify-self: start; max-width: 100%; }
  .plan { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; margin-bottom: 0.5rem; min-height: 2rem; }
  .chip { border-radius: 99px; padding: 0.2rem 0.75rem; font-size: 0.9rem; }
  .chip.fill, .chip.append { background: var(--ok-bg); color: var(--ok); border-color: transparent; }
  .chip.replace { background: var(--warn-bg); color: var(--warn-ink); border-color: var(--warn-border); }
  .chip.on { outline: 2px solid var(--accent); outline-offset: 1px; }
  .muted { color: var(--muted); font-weight: 400; }
  .small { font-size: 0.85rem; }
  h4 { margin: 0.8rem 0 0.4rem; font-size: 0.9rem; }
  .info { color: var(--ok, #2f7d3a); }
  .error { color: var(--danger); }
  .danger:not(:disabled) { color: var(--danger); }
</style>
