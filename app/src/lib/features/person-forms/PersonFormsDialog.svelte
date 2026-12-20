<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Formuláře osob v PDF (jako „Formulář“ v Ancestry 1): pro vybranou osobu,
  // pro všechny, pro osoby s méně než X % vyplněných údajů, nebo prázdný
  // formulář k ručnímu vyplnění. Chybějící údaje mají linku k dopsání.
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "$lib/Modal.svelte";
  import type { FeatureProps } from "../types";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  type Scope = "person" | "all" | "below" | "blank";
  // svelte-ignore state_referenced_locally
  let scope = $state<Scope>(app.selected !== null ? "person" : "all");
  let percent = $state(Number(localStorage.getItem("formsBelow") ?? 50));
  let count = $state<number | null>(null);
  let busy = $state(false);
  let error = $state("");

  const person = $derived(app.people.find((p) => p.id === app.selected) ?? null);
  const personName = $derived(person ? `${person.given} ${person.surname}`.trim() || t().common.noName : "");

  function selection() {
    if (scope === "person") return { person: { id: app.selected } };
    if (scope === "below") return { below: { percent: Math.max(0, Math.min(100, Math.round(percent))) } };
    return scope;
  }

  $effect(() => {
    localStorage.setItem("formsBelow", String(percent));
    const sel = selection();
    if (scope === "person" && app.selected === null) {
      count = 0;
      return;
    }
    invoke<number>("person_forms_count", { selection: sel })
      .then((n) => (count = n))
      .catch(() => (count = null));
  });


  async function run(path: string | null) {
    busy = true;
    error = "";
    try {
      const pages = await invoke<number>("person_forms_pdf", { selection: selection(), path });
      if (path) {
        app.notify(tx().saved(pages));
        onclose();
      }
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function exportPdf() {
    const name = scope === "person" && personName ? tx().fileOne(personName) : scope === "blank" ? tx().fileBlank : tx().fileAll;
    const path = await save({
      defaultPath: `${name.replace(/[\\/:*?"<>|]/g, "_")}.pdf`,
      filters: [{ name: tx().pdfFilter, extensions: ["pdf"] }],
    });
    if (path) await run(path);
  }
</script>

<Modal title={tx().title} {onclose}>
  <div class="form">
    <p class="muted">{tx().intro}</p>
    <fieldset>
      <legend>{tx().forWhom}</legend>
      <label><input type="radio" bind:group={scope} value="person" disabled={app.selected === null} /> {tx().selected(personName)}</label>
      <label><input type="radio" bind:group={scope} value="all" /> {tx().all}</label>
      <label>
        <input type="radio" bind:group={scope} value="below" /> {tx().below}
        <input class="num" type="number" min="1" max="100" bind:value={percent} onfocus={() => (scope = "below")} aria-label={tx().belowLabel} /> {tx().belowUnit}
      </label>
      <label><input type="radio" bind:group={scope} value="blank" /> {tx().blank}</label>
    </fieldset>
    {#if count !== null}
      <p class="note">{count ? tx().count(count) : tx().none}</p>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
    <button onclick={exportPdf} disabled={busy || !count}>{tx().savePdf}</button>
    <button class="primary" onclick={() => run(null)} disabled={busy || !count}>{busy ? tx().preparing : tx().print}</button>
  {/snippet}
</Modal>

<style>
  .form { display: flex; flex-direction: column; gap: 0.75rem; }
  p { margin: 0; }
  .muted, .note { color: var(--muted); font-size: 0.9rem; }
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.75rem; display: flex; flex-direction: column; gap: 0.45rem; }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  label { display: flex; align-items: center; gap: 0.45rem; flex-wrap: wrap; }
  .num { width: 4.5rem; }
  .error { color: var(--danger); }
</style>
