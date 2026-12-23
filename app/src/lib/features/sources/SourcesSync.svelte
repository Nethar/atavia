<script lang="ts">
  // Na pozadí drží seznam pramenů a osob aktuální podle otevřeného rodokmenu a ukazuje okno
  // zápisu otevřené mimo úpravy osoby (z karty, Pramenů, Fotek a souborů).
  import { invoke } from "@tauri-apps/api/core";
  import type { Edited } from "$lib/types";
  import type { BackgroundProps } from "../types";
  import RecordDialog, { type RecordResult } from "./RecordDialog.svelte";
  import { reloadSources, sourcesState, toBody } from "./state.svelte";

  let { app }: BackgroundProps = $props();

  $effect(() => {
    sourcesState.people = app.people;
  });

  $effect(() => {
    // načíst znovu po každé úpravě a po otevření jiného rodokmenu
    void app.version;
    if (app.tree) reloadSources();
    else sourcesState.list = [];
  });

  async function save({ record }: RecordResult) {
    // zápis vybraný z rodokmenu se nezakládá znovu, jen se upraví a připojí k dalším údajům
    const id = record.id ?? record.share_with ?? null;
    app.applyEdited(await invoke<Edited<null>>("record_save", { record: { ...record, id } }));
  }
</script>

{#if sourcesState.record}
  {@const r = sourcesState.record}
  {#key r}
    <div class="window" use:toBody>
      <RecordDialog record={r.record} isNew={r.isNew} people={r.people} events={r.events} locked={r.locked} onsave={save} onclose={() => (sourcesState.record = null)} />
    </div>
  {/key}
{/if}

<style>
  .window { display: contents; }
</style>
