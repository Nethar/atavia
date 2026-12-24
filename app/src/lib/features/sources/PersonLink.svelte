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

  /** Políčko, ze kterého se výběr otevřel klávesnicí; po zavření se do něj kurzor vrátí. */
  let from: HTMLElement | null = null;
  function start(e: MouseEvent) {
    from = e.detail === 0 ? (document.activeElement as HTMLElement | null) : null;
    selected = null;
    picking = true;
  }
  function close() {
    picking = false;
    from?.focus();
  }

  function link() {
    if (selected === null) return;
    detail.person = selected;
    if (!detail.value.trim()) detail.value = personName(selected);
    close();
  }
</script>

{#if detail.person}
  <span class="linked" title={personName(detail.person)}>
    ↗ {personName(detail.person)}
    <button class="icon" tabindex="-1" data-side title={tx().unlink} onclick={() => (detail.person = null)}>✕</button>
  </span>
{:else}
  <button class="icon" tabindex="-1" data-side title={tx().linkPerson} onclick={start}>🔗</button>
{/if}

{#if picking}
  <Modal title={tx().linkTitle} onclose={close}>
    <PersonPicker people={sourcesState.people} {exclude} bind:selected onpick={link} />
    {#snippet footer()}
      <button onclick={close}>{tx().cancel}</button>
      <button class="primary" disabled={selected === null} onclick={link}>{tx().link}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .linked { display: inline-flex; align-items: center; gap: 0.1rem; font-size: 0.85rem; color: var(--accent); white-space: nowrap; max-width: 12rem; overflow: hidden; text-overflow: ellipsis; }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
</style>
