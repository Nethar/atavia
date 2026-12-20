<script lang="ts">
  // Obrázek z fotek (výřez z matriky, rodný list …) jako pramen: vybrat osobu, její událost
  // (narození, křest, sňatek, úmrtí …) nebo osobu obecně, pramen a stranu. Otevírá se
  // tlačítkem „+ Pramen“ v detailu fotky.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import { eventLabel } from "$lib/labels";
  import type { Edited, PersonCard, PersonRef, PersonSummary, UiError } from "$lib/types";
  import { imageUrl } from "../media/api";
  import NewSourceDialog from "./NewSourceDialog.svelte";
  import { reloadSources, sourceLabel, sourcesState } from "./state.svelte";
  import { tx } from "./texts";
  import { errorText } from "$lib/util";

  let {
    media,
    persons,
    person = null,
    people,
    onchanged,
    onclose,
  }: {
    media: number;
    /** Osoby přiřazené k fotce (nabídnou se jako první). */
    persons: PersonRef[];
    /** Osoba, u které se detail fotky otevřel. */
    person?: { id: number } | null;
    people: PersonSummary[];
    onchanged: (edited: Edited<unknown>) => void;
    onclose: () => void;
  } = $props();

  let who = $state<number | null>(untrack(() => person?.id ?? persons[0]?.id ?? null));
  /** Výběr jiné osoby než přiřazené k fotce. */
  let picking = $state(untrack(() => persons.length === 0));
  let card = $state<PersonCard | null>(null);
  /** Číslo události; "" = osoba obecně. */
  let target = $state("");
  let source = $state<number | null>(untrack(() => sourcesState.list[0]?.id ?? null));
  let page = $state("");
  let creating = $state(false);
  let error = $state("");
  let busy = $state(false);

  $effect(() => {
    if (!sourcesState.list.length) reloadSources();
  });

  /** Události osoby i jejích svazků (sňatek …), s datem pro rozlišení. */
  const events = $derived.by(() => {
    if (!card) return [];
    const own = card.events.map((e) => ({ id: e.id, label: [eventLabel(e.kind), e.date].filter(Boolean).join(" ") }));
    const unions = card.unions.flatMap((u) =>
      u.events.map((e) => ({
        id: e.id,
        label: [eventLabel(e.kind), e.date, u.partner ? `(${u.partner.name})` : ""].filter(Boolean).join(" "),
      })),
    );
    return [...own, ...unions];
  });

  $effect(() => {
    const id = who;
    card = null;
    target = "";
    if (id === null) return;
    invoke<PersonCard | null>("person_card", { id })
      .then((c) => {
        if (who !== id) return;
        card = c;
        const first = c?.events[0] ?? c?.unions.flatMap((u) => u.events)[0];
        target = first ? String(first.id) : "";
      })
      .catch(() => (card = null));
  });

  async function save() {
    if (who === null) {
      error = tx().citeNoPerson;
      return;
    }
    if (source === null) return;
    busy = true;
    error = "";
    try {
      const edited = await invoke<Edited<unknown>>("source_cite_media", {
        person: who,
        event: target === "" ? null : Number(target),
        source,
        page,
        media,
      });
      onchanged(edited);
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function pickSource(value: string) {
    if (value === "__new") creating = true;
    else source = Number(value);
  }
</script>

<Modal title={tx().citeTitle} {onclose}>
  <div class="layout">
    <img class="preview" src={imageUrl(media)} alt={tx().imageAlt} onerror={(e) => ((e.currentTarget as HTMLElement).style.display = "none")} />
    <div class="fields">
      <label>{tx().citePerson}
        {#if !picking}
          <select
            value={String(who ?? "")}
            onchange={(e) => {
              const v = e.currentTarget.value;
              if (v === "__other") picking = true;
              else who = Number(v);
            }}
          >
            {#each persons as p (p.id)}<option value={String(p.id)}>{p.name}</option>{/each}
            <option value="__other">{tx().citeOther}</option>
          </select>
        {/if}
      </label>
      {#if picking}
        <div class="picker"><PersonPicker {people} bind:selected={who} /></div>
      {/if}
      <label>{tx().citeEvent}
        <select bind:value={target} disabled={who === null}>
          {#each events as e (e.id)}<option value={String(e.id)}>{e.label}</option>{/each}
          <option value="">{tx().citeGeneral}</option>
        </select>
      </label>
      <label>{tx().citeSource}
        <select value={String(source ?? "")} onchange={(e) => pickSource(e.currentTarget.value)}>
          {#if source === null}<option value="">{tx().choose}</option>{/if}
          {#each sourcesState.list as s (s.id)}<option value={String(s.id)}>{sourceLabel(s)}</option>{/each}
          <option value="__new">{tx().newSource}</option>
        </select>
      </label>
      <label>{tx().citePage} <input bind:value={page} placeholder={tx().page} /></label>
      {#if error}<p class="error">{error}</p>{/if}
    </div>
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
    <button class="primary" disabled={busy || who === null || source === null} onclick={save}>{tx().citeAdd}</button>
  {/snippet}
</Modal>

{#if creating}
  <NewSourceDialog
    oncreated={(id) => (source = id)}
    onclose={() => (creating = false)}
  />
{/if}

<style>
  .layout { display: grid; grid-template-columns: 9rem minmax(0, 1fr); gap: 1rem; align-items: start; min-width: min(32rem, 80vw); }
  .preview { width: 9rem; max-height: 12rem; object-fit: contain; border-radius: 0.3rem; background: #0001; }
  .fields { display: flex; flex-direction: column; gap: 0.6rem; }
  label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
  label select, label input { color: var(--fg, inherit); }
  .picker { max-height: 14rem; overflow: auto; display: flex; flex-direction: column; gap: 0.3rem; }
  .error { color: var(--danger); margin: 0; }
</style>
