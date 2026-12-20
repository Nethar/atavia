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
  import type { Edited } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { FILL_FIELDS, errorText, type FillField, type FillReport } from "../search/api";
  import { announceDeleted } from "$lib/deleted.svelte";
  import PeopleSelection from "./PeopleSelection.svelte";

  let { app, onclose }: FeatureProps = $props();
  // na začátku vybraná osoba z hlavního okna
  const start = untrack(() => app.selected);
  let selected = $state<Set<number>>(new Set(start !== null ? [start] : []));
  let tab = $state<"fill" | "delete">("fill");
  let field = $state<FillField>("birth_place");
  let value = $state("");
  let error = $state("");
  let info = $state("");

  const fieldLabel = $derived(stx().fillLower[field] ?? field);

  async function fill() {
    error = "";
    info = "";
    try {
      const edited = await invoke<Edited<FillReport>>("fill_field", { persons: [...selected], field, value });
      app.applyEdited(edited as Edited<unknown>);
      const r = edited.value;
      const parts = [gtx().changed(r.changed)];
      if (r.skipped_locked) parts.push(gtx().skippedLocked(r.skipped_locked));
      if (r.skipped_living) parts.push(gtx().skippedLiving(r.skipped_living));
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
        if (selected.size && value.trim()) fill();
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
    <p class="muted small">{tx().fillHint(fieldLabel, value)}</p>
  {/if}
  <h4>{tx().who}</h4>
  <PeopleSelection people={app.people} bind:selected onerror={(m) => (error = m)} />
  {#if info}<p class="info">{info}</p>{/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
    {#if tab === "fill"}
      <button class="primary" disabled={!selected.size || !value.trim()} onclick={fill}>{tx().fillSelected(selected.size)}</button>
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
  .fill input, .fill select { color: var(--text); }
  h4 { margin: 0.8rem 0 0.4rem; font-size: 0.9rem; }
  .info { color: var(--ok, #2f7d3a); }
  .error { color: var(--danger); }
  .danger:not(:disabled) { color: var(--danger); }
</style>
