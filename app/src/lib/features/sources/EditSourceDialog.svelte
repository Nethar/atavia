<script lang="ts">
  // Úprava pramene vybraného v okně „Zápis z pramene“ (odkaz „upravit“). Změna platí pro
  // všechny jeho zápisy; prázdný název Atavia složí z rozsahu nebo signatury.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import type { Edited } from "$lib/types";
  import SourceForm from "./SourceForm.svelte";
  import { emptySource, reloadSources, sourceById, sourceData, type SourceData } from "./state.svelte";
  import { tx } from "./texts";
  import { anythingFilled, fallbackTitle } from "./titleSync";
  import { errorText } from "$lib/util";

  let { id, onclose }: { id: number; onclose: () => void } = $props();

  function start(): SourceData {
    const existing = sourceById(id);
    return existing ? sourceData(existing) : emptySource();
  }
  let data = $state(untrack(start));
  let error = $state("");
  let busy = $state(false);
  const records = untrack(() => sourceById(id)?.records ?? 0);

  async function save() {
    busy = true;
    error = "";
    try {
      const snapshot = $state.snapshot(data) as SourceData;
      snapshot.title = fallbackTitle(snapshot, tx().kindShort, tx().registerWord, tx().volumeOf, tx().signShort, tx().untitled);
      await invoke<Edited<null>>("source_update", { id, data: snapshot });
      await reloadSources();
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={tx().editSourceTitle} {onclose}>
  <p class="shared">{tx().editShared(records)}</p>
  <SourceForm bind:data />
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
    <button class="primary" disabled={busy || !anythingFilled(data)} onclick={save}>{tx().save}</button>
  {/snippet}
</Modal>

<style>
  .shared { margin: 0 0 0.6rem; font-size: 0.85rem; color: var(--muted); }
  .error { color: var(--danger); margin: 0.5rem 0 0; }
</style>
