<script lang="ts">
  // Okno pro nový pramen (z formuláře osoby). Vrátí číslo založeného pramene.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import type { Edited, UiError } from "$lib/types";
  import SourceForm from "./SourceForm.svelte";
  import { emptySource, reloadSources } from "./state.svelte";
  import { tx } from "./texts";
  import { errorText } from "$lib/util";

  let {
    oncreated,
    onclose,
    initial = null,
  }: {
    oncreated: (id: number) => void;
    onclose: () => void;
    /** Předvyplněný název a signatura (z prvního řádku přepisu). */
    initial?: { title: string; call_number: string } | null;
  } = $props();

  let data = $state({ ...emptySource(), ...untrack(() => initial ?? {}) });
  let error = $state("");
  let busy = $state(false);

  async function save() {
    busy = true;
    error = "";
    try {
      const edited = await invoke<Edited<number>>("source_create", { data: $state.snapshot(data) });
      await reloadSources();
      oncreated(edited.value);
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={tx().add} {onclose}>
  <SourceForm bind:data />
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
    <button class="primary" disabled={busy || !data.title.trim()} onclick={save}>{tx().save}</button>
  {/snippet}
</Modal>

<style>
  .error { color: var(--danger); margin: 0.5rem 0 0; }
</style>
