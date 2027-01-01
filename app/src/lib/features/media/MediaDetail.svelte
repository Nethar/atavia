<script lang="ts">
  import { announceDeleted } from "$lib/deleted.svelte";
  import { tx as closingTx } from "$lib/features/closing/texts";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import { tx } from "./texts";
  import { t } from "$lib/i18n";
  // Detail fotky, dokumentu nebo souboru: náhled, název, rok, komentář, osoby,
  // uložení na disk, otevření, přepojení chybějícího souboru a smazání.
  import { ask } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import PersonChip from "$lib/PersonChip.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import type { Edited, PersonSummary } from "$lib/types";
  import MediaThumb from "./MediaThumb.svelte";
  import MediaPlayer from "./MediaPlayer.svelte";
  import ImageViewer from "./ImageViewer.svelte";
  import FaceTagger from "../faces/FaceTagger.svelte";
  import { tx as faceTx } from "../faces/texts";
  import { emptyRecord, openRecord, sourcesState } from "../sources/state.svelte";
  import { tx as sourcesTx } from "../sources/texts";
  import {
    api,
    caption,
    errorText,
    fileName,
    imageUrl,
    isAudio,
    isVideo,
    isViewable,
    kindLabel,
    pickFiles,
    pickSavePath,
    personsLabel,
    sizeLabel,
    type MediaDetail,
  } from "./api";

  let {
    id,
    ids = [],
    person = null,
    people,
    onchanged,
    onerror,
    onselect,
    onclose,
  }: {
    id: number;
    /** Sousední média pro listování šipkami. */
    ids?: number[];
    /** Osoba, u které se detail otevřel (nabídne „Odebrat od osoby“). */
    person?: { id: number; name: string } | null;
    people: PersonSummary[];
    onchanged: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
    onselect?: (person: number) => void;
    /** Dostane soubor, u kterého se listování šipkami skončilo. */
    onclose: (last: number) => void;
  } = $props();

  let current = $state(untrack(() => id));
  let detail = $state<MediaDetail | null>(null);
  let form = $state({ kind: "photo", title: "", year: "", comment: "" });
  let version = $state(0);
  let assigning = $state(false);
  let assignTo = $state<number | null>(null);
  let tagging = $state(false);
  /** „+ Pramen“: okno nového zápisu s touto fotkou; nabídne údaje osob, které jsou na ní. */
  function cite() {
    const ids = person ? [person.id] : (detail?.persons ?? []).slice(0, 4).map((p) => p.id);
    openRecord({ record: { ...emptyRecord(), images: [current] }, isNew: true, people: ids });
  }
  /** Vestavěný prohlížeč fotky přes celé okno. */
  let viewing = $state(false);
  /** Okno programu soubor neumí přehrát (formát, chybějící kodek). */
  let unplayable = $state(false);
  $effect(() => {
    void current;
    void version;
    unplayable = false;
  });

  /** Načte detail; rozepsané změny ve formuláři ponechá, pokud `reset` není true. */
  async function load(reset = false) {
    try {
      const keep = !reset && dirty;
      detail = await api.detail(current);
      const m = detail.item;
      if (!keep) form = { kind: m.kind, title: m.title, year: m.year, comment: m.comment };
    } catch (e) {
      onerror(errorText(e));
      onclose(current);
    }
  }
  $effect(() => {
    void current;
    load(true);
  });
  // po uložení zápisu z pramene se počet zápisů u fotky změní
  $effect(() => {
    if (!sourcesState.record) untrack(() => detail && load());
  });

  const dirty = $derived(
    !!detail &&
      (form.kind !== detail.item.kind ||
        form.title !== detail.item.title ||
        form.year !== detail.item.year ||
        form.comment !== detail.item.comment),
  );
  const index = $derived(ids.indexOf(current));

  /** Provede úpravu a načte detail znovu. */
  async function run<T>(action: () => Promise<Edited<T>>): Promise<T | undefined> {
    try {
      const edited = await trackSave(() => ({ title: detail ? caption(detail.item) : closingTx().media, lines: [] }), action);
      onchanged(edited as Edited<unknown>);
      version++;
      return edited.value;
    } catch (e) {
      onerror(errorText(e));
      return undefined;
    }
  }

  async function saveForm(): Promise<boolean> {
    if (!dirty) return true;
    const ok = (await run(() => api.update(current, $state.snapshot(form)))) !== undefined;
    if (ok) await load(true);
    return ok;
  }

  async function go(delta: number) {
    const next = ids[index + delta];
    if (next === undefined) return;
    // listovat jde vždy; neuloženou změnu vysvětlí chybová hláška (formulář se načte znovu)
    await saveForm();
    current = next;
  }

  // Rozepsaný název, rok a komentář se uloží při zavření okna (Zavřít, křížek, Esc,
  // klik mimo okno) i při listování šipkami; vrátit jde tlačítkem Zpět.
  let closing = false;
  async function close() {
    if (closing) return;
    closing = true;
    try {
      // okno se zavře vždy, i když se změna uložit nedala (chybu ukáže hláška)
      await saveForm();
      onclose(current);
    } finally {
      closing = false;
    }
  }

  async function saveToDisk() {
    if (!detail) return;
    const m = detail.item;
    const path = await pickSavePath(m.title || fileName(m.linked_path ?? "soubor"), m.file_type);
    if (!path) return;
    try {
      await api.save(current, path);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function openExternally() {
    try {
      await api.open(current);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  async function relink() {
    const [path] = await pickFiles(false, false);
    if (!path) return;
    const fix = await run(() => api.relink(current, path));
    await load();
    if (fix) {
      const yes = await ask(
        tx().relinkAsk(fix.found, fix.from, fix.to),
        { title: tx().relinkTitle, okLabel: tx().replace, cancelLabel: t().common.no },
      );
      if (yes) await run(() => api.replacePaths(fix.from, fix.to));
    }
  }

  async function embed() {
    await run(() => api.embed([current]));
    await load();
  }

  async function assign() {
    if (assignTo === null) return;
    const to = assignTo;
    await run(() => api.assign([current], [to]));
    assigning = false;
    assignTo = null;
    await load();
  }

  async function unassign(personId: number) {
    await run(() => api.unassign(current, personId));
    if (person && personId === person.id) onclose(current);
    else await load();
  }

  async function remove() {
    if (!detail) return;
    const what = caption(detail.item);
    const removed = await run(async () => {
      const edited = await api.remove([current]);
      announceDeleted(what, edited);
      return edited;
    });
    if (removed !== undefined) onclose(current);
  }
</script>

<svelte:window
  onkeydown={(e) => {
    const target = e.target as HTMLElement;
    if (tagging || viewing || !!sourcesState.record || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) return;
    if (e.key === "ArrowLeft") go(-1);
    if (e.key === "ArrowRight") go(1);
  }}
/>

<Modal title={detail ? caption(detail.item) : tx().detailFallback} onclose={close} wide>
  {#if detail}
    {@const m = detail.item}
    <div class="layout">
      <div class="preview">
        {#if (isAudio(m) || isVideo(m)) && !unplayable}
          {#key `${current}-${version}`}
            <MediaPlayer url={imageUrl(current, version)} video={isVideo(m)} onerror={() => (unplayable = true)} />
          {/key}
        {:else}
          <button class="image" onclick={() => (isViewable(m) ? (viewing = true) : openExternally())} title={isViewable(m) ? tx().zoom : tx().openExternal}>
            <MediaThumb item={m} {version} fit="contain" />
          </button>
          {#if unplayable}
            <p class="muted small">{tx().cannotPlay}</p>
          {/if}
        {/if}
        {#if ids.length > 1}
          <div class="nav">
            <button onclick={() => go(-1)} disabled={index <= 0} title={tx().previous}>‹</button>
            <span class="muted small">{index + 1} / {ids.length}</span>
            <button onclick={() => go(1)} disabled={index >= ids.length - 1} title={tx().next}>›</button>
          </div>
        {/if}
        <div class="buttons">
          <button onclick={openExternally} disabled={m.missing}>{tx().open}</button>
          <button onclick={saveToDisk} disabled={m.missing}>{tx().saveToDisk}</button>
          {#if isViewable(m)}
            <button onclick={() => (tagging = true)} title={faceTx().openTitle}>{faceTx().open}</button>
          {/if}
          <button onclick={cite} title={sourcesTx().citeImageTitle}>{sourcesTx().citeImage}</button>
        </div>
      </div>
      <div class="fields">
        <label>{tx().kind}
          <select bind:value={form.kind}>
            {#each ["photo", "document", "file", ...(m.kind === "portrait" ? ["portrait"] : [])] as k}
              <option value={k}>{kindLabel(k)}</option>
            {/each}
          </select>
        </label>
        <label>{tx().name} <input bind:value={form.title} /></label>
        <label>{tx().year} <input bind:value={form.year} class="year" /></label>
        <label>{tx().comment} <textarea rows="4" bind:value={form.comment}></textarea></label>

        <div class="info small">
          <span>{m.file_type.toUpperCase() || tx().file}{m.size !== null ? `, ${sizeLabel(m.size)}` : ""}</span>
          {#if m.embedded}
            <span class="muted">{tx().embedded}</span>
          {:else}
            <span class="path" class:missing={m.missing} title={m.linked_path ?? ""}>
              {m.missing ? tx().missingPath : tx().linkPath}{m.linked_path}
            </span>
            <span class="row">
              <button onclick={relink}>{m.missing ? tx().findFile : tx().changePath}</button>
              {#if !m.missing}
                <button onclick={embed} title={tx().embedTitle}>{tx().embed}</button>
              {/if}
            </span>
          {/if}
        </div>

        <div class="persons">
          <div class="label">{tx().personsN(detail.persons.length)}</div>
          <div class="chips">
            {#each detail.persons as p (p.id)}
              <PersonChip
                person={p}
                onselect={(pid) => {
                  onselect?.(pid);
                  close();
                }}
                onremove={() => unassign(p.id)}
                removeTitle={tx().removeFromThis}
              />
            {/each}
          </div>
          {#if detail.portraits.length}
            <div class="label">{tx().portraitOf(detail.portraits.map((p) => p.name).join(", "))}</div>
          {/if}
          {#if m.citations}
            <div class="label">{tx().citationTag(m.citations)}</div>
          {/if}
          {#if assigning}
            <div class="assign">
              <PersonPicker {people} exclude={detail.persons.map((p) => p.id)} bind:selected={assignTo} onpick={assign} />
              <div class="row">
                <button onclick={() => (assigning = false)}>{t().common.cancel}</button>
                <button class="primary" onclick={assign} disabled={assignTo === null}>{tx().assign}</button>
              </div>
            </div>
          {:else}
            <button class="link" onclick={() => (assigning = true)}>{tx().assignAnother}</button>
          {/if}
        </div>
      </div>
    </div>
  {/if}
  {#snippet footer()}
    <button class="danger" onclick={remove}>{tx().deleteAll}</button>
    {#if person && detail?.persons.some((p) => p.id === person.id)}
      <button onclick={() => unassign(person.id)}>{tx().removeFrom(person.name)}</button>
    {/if}
    <span style="flex: 1"></span>
    <button class="primary" onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

{#if viewing}
  <ImageViewer
    id={current}
    {ids}
    {version}
    {onerror}
    onclose={async (last) => {
      viewing = false;
      // okno fotky pak ukáže fotku, na které prohlížení skončilo
      if (last !== current && (await saveForm())) current = last;
    }}
  />
{/if}

{#if tagging && detail}
  <FaceTagger
    media={current}
    caption={caption(detail.item)}
    {version}
    linked={detail.persons}
    {people}
    onchanged={(edited) => {
      onchanged(edited);
      load();
    }}
    {onerror}
    onclose={() => (tagging = false)}
  />
{/if}

<style>
  .layout { display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr); gap: 1.25rem; }
  .preview { display: flex; flex-direction: column; gap: 0.5rem; }
  .image {
    padding: 0; height: 22rem; overflow: hidden; border-radius: 0.4rem; background: #0001; cursor: zoom-in;
  }
  .nav { display: flex; justify-content: center; align-items: center; gap: 0.75rem; }
  .buttons, .row { display: flex; gap: 0.4rem; flex-wrap: wrap; }
  .fields { display: flex; flex-direction: column; gap: 0.6rem; }
  label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
  .year { width: 6rem; }
  textarea { resize: vertical; }
  .info { display: flex; flex-direction: column; gap: 0.3rem; }
  .path { word-break: break-all; color: var(--muted); }
  .path.missing { color: var(--danger); }
  .label { font-size: 0.85rem; color: var(--muted); margin: 0.3rem 0; }
  .label::first-letter { text-transform: uppercase; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .assign { display: flex; flex-direction: column; gap: 0.4rem; margin-top: 0.4rem; }
  .assign .row { justify-content: flex-end; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0.3rem 0; text-align: left; }
  .danger { color: var(--danger); }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  @media (max-width: 40rem) { .layout { grid-template-columns: 1fr; } }
</style>
