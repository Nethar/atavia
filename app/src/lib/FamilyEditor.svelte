<script lang="ts">
  import { t } from "$lib/i18n";
  // Úprava svazku: druh (manželství, partneři, rozvod) a jeho události.
  // Jako ostatní okna s úpravami se ukládá samo při zavření (Zavřít, křížek, Esc,
  // klik mimo okno); změnu jde vrátit tlačítkem Zpět.
  import EventsEditor from "./EventsEditor.svelte";
  import Modal from "./Modal.svelte";
  import RecordWindow from "./features/sources/RecordWindow.svelte";
  import { createRecordHost } from "./features/sources/recordHost.svelte";
  import { emptyEvent, eventData } from "./edit";
  import { preparedFields } from "./features/card-edit/prefs.svelte";
  import { prepareDetails, withoutBlanks } from "./eventDetails";
  import { hasWedding, unionKind } from "./features/union-kind/unionKind";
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

  /** Události svazku; pole pro svatbu jsou připravená vždy (nevyplněná se neuloží). */
  function initialEvents(): EventData[] {
    const list = union.events.map(eventData);
    const all = list.some((e) => e.kind === "marriage") ? list : [emptyEvent("marriage"), ...list];
    return preparedFields() ? all.map(prepareDetails) : all;
  }
  let events = $state<EventData[]>(initialEvents());
  const records = createRecordHost({ person: () => null, family: () => union.family_id, name: () => "", events: () => events });

  // svelte-ignore state_referenced_locally
  const hadWedding = hasWedding(union.events.map(eventData));
  /** Druh, který uživatel vybral sám; ten už se podle svatby nemění. */
  let chosen = $state<string | null>(null);
  const kind = $derived(chosen ?? unionKind(union.kind, hadWedding, events));

  /** Co se uloží; prázdná políčka (svědek, kterého nikdo nevyplnil) změnou nejsou. */
  const contents = () => JSON.stringify({ kind, events: withoutBlanks($state.snapshot(events) as EventData[]) });
  // svelte-ignore state_referenced_locally
  const start = contents();
  const dirty = () => contents() !== start;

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
    <select bind:value={() => kind, (v) => (chosen = v)}>
      {#each UNION_KINDS as k}<option value={k}>{unionLabel(k)}</option>{/each}
    </select>
  </label>
  <div use:quiet.watch><EventsEditor bind:events kinds={FAMILY_EVENT_KINDS} warnings={quiet.warnings} /></div>
  {#snippet footer()}
    <button class="primary" onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>
<RecordWindow host={records} />

<style>
  .kind { display: flex; gap: 0.75rem; align-items: center; margin-bottom: 1rem; }
</style>
