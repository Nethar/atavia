<script lang="ts">
  // Úpravy přímo na kartě osoby (jako v Ancestry 1): formulář osoby je rovnou
  // na kartě a každá změna se uloží sama, jakmile uživatel opustí políčko
  // (u zaškrtávátek, výběrů a tlačítek hned). Ukládá se přes update_person,
  // takže změnu jde vrátit tlačítkem Zpět a je v historii změn.
  // Karta tuto součást vytváří znovu pro každou osobu ({#key}), takže
  // rozepsanou změnu při přechodu na jinou osobu uloží onDestroy.
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, untrack } from "svelte";
  import PersonEditor from "$lib/PersonEditor.svelte";
  import { cardToData, emptyEvent } from "$lib/edit";
  import type { Edited, PersonCard, PersonData, UiError, Warning } from "$lib/types";
  import { tx } from "./texts";
  import { errorText } from "$lib/util";

  let {
    card,
    customLabels,
    check,
    sexLock,
    onchanged,
    onerror,
  }: {
    card: PersonCard;
    customLabels: string[];
    check: (data: PersonData) => Promise<Warning[]>;
    sexLock: string | null;
    onchanged: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
  } = $props();

  /** Údaje z karty; narození a úmrtí mají vždy své řádky (prázdné se neukládají). */
  function fromCard(c: PersonCard): PersonData {
    const d = cardToData(c);
    for (const kind of ["death", "birth"]) {
      if (!d.events.some((e) => e.kind === kind)) d.events.unshift(emptyEvent(kind));
    }
    d.events.sort((a, b) => Number(b.kind === "birth") - Number(a.kind === "birth"));
    return d;
  }

  // svelte-ignore state_referenced_locally
  const id = card.person.id;
  // svelte-ignore state_referenced_locally
  let data = $state<PersonData>(fromCard(card));
  let form = $state<HTMLDivElement>();
  /** Údaje naposledy uložené (nebo načtené); jiné údaje ve formuláři = neuložená změna. */
  let saved: string | null = null;
  let status = $state<"saving" | "saved" | null>(null);
  let busy = false;
  let again = false;

  const filled = (s: string | undefined) => !!s?.trim();
  /** Údaje bez prázdných řádků, které uživatel teprve přidal (příčina, svědek, další jméno,
   *  nová událost …). Takový řádek se neukládá, dokud se nevyplní; jinak by ho jádro zahodilo
   *  a znovu načtená karta by ho hned po kliknutí smazala. */
  function compact(d: PersonData): PersonData {
    return {
      ...d,
      names: d.names.filter((n, i) => i === 0 || [n.given, n.surname, n.prefix_title, n.suffix_title].some(filled)),
      attributes: d.attributes.filter((a) => filled(a.value)),
      events: d.events
        .map((e) => ({ ...e, details: e.details.filter((x) => filled(x.value) || x.person) }))
        .filter((e) => e.id !== null || filled(e.date) || filled(e.place) || filled(e.description) || e.details.length || e.citations?.length),
    };
  }
  const json = () => JSON.stringify(compact($state.snapshot(data) as PersonData));
  const dirty = () => saved !== null && json() !== saved;

  /** Výchozí stav až po prvním vykreslení, kdy formulář doplní odvozené údaje (žijící …). */
  function baseline() {
    setTimeout(() => (saved = json()));
  }
  baseline();

  async function save() {
    if (!dirty()) return;
    if (busy) {
      again = true;
      return;
    }
    busy = true;
    status = "saving";
    const sent = json();
    saved = sent;
    try {
      const edited = await invoke<Edited<unknown>>("update_person", { id, data: JSON.parse(sent) });
      status = "saved";
      onchanged(edited);
    } catch (e) {
      status = null;
      onerror(errorText(e));
    } finally {
      busy = false;
      if (again) {
        again = false;
        save();
      }
    }
  }

  /** Píše uživatel do textového pole? Pak se ukládá až po jeho opuštění. */
  function typing(): boolean {
    const el = document.activeElement;
    if (!form || !el || !form.contains(el)) return false;
    if (el instanceof HTMLTextAreaElement) return true;
    return el instanceof HTMLInputElement && !["checkbox", "radio", "button", "file"].includes(el.type);
  }

  // Změny bez opuštění políčka (odebrání řádku, přidání údaje z výběru …) se uloží po chvilce.
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    json();
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (!typing()) save();
    }, 400);
    return () => clearTimeout(timer);
  });

  // Nová podoba karty (po uložení, Zpět, úpravě v jiném okně): bez neuložené změny
  // se formulář naplní znovu, aby měl čísla nových událostí a upravené údaje.
  let first = true;
  $effect(() => {
    const c = card;
    if (first) {
      first = false;
      return;
    }
    untrack(() => {
      if (c.person.id !== id || dirty()) return;
      data = fromCard(c);
      baseline();
    });
  });

  onDestroy(() => {
    clearTimeout(timer);
    // rozepsaná změna při přechodu na jinou osobu
    if (dirty() && !busy) save();
  });
</script>

<!-- change a focusout probublají z políček formuláře: změna se uloží po opuštění políčka -->
<div class="card-editor" bind:this={form} onchange={() => setTimeout(save)} onfocusout={() => setTimeout(save)} aria-label={tx().details} role="group">
  <div class="status" aria-live="polite">
    {#if status === "saving"}{tx().saving}{:else if status === "saved"}✓ {tx().saved}{/if}
  </div>
  <PersonEditor bind:data {customLabels} {check} {sexLock} lockFreezes collapsibleEvents panels onedited={(e) => onchanged(e)} />
</div>

<style>
  .card-editor { position: relative; }
  /* „Ukládá se / Uloženo“ vpravo nahoře v prvním rámečku (Osoba), vedle nadpisu */
  .status { position: absolute; right: 1.25rem; top: 1rem; z-index: 1; font-size: 0.8rem; color: var(--muted); }
</style>
