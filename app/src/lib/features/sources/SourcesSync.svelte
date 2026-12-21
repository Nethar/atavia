<script lang="ts">
  // Na pozadí drží seznam pramenů a osob aktuální podle otevřeného rodokmenu.
  import type { BackgroundProps } from "../types";
  import { reloadSources, sourcesState } from "./state.svelte";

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

  /** Okno otevřené z úprav osoby musí být nad nimi: přesune se na konec stránky. */
  function toBody(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }
</script>

<!-- správa pramenů otevřená tlačítkem 🗂 u pramene (z karty nebo úprav osoby) -->
{#if sourcesState.manage !== null}
  {#key sourcesState.manage}
    <div class="manage" use:toBody>
      {#await import("./SourcesDialog.svelte") then { default: SourcesDialog }}
        <SourcesDialog {app} initial={sourcesState.manage} onclose={() => (sourcesState.manage = null)} />
      {/await}
    </div>
  {/key}
{/if}

<style>
  .manage { display: contents; }
</style>
