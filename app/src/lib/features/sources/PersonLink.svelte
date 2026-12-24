<script lang="ts">
  // Propojení kmotra, svědka … s osobou rodokmenu (u doplňujícího údaje události).
  import Modal from "$lib/Modal.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import type { EventDetail } from "$lib/types";
  import { personName, sourcesState } from "./state.svelte";
  import { tx } from "./texts";

  let { detail = $bindable(), exclude = [] }: { detail: EventDetail; exclude?: number[] } = $props();

  let picking = $state(false);
  let selected: number | null = $state(null);

  function link() {
    if (selected === null) return;
    detail.person = selected;
    if (!detail.value.trim()) detail.value = personName(selected);
    picking = false;
  }
</script>

{#if detail.person}
  <span class="linked" title={personName(detail.person)}>
    ↗ {personName(detail.person)}
    <button class="icon" title={tx().unlink} onclick={() => (detail.person = null)}>✕</button>
  </span>
{:else}
  <!-- tabulátor jde z políčka rovnou do dalšího -->
  <button class="icon" tabindex="-1" title={tx().linkPerson} onclick={() => ((selected = null), (picking = true))}>🔗</button>
{/if}

{#if picking}
  <Modal title={tx().linkTitle} onclose={() => (picking = false)}>
    <PersonPicker people={sourcesState.people} {exclude} bind:selected onpick={link} />
    {#snippet footer()}
      <button onclick={() => (picking = false)}>{tx().cancel}</button>
      <button class="primary" disabled={selected === null} onclick={link}>{tx().link}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .linked { display: inline-flex; align-items: center; gap: 0.1rem; font-size: 0.85rem; color: var(--accent); white-space: nowrap; max-width: 12rem; overflow: hidden; text-overflow: ellipsis; }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
</style>
