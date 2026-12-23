<script lang="ts">
  // Okno pro nový pramen nebo úpravu vybraného pramene (z formuláře osoby, odkaz „upravit“
  // u pramene události). Nový pramen jde uložit, jakmile je cokoli vyplněné; bez názvu
  // ho Atavia složí z rozsahu nebo signatury. Vrátí číslo pramene.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import type { Edited } from "$lib/types";
  import SourceForm from "./SourceForm.svelte";
  import { emptySource, reloadSources, sourceById, sourceData, type SourceData } from "./state.svelte";
  import { tx } from "./texts";
  import { anythingFilled, fallbackTitle } from "./titleSync";
  import { errorText } from "$lib/util";

  let {
    oncreated = () => {},
    onclose,
    initial = null,
    id = null,
    withPage = false,
    eventKind,
  }: {
    /** `page`: strana z řádku vloženého do názvu (jen s `withPage`). */
    oncreated?: (id: number, page: string) => void;
    onclose: () => void;
    /** Předvyplněný název a signatura (z prvního řádku přepisu) nebo archiv a signatura (z názvu snímku). */
    initial?: Partial<SourceData> | null;
    /** Upravovaný pramen (jinak se zakládá nový). */
    id?: number | null;
    /** Zakládá se k zápisu, který má políčko Strana. */
    withPage?: boolean;
    /** Událost, ke které se pramen zakládá. */
    eventKind?: string;
  } = $props();

  function start(): SourceData {
    const existing = id !== null ? sourceById(id) : undefined;
    if (existing) return sourceData(existing);
    return { ...emptySource(), ...(initial ?? {}) };
  }
  let data = $state(untrack(start));
  let error = $state("");
  let busy = $state(false);
  let page = "";

  async function save() {
    busy = true;
    error = "";
    try {
      const snapshot = $state.snapshot(data) as SourceData;
      snapshot.title = fallbackTitle(snapshot, tx().kindShort, tx().registerWord, tx().volumeOf, tx().signShort, tx().untitled);
      if (id !== null) {
        await invoke<Edited<null>>("source_update", { id, data: snapshot });
        await reloadSources();
        oncreated(id, page);
      } else {
        const edited = await invoke<Edited<number>>("source_create", { data: snapshot });
        await reloadSources();
        oncreated(edited.value, page);
      }
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={id !== null ? tx().editSourceTitle : tx().add} {onclose}>
  <SourceForm bind:data {eventKind} onexisting={id === null ? (found) => { oncreated(found, page); onclose(); } : undefined} onpage={withPage ? (p) => (page = p) : undefined} />
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
    <button class="primary" disabled={busy || !anythingFilled(data)} onclick={save}>{tx().save}</button>
  {/snippet}
</Modal>

<style>
  .error { color: var(--danger); margin: 0.5rem 0 0; }
</style>
