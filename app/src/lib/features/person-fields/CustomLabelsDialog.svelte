<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Názvy vlastních údajů osob (v Ancestry 1 tlačítko „Definuj“). Platí pro celý
  // rodokmen; uloží se při zavření okna (Zavřít, křížek, Esc, klik mimo okno, Enter)
  // a každá změna je samostatný krok, který jde vrátit tlačítkem Zpět.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "../../Modal.svelte";
  import type { Edited, UiError } from "../../types";
  import { errorText } from "$lib/util";

  let {
    labels,
    apply,
    onclose,
    focus = null,
  }: {
    labels: string[];
    apply: (edited: Edited<unknown>) => void;
    onclose: () => void;
    /** Číslo údaje (1–5), jehož pole dostane kurzor. */
    focus?: number | null;
  } = $props();

  let values = $state(Array.from({ length: 5 }, (_, i) => labels[i] ?? ""));
  let error = $state("");

  let closing = false;
  /** Uložení selhalo: další pokus o zavření okno zavře bez uložení (okno se nesmí zaseknout). */
  let failed = false;
  async function save() {
    if (closing) return;
    if (failed) return onclose();
    closing = true;
    error = "";
    try {
      for (let i = 0; i < 5; i++) {
        if (values[i].trim() !== (labels[i] ?? "").trim()) {
          apply(await invoke<Edited<unknown>>("set_custom_label", { index: i + 1, label: values[i] }));
        }
      }
      onclose();
    } catch (e) {
      error = errorText(e);
      failed = true;
    } finally {
      closing = false;
    }
  }

  function autofocus(node: HTMLInputElement, i: number) {
    if (focus === i + 1 || (focus === null && i === 0)) node.focus();
  }
</script>

<Modal title={tx().title} onclose={save}>
  <p class="hint">{tx().hint}</p>
  <div class="grid">
    {#each values as _, i}
      <label for="custom-label-{i + 1}">{tx().customField(i + 1)}</label>
      <input
        id="custom-label-{i + 1}"
        bind:value={values[i]}
        placeholder={tx().unnamed}
        use:autofocus={i}
        onkeydown={(e) => e.key === "Enter" && save()}
      />
    {/each}
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    <button class="primary" onclick={save}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .hint { margin: 0 0 0.75rem; color: var(--muted); font-size: 0.85rem; max-width: 28rem; }
  .grid { display: grid; grid-template-columns: auto 1fr; gap: 0.4rem 0.75rem; align-items: center; }
  label { color: var(--muted); font-size: 0.9rem; }
  .error { color: var(--danger); }
</style>
