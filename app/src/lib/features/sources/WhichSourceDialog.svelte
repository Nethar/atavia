<script lang="ts">
  // „Ke kterému prameni snímek patří?“: snímek, z jehož názvu se kniha nepoznala (třeba
  // vyfocená obrazovka). Nic není předvybrané, pramen určí uživatel nebo založí nový.
  import Modal from "$lib/Modal.svelte";
  import NewSourceDialog from "./NewSourceDialog.svelte";
  import SourceSelect from "./SourceSelect.svelte";
  import type { EventQuery } from "./state.svelte";
  import { tx } from "./texts";

  let {
    paths,
    event = null,
    onpick,
    onclose,
  }: {
    paths: string[];
    event?: EventQuery | null;
    onpick: (source: number) => void;
    onclose: () => void;
  } = $props();

  let source: number | null = $state(null);
  let creating = $state(false);
  const names = $derived(paths.map((p) => p.split(/[\\/]/).at(-1) ?? p));

  function attach() {
    if (source === null) return;
    onpick(source);
    onclose();
  }
</script>

<Modal title={tx().whichSourceTitle(paths.length)} {onclose}>
  <p class="intro">{tx().whichSourceIntro(paths.length)}</p>
  <ul>{#each names as name, i (i)}<li>{name}</li>{/each}</ul>
  <div class="row">
    <SourceSelect value={source} {event} onpick={(id) => (source = id)} onnew={() => (creating = true)} />
    <button onclick={() => (creating = true)}>{tx().newSource}</button>
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
    <button class="primary" disabled={source === null} onclick={attach}>{tx().whichSourceAttach}</button>
  {/snippet}
</Modal>

{#if creating}
  <NewSourceDialog oncreated={(id) => (source = id)} onclose={() => (creating = false)} />
{/if}

<style>
  .intro { margin: 0 0 0.4rem; max-width: 34rem; }
  ul { margin: 0 0 0.8rem; padding-left: 1.2rem; color: var(--muted); font-size: 0.85rem; overflow-wrap: anywhere; }
  .row { display: flex; gap: 0.5rem; align-items: center; }
  .row button { flex: none; }
</style>
