<script lang="ts">
  import { t } from "$lib/i18n";
  // Přidání příbuzného: nová osoba, nebo výběr osoby, která už v rodokmenu je.
  import Modal from "./Modal.svelte";
  import PersonEditor from "./PersonEditor.svelte";
  import PersonPicker from "./PersonPicker.svelte";
  import KinDialog from "./KinDialog.svelte";
  import { tx as relationTx } from "./features/relationship/texts";
  import type { LinkCheck, PersonData, PersonSummary, RelativeSource, Warning } from "./types";

  let {
    title,
    initial,
    people,
    exclude,
    customLabels,
    check,
    checkLink,
    livedLongAgo,
    onselect,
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
    checkLink?: (other: number) => Promise<LinkCheck>;
    /** Je nová osoba podle dat příbuzných tak stará, že už nežije? (předvyplnění „žijící“) */
    livedLongAgo: () => Promise<boolean>;
    /** Přechod na osobu z okna se vztahem. */
    onselect: (id: number) => void;
    onsave: (source: RelativeSource) => void;
    onclose: () => void;
  } = $props();

  let mode = $state<"new" | "existing">("new");
  // svelte-ignore state_referenced_locally
  let data = $state<PersonData>($state.snapshot(initial) as PersonData);
  let selected = $state<number | null>(null);

  const OK: LinkCheck = { warnings: [], cycle: null };
  let link = $state<LinkCheck>(OK);
  /** Okno se vztahem dvojice, kvůli které osobu připojit nejde. */
  let relation = $state<[number, number] | null>(null);

  const canSave = $derived(mode === "new" || (selected !== null && !link.cycle));

  // Dvojklik osobu rovnou připojí, jen když u ní kontrola nic nenašla; jinak ukáže upozornění.
  async function pick(other: number) {
    selected = other;
    const found = checkLink ? await checkLink(other).catch(() => OK) : OK;
    if (found.warnings.length) link = found;
    else save();
  }
  $effect(() => {
    const other = selected;
    link = OK;
    if (mode !== "existing" || other === null || !checkLink) return;
    let current = true;
    checkLink(other).then((found) => current && (link = found)).catch(() => {});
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
    {#if link.warnings.length}
      <div class="warnings">
        <ul>
          {#each link.warnings as w}<li>⚠ {w}</li>{/each}
        </ul>
        {#if link.cycle}<button onclick={() => (relation = link.cycle)}>{relationTx().show}</button>{/if}
      </div>
    {/if}
    <PersonPicker {people} {exclude} bind:selected onpick={pick} />
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.cancel}</button>
    <button class="primary" onclick={save} disabled={!canSave}>{t().common.add}</button>
  {/snippet}
</Modal>
{/if}

{#if relation}
  <KinDialog
    person={{ id: relation[0] }}
    initialOther={relation[1]}
    {people}
    tab="relation"
    onselect={(id) => {
      onselect(id);
      onclose();
    }}
    onclose={() => (relation = null)}
  />
{/if}

<style>
  .warnings { display: flex; align-items: center; gap: 0.75rem; margin: 0 0 0.75rem; padding: 0.5rem 0.75rem; border-radius: var(--radius); background: var(--danger-bg); color: var(--danger-ink); }
  .warnings ul { flex: 1; margin: 0; padding: 0; list-style: none; }
  .warnings button { flex: none; }
  .tabs { display: flex; gap: 0.25rem; margin-bottom: 1rem; }
  .tabs button.on { background: color-mix(in srgb, var(--accent) 18%, var(--panel)); border-color: var(--accent); }
</style>
