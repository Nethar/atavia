<script lang="ts">
  // Správa pramenů: seznam s hledáním, úprava, sloučení duplicit, smazání
  // a přehled, kde je pramen citovaný.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/Modal.svelte";
  import { eventLabel } from "$lib/labels";
  import type { Edited, UiError } from "$lib/types";
  import { announceDeleted } from "$lib/deleted.svelte";
  import ConfirmButton from "../groups/ConfirmButton.svelte";
  import type { FeatureProps } from "../types";
  import SourceForm from "./SourceForm.svelte";
  import CitationImages from "./CitationImages.svelte";
  import {
    emptySource,
    isEmptyScope,
    reloadSources,
    scopeText,
    safeUrl,
    sourceLabel,
    sourcesState,
    type SourceData,
    type SourceInfo,
    type SourceUse,
  } from "./state.svelte";
  import { anythingFilled, fallbackTitle } from "./titleSync";
  import { tx } from "./texts";
  import RegistryDialog from "./RegistryDialog.svelte";
  import { errorText } from "$lib/util";

  let { app, onclose, initial = null }: FeatureProps & { initial?: number | null } = $props();

  let query = $state("");
  /** Kolik osob má poznámku Matriky z Ancestry 1 (nabídka převodu). */
  let registryNotes = $state(0);
  let converting = $state(false);
  $effect(() => {
    void app.version;
    invoke<number>("registry_note_count").then((n) => (registryNotes = n)).catch(() => {});
  });
  // svelte-ignore state_referenced_locally
  let selectedId: number | null = $state(initial);
  /** Rozpracovaný formulář: nový pramen (id null) nebo úprava vybraného. */
  let form: { id: number | null; data: SourceData } | null = $state(null);
  let mergeInto: number | null = $state(null);
  let uses: SourceUse[] = $state([]);
  let error = $state("");

  const selected = $derived(sourcesState.list.find((s) => s.id === selectedId) ?? null);

  function fold(s: string): string {
    return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  }

  const shown = $derived.by(() => {
    const q = fold(query.trim());
    if (!q) return sourcesState.list;
    return sourcesState.list.filter((s) =>
      fold([s.title, s.author, s.repository, s.call_number, s.note, ...s.scope.places].join(" ")).includes(q),
    );
  });

  const repositories = $derived([...new Set(sourcesState.list.map((s) => s.repository).filter(Boolean))].sort());

  $effect(() => {
    const id = selectedId;
    void app.version;
    uses = [];
    if (id !== null) invoke<SourceUse[]>("source_uses", { id }).then((u) => (uses = u)).catch(() => {});
  });

  /** Zápisy pramene: sdílený zápis u více údajů je jedna položka se seznamem údajů. */
  const records = $derived.by(() => {
    const groups = new Map<string, SourceUse[]>();
    for (const u of uses) {
      const key = u.share !== null ? `s${u.share}` : `c${u.citation}`;
      const g = groups.get(key);
      if (g) g.push(u);
      else groups.set(key, [u]);
    }
    return [...groups.values()];
  });

  async function detach(u: SourceUse) {
    await run("citation_detach", { id: u.citation });
  }

  /** `deleted`: co se mazáním ztratí (ukáže se v oznámení s tlačítkem Zpět). */
  async function run<T>(cmd: string, args: Record<string, unknown>, deleted?: string): Promise<T | undefined> {
    error = "";
    try {
      const edited = await invoke<Edited<T>>(cmd, args);
      app.applyEdited(edited);
      if (deleted) announceDeleted(deleted, edited);
      await reloadSources();
      return edited.value;
    } catch (e) {
      error = errorText(e);
      return undefined;
    }
  }

  /** Úprava pramene se uloží sama, když uživatel formulář opustí (Hotovo, jiný pramen,
   *  zavření okna). Nový pramen se zakládá tlačítkem Přidat. Vrací false při chybě. */
  async function save(): Promise<boolean> {
    if (!form) return true;
    const data = $state.snapshot(form.data);
    // bez názvu ho Atavia složí z rozsahu nebo signatury
    if (anythingFilled(data)) data.title = fallbackTitle(data, tx().kindShort, tx().registerWord, tx().signShort, tx().untitled);
    if (form.id !== null) {
      const old = sourcesState.list.find((s) => s.id === form!.id);
      const { id: _id, citations: _c, inferred: _i, last_page: _p, ...before } = old ? $state.snapshot(old) : ({} as SourceInfo);
      if (old && JSON.stringify(before) === JSON.stringify(data)) {
        form = null;
        return true;
      }
      if (!anythingFilled(data)) {
        error = tx().titleRequired;
        return false;
      }
    }
    if (form.id === null) {
      const id = await run<number>("source_create", { data });
      if (id !== undefined) {
        selectedId = id;
        form = null;
      }
    } else {
      await run("source_update", { id: form.id, data });
      if (!error) form = null;
    }
    return !error;
  }

  /** Opuštění rozepsané úpravy: uloží ji; nový rozepsaný pramen zahodí. */
  async function leaveForm(): Promise<boolean> {
    if (form?.id === null) {
      form = null;
      return true;
    }
    return save();
  }

  /** Opuštění úpravy při zavření nebo přepnutí: okno se nikdy nezasekne. Úpravu, kterou nejde
   *  uložit (třeba bez názvu), zahodí a oznámí, co se neuložilo. */
  async function leaveOrDrop() {
    if (await leaveForm()) return;
    app.notify(tx().notSaved(error));
    error = "";
    form = null;
  }

  let closing = false;
  async function close() {
    if (closing) return;
    closing = true;
    try {
      await leaveOrDrop();
      onclose();
    } finally {
      closing = false;
    }
  }

  async function remove(s: SourceInfo) {
    await run("source_delete", { id: s.id }, sourceLabel(s));
    if (!error) selectedId = null;
  }

  async function merge(s: SourceInfo) {
    if (mergeInto === null) return;
    const into = mergeInto;
    await run("source_merge", { into, other: s.id });
    if (!error) {
      selectedId = into;
      mergeInto = null;
    }
  }

  function startEdit(s: SourceInfo) {
    const { id: _id, citations: _c, inferred: _i, last_page: _p, ...data } = $state.snapshot(s);
    form = { id: s.id, data };
  }
</script>

<Modal title={tx().title} onclose={close} wide>
  <datalist id="source-repos">{#each repositories as r}<option value={r}></option>{/each}</datalist>
  <div class="layout">
    <div class="list">
      <input type="search" bind:value={query} placeholder={tx().search} />
      <ul>
        {#each shown as s (s.id)}
          <li>
            <button class:active={s.id === selectedId} onclick={async () => { await leaveOrDrop(); selectedId = s.id; mergeInto = null; }}>
              <span class="title">{s.title}</span>
              <span class="muted">{[s.repository, s.call_number].filter(Boolean).join(", ")}{#if s.repository || s.call_number} · {/if}{tx().recordsUsed(s.records, s.citations)}</span>
            </button>
          </li>
        {:else}
          <li class="muted empty">{sourcesState.list.length ? tx().noMatch : tx().none}</li>
        {/each}
      </ul>
      <button onclick={async () => { await leaveOrDrop(); form = { id: null, data: emptySource() }; selectedId = null; }}>+ {tx().add}</button>
      {#if registryNotes}
        <button class="registry" title={tx().regOpenTitle} onclick={async () => { await leaveOrDrop(); converting = true; }}>{tx().regOpen}</button>
      {/if}
    </div>

    <div class="detail">
      {#if form}
        <SourceForm bind:data={form.data} onexisting={form.id === null ? (id) => { form = null; selectedId = id; } : undefined} inferred={form.id === null ? null : (sourcesState.list.find((s) => s.id === form!.id)?.inferred ?? null)} />
        <div class="actions">
          {#if form.id === null}
            <button onclick={() => (form = null)}>{tx().cancel}</button>
            <button class="primary" disabled={!anythingFilled(form.data)} onclick={save}>{t().common.add}</button>
          {:else}
            <button class="primary" onclick={save}>{tx().done}</button>
          {/if}
        </div>
      {:else if selected}
        <h3>{selected.title}</h3>
        <dl>
          {#if selected.author}<dt>{tx().author}</dt><dd>{selected.author}</dd>{/if}
          {#if selected.repository}<dt>{tx().repository}</dt><dd>{selected.repository}</dd>{/if}
          {#if selected.call_number}<dt>{tx().callNumber}</dt><dd>{selected.call_number}</dd>{/if}
          {#if selected.url}
            {@const url = safeUrl(selected.url)}
            <dt>{tx().url}</dt>
            <dd>{#if url}<button class="link" title={tx().openLink} onclick={() => openUrl(url).catch((e) => app.error(String(e)))}>{selected.url}</button>{:else}{selected.url}{/if}</dd>
          {/if}
          {#if selected.note}<dt>{tx().note}</dt><dd class="note">{selected.note}</dd>{/if}
          {#if !isEmptyScope(selected.scope)}
            <dt>{tx().scopeLegend}</dt><dd>{scopeText(selected.scope)}</dd>
          {:else if !isEmptyScope(selected.inferred)}
            <dt>{tx().scopeLegend}</dt><dd class="muted-dd">{tx().fromCitations(scopeText(selected.inferred))}</dd>
          {/if}
        </dl>
        <div class="actions">
          <button onclick={() => startEdit(selected)}>{tx().edit}</button>
          <button onclick={() => remove(selected)}>{tx().delete}</button>
        </div>
        {#if sourcesState.list.length > 1}
          <div class="merge">
            <select bind:value={mergeInto} title={tx().mergeHint}>
              <option value={null}>{tx().merge}</option>
              {#each sourcesState.list.filter((s) => s.id !== selected.id) as s (s.id)}<option value={s.id}>{sourceLabel(s)}</option>{/each}
            </select>
            {#if mergeInto !== null}
              <ConfirmButton label={tx().mergeConfirm} question={tx().mergeHint} onconfirm={() => merge(selected)} />
            {/if}
          </div>
        {/if}
        <h4>{tx().uses}</h4>
        {#if uses.length}
          <ul class="uses">
            {#each records as rec, i (i)}
              {@const head = rec[0]}
              <li class="record">
                <span class="record-head">
                  <strong>{head.page || tx().noPage}</strong>
                  {#if rec.length > 1}<span class="muted">🔗 {tx().sharedRecord(rec.length)}</span>{/if}
                </span>
                <CitationImages images={head.images} onerror={(m) => app.error(m)} />
                {#if head.note.trim()}<span class="use-note">{head.note.trim().split("\n")[0]}</span>{/if}
                <ul class="where">
                  {#each rec as u (u.citation)}
                    <li>
                      {#each u.people as p, j (p.id)}{#if j}, {/if}<button class="link" onclick={() => (app.go(p.id), close())}>{p.name}</button>{/each}
                      – {[u.event_kind ? eventLabel(u.event_kind) : tx().personGeneral, u.date].filter(Boolean).join(" ")}
                      {#if rec.length > 1}<button class="link detach" title={tx().detachTitle} onclick={() => detach(u)}>{tx().detach}</button>{/if}
                    </li>
                  {/each}
                </ul>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="muted">{tx().usesNone}</p>
        {/if}
      {/if}
      {#if error}<p class="error">{error}</p>{/if}
    </div>
  </div>
  {#snippet footer()}
    <button onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

{#if converting}<RegistryDialog {app} onclose={() => (converting = false)} />{/if}

<style>
  .layout { display: grid; grid-template-columns: minmax(14rem, 1fr) 1.4fr; gap: 1rem; min-height: 22rem; }
  .list { display: flex; flex-direction: column; gap: 0.5rem; min-width: 0; }
  ul { list-style: none; margin: 0; padding: 0; overflow-y: auto; max-height: 55vh; }
  .list li button { width: 100%; text-align: left; border: none; background: transparent; padding: 0.35rem 0.5rem; border-radius: 0.35rem; display: flex; flex-direction: column; }
  .list li button.active { background: var(--accent-bg, rgb(0 0 0 / 0.07)); }
  .title { font-weight: 500; }
  .muted { color: var(--muted); font-size: 0.85rem; }
  .empty { padding: 0.5rem; }
  .detail { min-width: 0; }
  h3 { margin: 0 0 0.5rem; }
  h4 { margin: 1rem 0 0.3rem; font-size: 0.95rem; }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.2rem 0.8rem; margin: 0; }
  dt { color: var(--muted); }
  dd { margin: 0; overflow-wrap: anywhere; }
  .note { white-space: pre-wrap; }
  .actions, .merge { display: flex; gap: 0.5rem; margin-top: 0.75rem; align-items: center; flex-wrap: wrap; }
  .merge select { max-width: 100%; }
  .record { border-top: 1px solid var(--border, rgb(0 0 0 / 0.1)); padding-top: 0.4rem !important; }
  .record-head { display: flex; gap: 0.6rem; align-items: baseline; }
  .where { list-style: none; margin: 0.15rem 0 0.3rem; padding-left: 0.8rem; }
  .where li { display: block !important; padding: 0.05rem 0 !important; }
  .detach { margin-left: 0.4rem; font-size: 0.85em; }
  .uses li { padding: 0.2rem 0; display: flex; flex-direction: column; gap: 0.1rem; }
  .use-note { font-size: 0.82rem; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .muted-dd { color: var(--muted); }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; text-align: left; }
  .error { color: var(--danger); }
</style>
