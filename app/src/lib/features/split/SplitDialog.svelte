<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Oddělení rodokmenu: nový rodokmen jen z vybraných osob. Původní rodokmen se nemění.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { switchTree } from "$lib/leave";
  import type { TreeOverview } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { errorText } from "../search/api";
  import PeopleSelection from "../bulk/PeopleSelection.svelte";
  import CutoffPanel from "./CutoffPanel.svelte";
  import { chooseTreeFile } from "$lib/treeFile";

  let { app, onclose }: FeatureProps = $props();
  // na začátku vybraná osoba z hlavního okna
  const start = untrack(() => app.selected);
  let selected = $state<Set<number>>(new Set(start !== null ? [start] : []));
  let error = $state("");

  async function split() {
    error = "";
    const saveTo = await chooseTreeFile("split", tx().fileName(app.tree?.name ?? ""), app.tree?.path ?? null);
    if (!saveTo) return;
    try {
      const tree = await switchTree(() => invoke<TreeOverview>("extract_tree", { ids: [...selected], saveTo }));
      app.showTree(tree);
      app.notify(tx().done);
      onclose();
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<Modal title={tx().title} {onclose} keepOnLeave huge>
  <p class="muted small intro">{tx().intro}</p>
  <div class="cols">
    <div class="pick"><PeopleSelection people={app.people} bind:selected onerror={(m) => (error = m)} /></div>
    <CutoffPanel people={app.people} bind:selected onerror={(m) => (error = m)} />
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
    <button class="primary" disabled={!selected.size} onclick={split}>{tx().create(selected.size)}</button>
  {/snippet}
</Modal>

<style>
  .intro { margin: 0 0 0.7rem; }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 1.25rem; }
  /* seznam využije výšku okna, aby se neposouvalo okno i seznam */
  .pick :global(ul) { height: clamp(14rem, 90vh - 23rem, 27rem); }
  @media (max-width: 52rem) {
    .cols { grid-template-columns: minmax(0, 1fr); }
    .pick :global(ul) { height: 14rem; }
  }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error { color: var(--danger); }
</style>
