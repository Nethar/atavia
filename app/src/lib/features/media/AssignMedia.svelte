<script lang="ts">
  import { tx } from "./texts";
  import { t } from "$lib/i18n";
  // Přiřazení už vložených fotek a souborů osobě (v Ancestry 1 „Přiřadit vloženou“).
  import Modal from "$lib/Modal.svelte";
  import MediaThumb from "./MediaThumb.svelte";
  import { api, caption, errorText, kindLabel, personsLabel, type MediaItem } from "./api";

  let {
    personName,
    exclude,
    onassign,
    onclose,
  }: {
    personName: string;
    /** Média, která osoba už má. */
    exclude: number[];
    onassign: (ids: number[]) => Promise<boolean>;
    onclose: () => void;
  } = $props();

  let all = $state<MediaItem[] | null>(null);
  let error = $state("");
  let query = $state("");
  let kind = $state("");
  let chosen = $state<number[]>([]);

  $effect(() => {
    api.all().then(
      (items) => (all = items.filter((m) => !exclude.includes(m.id))),
      (e) => (error = errorText(e)),
    );
  });

  function fold(s: string): string {
    return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  }

  const list = $derived(
    (all ?? []).filter(
      (m) =>
        (!kind || m.kind === kind) &&
        (!query.trim() || fold(`${m.title} ${m.year} ${m.comment}`).includes(fold(query.trim()))),
    ),
  );

  function toggle(id: number) {
    chosen = chosen.includes(id) ? chosen.filter((x) => x !== id) : [...chosen, id];
  }
</script>

<Modal title={tx().assignTitle(personName)} {onclose} wide>
  <div class="filter">
    <!-- svelte-ignore a11y_autofocus -->
    <input type="search" bind:value={query} placeholder={tx().assignSearch} autofocus />
    <select bind:value={kind} aria-label={tx().kind}>
      <option value="">{tx().all}</option>
      {#each ["photo", "document", "file", "portrait"] as k}<option value={k}>{kindLabel(k)}</option>{/each}
    </select>
  </div>
  {#if error}
    <p class="error">{error}</p>
  {:else if all === null}
    <p class="muted">{tx().loading}</p>
  {:else if !list.length}
    <p class="muted">{all.length ? tx().nothingMatches : tx().assignEmpty}</p>
  {:else}
    <div class="grid">
      {#each list as m (m.id)}
        <button class="tile" class:on={chosen.includes(m.id)} onclick={() => toggle(m.id)} aria-pressed={chosen.includes(m.id)}>
          <span class="thumb"><MediaThumb item={m} preview /></span>
          <span class="name">{caption(m)}</span>
          <span class="muted tiny">{m.persons ? personsLabel(m.persons) : tx().noPerson}</span>
        </button>
      {/each}
    </div>
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.cancel}</button>
    <button
      class="primary"
      disabled={!chosen.length}
      onclick={async () => {
        if (await onassign(chosen)) onclose();
      }}>{chosen.length > 1 ? tx().assignN(chosen.length) : tx().assign}</button
    >
  {/snippet}
</Modal>

<style>
  .filter { display: flex; gap: 0.5rem; margin-bottom: 0.75rem; }
  .filter input { flex: 1; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(8.5rem, 1fr)); gap: 0.6rem; max-height: 60vh; overflow-y: auto; }
  .tile { display: flex; flex-direction: column; gap: 0.25rem; padding: 0.3rem; text-align: left; font-size: 0.8rem; }
  .tile.on { border-color: var(--accent); box-shadow: 0 0 0 2px var(--accent); }
  .thumb { display: block; aspect-ratio: 4 / 3; overflow: hidden; border-radius: 0.25rem; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .muted { color: var(--muted); }
  .tiny { font-size: 0.75rem; }
  .error { color: var(--danger); }
</style>
