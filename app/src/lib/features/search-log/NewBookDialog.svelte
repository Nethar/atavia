<script lang="ts">
  // Nová kniha do seznamu „Kde už jsem hledal“: stejná políčka jako jinde. Kniha, která už
  // v rodokmenu je, se podruhé nezaloží.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { t } from "$lib/i18n";
  import type { Edited } from "$lib/types";
  import { errorText } from "$lib/util";
  import KnownBookAsk from "../sources/KnownBookAsk.svelte";
  import SourceForm from "../sources/SourceForm.svelte";
  import { BookCheck } from "../sources/knownBook.svelte";
  import { emptySource, newBookFor, reloadSources, scopeOfEntry, toBody, type EventQuery, type SourceData } from "../sources/state.svelte";
  import { tx as sourcesTx } from "../sources/texts";
  import { anythingFilled, composeTitle, fallbackTitle } from "../sources/titleSync";
  import { tx } from "./texts";

  let {
    known,
    event,
    onsave,
    onclose,
  }: {
    /** Co se o knize už ví (napsaný název, vložený řádek). */
    known: Partial<SourceData> | null;
    event: EventQuery;
    /** Číslo knihy a strana z řádku vloženého do názvu. */
    onsave: (id: number, page: string) => void;
    onclose: () => void;
  } = $props();

  const compose = (scope: SourceData["scope"]) => composeTitle(scope, sourcesTx().kindShort, sourcesTx().registerWord, sourcesTx().volumeOf);
  let data = $state<SourceData>(emptySource());
  let guess = $state.raw<Pick<SourceData, "repository" | "scope"> | null>(null);
  let ready = $state(false);
  let page = $state("");
  let error = $state("");
  let busy = $state(false);
  const check = new BookCheck();

  // co není zadané, se předvyplní podle narození osoby a naposledy použité knihy
  onMount(async () => {
    const start = untrack(() => known);
    const preset = await newBookFor(event);
    const scope = start?.scope ?? (start?.title ? ((await scopeOfEntry(start.title, event.kind)) ?? emptySource().scope) : preset.scope);
    const composed = compose(scope);
    data = { ...emptySource(), ...start, scope, title: start?.title && !scope.places.length ? start.title : composed, repository: start?.repository || preset.repository };
    guess = { repository: preset.repository, scope: structuredClone(scope) };
    ready = true;
  });

  async function save() {
    busy = true;
    error = "";
    try {
      const book = $state.snapshot(data) as SourceData;
      book.title = fallbackTitle(book, sourcesTx().kindShort, sourcesTx().registerWord, sourcesTx().volumeOf, sourcesTx().signShort, sourcesTx().untitled);
      const same = await check.settle(book, null);
      if (same === "cancel") return;
      const id = same === "new" ? (await invoke<Edited<number>>("source_create", { data: book })).value : same;
      await reloadSources();
      onsave(id, page);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="window" use:toBody>
  <Modal title={tx().newBook} {onclose}>
    {#if ready}
      <SourceForm bind:data {guess} eventKind={event.kind} onexisting={(id) => onsave(id, page)} onpage={(p) => (page = p)} />
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
    {#snippet footer()}
      <button onclick={onclose}>{t().common.cancel}</button>
      <button class="primary" disabled={busy || !anythingFilled(data)} onclick={save}>{tx().addBook}</button>
    {/snippet}
  </Modal>
</div>
<KnownBookAsk {check} />

<style>
  .window { display: contents; }
  .error { color: var(--danger); margin: 0.5rem 0 0; }
</style>
