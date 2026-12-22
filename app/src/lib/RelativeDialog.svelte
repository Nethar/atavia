<script lang="ts">
  import { t } from "$lib/i18n";
  // Přidání příbuzného: nová osoba, nebo výběr osoby, která už v rodokmenu je.
  import Modal from "./Modal.svelte";
  import PersonEditor from "./PersonEditor.svelte";
  import PersonPicker from "./PersonPicker.svelte";
  import type { PersonData, PersonSummary, RelativeSource, Warning } from "./types";

  let {
    title,
    initial,
    people,
    exclude,
    customLabels,
    check,
    checkLink,
    livedLongAgo,
    onsave,
    onclose,
  }: {
    title: string;
    initial: PersonData;
    people: PersonSummary[];
    exclude: number[];
    customLabels: string[];
    check?: (data: PersonData) => Promise<Warning[]>;
    /** Kontrola připojení osoby z rodokmenu (časové rozpory, zacyklení), jako v Ancestry 1. */
    checkLink?: (other: number) => Promise<string[]>;
    /** Je nová osoba podle dat příbuzných tak stará, že už nežije? (předvyplnění „žijící“) */
    livedLongAgo: () => Promise<boolean>;
    onsave: (source: RelativeSource) => void;
    onclose: () => void;
  } = $props();

  let mode = $state<"new" | "existing">("new");
  // svelte-ignore state_referenced_locally
  let data = $state<PersonData>($state.snapshot(initial) as PersonData);
  let selected = $state<number | null>(null);

  const canSave = $derived(mode === "new" || selected !== null);

  let linkWarnings = $state<string[]>([]);

  // Dvojklik osobu rovnou připojí, jen když u ní kontrola nic nenašla; jinak ukáže upozornění.
  async function pick(other: number) {
    selected = other;
    const w = checkLink ? await checkLink(other).catch(() => []) : [];
    if (w.length) linkWarnings = w;
    else save();
  }
  $effect(() => {
    const other = selected;
    linkWarnings = [];
    if (mode !== "existing" || other === null || !checkLink) return;
    let current = true;
    checkLink(other).then((w) => current && (linkWarnings = w)).catch(() => {});
    return () => (current = false);
  });
  // Rozepsaná nová osoba se zavřením okna bez dotazu neztratí.
  let start = "";
  // Okno se ukáže až s odhadem „žijící“ (pár milisekund), aby zaškrtnutí nepřeblikávalo.
  let longAgo = $state<boolean | null>(null);
  // svelte-ignore state_referenced_locally
  livedLongAgo()
    .catch(() => false)
    .then((v) => {
      longAgo = v;
      setTimeout(() => (start = JSON.stringify($state.snapshot(data))));
    });
  const dirty = () => mode === "new" && !!start && JSON.stringify($state.snapshot(data)) !== start;

  function save() {
    if (mode === "new") onsave({ new: $state.snapshot(data) as PersonData });
    else if (selected !== null) onsave({ existing: selected });
  }
</script>

{#if longAgo !== null}
<Modal {title} {onclose} {dirty} wide={mode === "new"}>
  <div class="tabs">
    <button class:on={mode === "new"} onclick={() => (mode = "new")}>{t().editor.newPerson}</button>
    <button class:on={mode === "existing"} onclick={() => (mode = "existing")}>{t().editor.existingPerson}</button>
  </div>
  {#if mode === "new"}
    <PersonEditor bind:data {customLabels} {check} compact relativeLongAgo={longAgo} />
  {:else}
    {#if linkWarnings.length}
      <ul class="warnings">
        {#each linkWarnings as w}<li>⚠ {w}</li>{/each}
      </ul>
    {/if}
    <PersonPicker {people} {exclude} bind:selected onpick={pick} />
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.cancel}</button>
    <button class="primary" onclick={save} disabled={!canSave}>{t().common.add}</button>
  {/snippet}
</Modal>
{/if}

<style>
  .warnings { margin: 0 0 0.75rem; padding: 0.5rem 0.75rem; list-style: none; border-radius: var(--radius); background: var(--danger-bg); color: var(--danger-ink); }
  .tabs { display: flex; gap: 0.25rem; margin-bottom: 1rem; }
  .tabs button.on { background: color-mix(in srgb, var(--accent) 18%, var(--panel)); border-color: var(--accent); }
</style>
