<script lang="ts">
  // Úpravy přímo na kartě osoby (jako v Ancestry 1): formulář osoby je rovnou
  // na kartě a každá změna se uloží sama, jakmile uživatel opustí políčko
  // (u zaškrtávátek, výběrů a tlačítek hned). Ukládá se přes update_person,
  // takže změnu jde vrátit tlačítkem Zpět a je v historii změn.
  // Karta tuto součást vytváří znovu pro každou osobu ({#key}), takže
  // rozepsanou změnu při přechodu na jinou osobu uloží onDestroy.
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, tick, untrack } from "svelte";
  import PersonEditor from "$lib/PersonEditor.svelte";
  import { cardForm } from "$lib/cardForm";
  import { keepBlankEvents, keepBlankRows, keepDetailRows, withoutBlanks } from "$lib/eventDetails";
  import { datedOrder, keepOrder, lifeOrder } from "$lib/eventOrder";
  import { SINGLE_EVENT_KINDS } from "$lib/labels";
  import { PERIOD_KINDS } from "$lib/features/person-fields/periods";
  import type { Edited, PersonCard, PersonData, UiError, Warning } from "$lib/types";
  import { preparedFields } from "./prefs.svelte";
  import { tx } from "./texts";
  import { errorText } from "$lib/util";
  import { canSave, onLeave, treeEpoch } from "$lib/leave";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import { personChange } from "$lib/features/closing/person";
  import type { SlotAction } from "./slots";

  let {
    card,
    customLabels,
    usesRegistry,
    check,
    sexLock,
    root,
    slot,
    onchanged,
    onerror,
  }: {
    card: PersonCard;
    customLabels: string[];
    usesRegistry: boolean;
    check: (data: PersonData) => Promise<Warning[]>;
    sexLock: string | null;
    /** Celá karta: oddíly formuláře jsou v jejích sloupcích, ne uvnitř této součásti. */
    root: HTMLElement | undefined;
    /** Umístí oddíl formuláře do sloupce karty. */
    slot: SlotAction;
    onchanged: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  const id = card.person.id;
  // svelte-ignore state_referenced_locally
  let data = $state<PersonData>(cardForm(card));
  let form = $state<HTMLDivElement>();
  /** Údaje naposledy uložené (nebo načtené); jiné údaje ve formuláři = neuložená změna. */
  let saved: string | null = null;
  let status = $state<"saving" | "saved" | null>(null);
  let busy = false;
  let again = false;
  /** Rodokmen, ve kterém se osoba upravuje (po výměně rodokmenu se už neukládá). */
  const epoch = treeEpoch();
  /** Běžící uložení (čeká na něj zavření a výměna rodokmenu). */
  let running: Promise<void> | null = null;

  const filled = (s: string | undefined) => !!s?.trim();
  const emptyName = (n: PersonData["names"][number], i: number) => i > 0 && ![n.given, n.surname, n.prefix_title, n.suffix_title].some(filled);
  const emptyAttribute = (a: PersonData["attributes"][number]) => !filled(a.value);
  /** Údaje bez prázdných řádků, které uživatel teprve přidal (příčina, svědek, další jméno,
   *  nová událost …). Takový řádek se neukládá, dokud se nevyplní; jinak by ho jádro zahodilo
   *  a znovu načtená karta by ho hned po kliknutí smazala. */
  function compact(d: PersonData): PersonData {
    return {
      ...d,
      names: d.names.filter((n, i) => !emptyName(n, i)),
      attributes: d.attributes.filter((a) => !emptyAttribute(a)),
      events: withoutBlanks(d.events),
    };
  }
  const json = () => JSON.stringify(compact($state.snapshot(data) as PersonData));
  const manual: readonly string[] = PERIOD_KINDS;
  /** Podoba pro porovnání: samotné zařazení události podle data není změna k uložení
   *  (jádro řadí při načtení stejně), jinak by po sbalení přibyl prázdný krok Zpět. */
  function contents(text: string): string {
    const d = JSON.parse(text) as PersonData;
    const dated = (e: { kind: string }) => datedOrder(e.kind) && !manual.includes(e.kind);
    return JSON.stringify([{ ...d, events: d.events.filter((e) => !dated(e)) }, d.events.filter(dated).map((e) => JSON.stringify(e)).sort()]);
  }
  /** Údaje zpět z podoby pro porovnání (na pořadí událostí nezáleží). */
  function parsed(text: string): PersonData {
    const [d, dated] = JSON.parse(text) as [PersonData, string[]];
    return { ...d, events: [...d.events, ...dated.map((e) => JSON.parse(e))] };
  }
  const current = () => contents(json());
  const dirty = () => saved !== null && current() !== saved;

  /** Výchozí stav až po prvním vykreslení, kdy formulář doplní odvozené údaje (žijící …). */
  function baseline() {
    setTimeout(() => (saved = current()));
  }
  baseline();

  function save(): Promise<void> {
    if (!dirty() || !canSave(epoch)) return running ?? Promise.resolve();
    if (busy) {
      again = true;
      return running ?? Promise.resolve();
    }
    running = send().finally(() => (running = null));
    return running;
  }

  async function send() {
    busy = true;
    status = "saving";
    const sent = json();
    const before = saved;
    const own = contents(sent);
    saved = own;
    try {
      const edited = await trackSave(
        () => personChange(card.person, before && parsed(before), JSON.parse(sent)),
        () => invoke<Edited<unknown>>("update_person", { id, data: JSON.parse(sent) }),
      );
      status = "saved";
      onchanged(edited);
    } catch (e) {
      status = null;
      // neuložená změna zůstane rozepsaná a zkusí se znovu (po opuštění políčka)
      if (saved === own) saved = before;
      onerror(errorText(e));
    } finally {
      busy = false;
      if (again) {
        again = false;
        if (dirty() && canSave(epoch)) await send();
      }
    }
  }

  /** Patří prvek k formuláři osoby (oddíl ve sloupci, nebo okno otevřené z formuláře)? */
  const inForm = (el: EventTarget | null) => el instanceof Element && (!!form?.contains(el) || (!!root?.contains(el) && !!el.closest("[data-pane]")));

  // change a focusout probublají z políček formuláře: změna se uloží po opuštění políčka
  $effect(() => {
    const node = root;
    if (!node) return;
    const left = (e: Event) => {
      if (inForm(e.target)) setTimeout(save);
    };
    node.addEventListener("change", left);
    node.addEventListener("focusout", left);
    return () => {
      node.removeEventListener("change", left);
      node.removeEventListener("focusout", left);
    };
  });

  /** Píše uživatel do textového pole? Pak se ukládá až po jeho opuštění. */
  function typing(): boolean {
    const el = document.activeElement;
    if (!inForm(el)) return false;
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
  // svelte-ignore state_referenced_locally
  let loaded = card;
  $effect(() => {
    const c = card;
    preparedFields(); // přepnutí v Nastavení se ukáže hned
    if (first) {
      first = false;
      return;
    }
    untrack(() => {
      // během ukládání je to ještě karta před ním (rozepsaná událost by v ní chyběla); po něm přijde nová
      if (c.person.id !== id || busy || dirty()) return;
      const next = cardForm(c);
      const shown = $state.snapshot(data) as PersonData;
      next.events = keepOrder(keepDetailRows(next.events, shown.events), shown.events, manual);
      // jen u nově načtené karty; po přepnutí v Nastavení mají nepotřebná připravená políčka zmizet
      if (c !== loaded) {
        next.events = lifeOrder(keepBlankEvents(next.events, shown.events, SINGLE_EVENT_KINDS));
        next.names = keepBlankRows(next.names, shown.names, emptyName, () => true);
        next.attributes = keepBlankRows(next.attributes, shown.attributes, emptyAttribute, (a, b) => a.kind === b.kind);
      }
      loaded = c;
      data = next;
      // hned po promítnutí do formuláře: změna, kterou uživatel stihne těsně po uložení,
      // by se s odloženým výchozím stavem brala jako uložená a ztratila by se
      tick().then(() => (saved = current()));
    });
  });

  // před zavřením nebo výměnou rodokmenu a před koncem programu
  const offLeave = onLeave(() => {
    clearTimeout(timer);
    return save();
  });

  onDestroy(() => {
    offLeave();
    clearTimeout(timer);
    // rozepsaná změna při přechodu na jinou osobu (běží-li uložení, pošle se po něm)
    save();
  });
</script>

<div class="host" bind:this={form}>
  <PersonEditor bind:data {customLabels} {usesRegistry} {check} {sexLock} lockFreezes collapsibleEvents panels={{ root, slot, status: saveStatus }} onedited={(e) => onchanged(e)} />
</div>
{#snippet saveStatus()}
  <div class="status" aria-live="polite">
    {#if status === "saving"}{tx().saving}{:else if status === "saved"}✓ {tx().saved}{/if}
  </div>
{/snippet}

<style>
  .host { display: contents; }
  /* „Ukládá se / Uloženo“ vpravo nahoře v rámečku Osoba, vedle nadpisu */
  .status { position: absolute; right: 1.25rem; top: 1rem; z-index: 1; font-size: 0.8rem; color: var(--muted); }
</style>
