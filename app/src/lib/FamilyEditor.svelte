<script lang="ts">
  import { t } from "$lib/i18n";
  // Úprava svazku: druh (manželství, partneři, rozvod) a jeho události.
  // Jako ostatní okna s úpravami se ukládá samo při zavření (Zavřít, křížek, Esc,
  // klik mimo okno); změnu jde vrátit tlačítkem Zpět.
  import EventsEditor from "./EventsEditor.svelte";
  import Modal from "./Modal.svelte";
  import { emptyEvent, eventData } from "./edit";
  import { createQuietCheck } from "./quietCheck.svelte";
  import { FAMILY_EVENT_KINDS, UNION_KINDS, unionLabel } from "./labels";
  import { invoke } from "@tauri-apps/api/core";
  import type { EventData, Union, Warning } from "./types";

  let {
    union,
    onsave,
    onclose,
  }: {
    union: Union;
    /** Uloží změny a okno zavře; při chybě (vrací false) zůstane otevřené. */
    onsave: (kind: string, events: EventData[]) => Promise<boolean> | boolean;
    onclose: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let kind = $state(union.kind);
  // svelte-ignore state_referenced_locally
  let events = $state<EventData[]>(
    union.events.length ? union.events.map(eventData) : [emptyEvent("marriage")],
  );

  // svelte-ignore state_referenced_locally
  const start = JSON.stringify({ kind, events: $state.snapshot(events) });
  const dirty = () => JSON.stringify({ kind, events: $state.snapshot(events) }) !== start;

  let closing = false;
  async function close() {
    if (closing) return;
    if (!dirty()) return onclose();
    closing = true;
    try {
      await onsave(kind, $state.snapshot(events) as EventData[]);
    } finally {
      closing = false;
    }
  }

  const quiet = createQuietCheck(
    () => $state.snapshot(events) as EventData[],
    (e) => invoke<Warning[]>("check_family", { family: union.family_id, events: e }),
  );
</script>

<Modal title={t().editor.union} onclose={close} wide>
  <label class="kind">
    {t().editor.unionKind}
    <select bind:value={kind}>
      {#each UNION_KINDS as k}<option value={k}>{unionLabel(k)}</option>{/each}
    </select>
  </label>
  <div use:quiet.watch><EventsEditor bind:events kinds={FAMILY_EVENT_KINDS} warnings={quiet.warnings} /></div>
  {#snippet footer()}
    <button class="primary" onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .kind { display: flex; gap: 0.75rem; align-items: center; margin-bottom: 1rem; }
</style>
