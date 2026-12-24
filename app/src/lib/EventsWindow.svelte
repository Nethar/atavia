<script lang="ts">
  import { t } from "$lib/i18n";
  // Události osoby v okně nad stromem: stejný seznam jako oddíl Události na kartě, rozbalený na
  // tom, kam se kliklo. Jako ostatní okna s úpravami se ukládá samo při zavření; nevyplněná
  // událost se nezakládá.
  import EventsEditor from "./EventsEditor.svelte";
  import Modal from "./Modal.svelte";
  import RecordWindow from "./features/sources/RecordWindow.svelte";
  import { createRecordHost } from "./features/sources/recordHost.svelte";
  import { withoutBlanks } from "./eventDetails";
  import { cardForm } from "./cardForm";
  import { createQuietCheck } from "./quietCheck.svelte";
  import { PERSON_EVENT_KINDS, displayName } from "./labels";
  import { PERIOD_KINDS } from "./features/person-fields/periods";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import type { PersonCard, PersonData, Warning } from "./types";

  let {
    card,
    kinds,
    onsave,
    onclose,
  }: {
    card: PersonCard;
    /** Druhy událostí, které budou rozbalené. */
    kinds: string[];
    onsave: (data: PersonData) => Promise<boolean>;
    onclose: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let data = $state<PersonData>(cardForm(card));
  const name = $derived(displayName(card.person));
  const records = createRecordHost({
    person: () => card.person.id,
    family: () => null,
    name: () => name,
    events: () => data.events,
    general: () => data.citations ?? [],
    setGeneral: (list) => (data.citations = list),
  });

  /** Co se uloží; prázdná políčka změnou nejsou. */
  function contents(): string {
    const d = $state.snapshot(data) as PersonData;
    return JSON.stringify({ ...d, events: withoutBlanks(d.events) });
  }
  // svelte-ignore state_referenced_locally
  const start = contents();
  let closing = false;
  async function close() {
    if (closing) return;
    if (contents() === start) return onclose();
    closing = true;
    try {
      await onsave($state.snapshot(data) as PersonData);
    } finally {
      closing = false;
    }
  }

  // u osoby s mnoha událostmi může být úmrtí až pod okrajem okna
  let list = $state<HTMLDivElement>();
  onMount(() => list?.querySelector(".event:not(.summary)")?.scrollIntoView({ block: "nearest" }));

  const quiet = createQuietCheck(
    () => $state.snapshot(data) as PersonData,
    (d) => invoke<Warning[]>("check_person", { id: card.person.id, data: d, anchor: null, relative: null }),
  );
</script>

<Modal title={`${t().editor.events}: ${name || t().common.noName}`} onclose={close} wide>
  <div bind:this={list} use:quiet.watch data-events-window>
    <EventsEditor bind:events={data.events} kinds={PERSON_EVENT_KINDS} exclude={PERIOD_KINDS} opened={kinds} collapsible warnings={quiet.warnings} living={data.living} />
  </div>
  {#snippet footer()}
    <button class="primary" onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>
<RecordWindow host={records} />
