<script lang="ts">
  import { weekdayOf } from "./weekday";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import Silhouette from "./Silhouette.svelte";
  import { nameMode, shownSurname } from "./nameDisplay.svelte";
  import { locale, t } from "$lib/i18n";
  // Karta osoby: nahoře rodiče a sourozenci, uprostřed osoba a její údaje,
  // dole partneři a děti. Každý příbuzný je odkaz na svou kartu.
  import SaveTextButton from "./features/person-fields/SaveTextButton.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import SummaryDialog from "./SummaryDialog.svelte";
  import KinDialog from "./KinDialog.svelte";
  import ParentsKin from "./features/parents-kin/ParentsKin.svelte";
  import type { ViewData } from "./viewLayout";
  import FamilyEditor from "./FamilyEditor.svelte";
  import Modal from "./Modal.svelte";
  import PersonChip from "./PersonChip.svelte";
  import PersonEditor from "./PersonEditor.svelte";
  import { feature as mediaFeature } from "./features/media";
  import { requestGallery } from "./features/media/galleryRequest";
  import PersonMedia from "./features/media/PersonMedia.svelte";
  import CardCitations from "./features/sources/CardCitations.svelte";
  import LookIn from "./features/sources/LookIn.svelte";
  import CardRoles from "./features/sources/CardRoles.svelte";
  import { tx as sourcesTx } from "./features/sources/texts";
  import MapPin from "./features/places/MapPin.svelte";
  import VerifyMark from "./features/unverified/VerifyMark.svelte";
  import { treeEpoch } from "./leave";
  import { readOnlyNote, treeFile } from "./readOnly.svelte";
  import { linkify } from "./linkify";
  import RelativeDialog from "./RelativeDialog.svelte";
  import AssignChildrenDialog from "./AssignChildrenDialog.svelte";
  import { editForm } from "./cardForm";
  import { personMenu } from "./personMenu.svelte";
  import { tx as homeTx } from "./features/home-person/texts";
  import ContextMenu, { type MenuItem } from "./ContextMenu.svelte";
  import { addRequest, childSurname as childSurnameOf, familySurname as familySurnameOf, missingOwnParent, ownFatherSpot, relativeRequest } from "./addRelative";
  import { deleteCardPerson } from "./deletePerson";
  import * as scope from "./familyScope";
  import { onDestroy, tick } from "svelte";
  import {
    attributeLabel,
    bySex,
    detailLabel,
    displayName,
    eventLabel,
    headYears,
    lifespan,
    mediaUrl,
    relationLabel,
    secondSurname,
    unionLabel,
  } from "./labels";
  import type {
    CardEvent,
    Edited,
    EventData,
    ParentFamily,
    PersonCard,
    PersonData,
    PersonRef,
    PersonSummary,
    Relative,
    RelativeSource,
    Sex,
    UiError,
    Union,
    Warning,
  } from "./types";
  import { featuresIn } from "./features/registry";
  import CardEditor from "./features/card-edit/CardEditor.svelte";
  import PortraitMenu from "./features/media/PortraitMenu.svelte";
  import { tx as mediaTx } from "./features/media/texts";
  import { CHILD_RELATIONS, tx as parentsTx } from "./features/child-relation/texts";
  import ColumnSplitters from "./features/card-edit/ColumnSplitters.svelte";
  import SectionDrag from "./features/card-edit/SectionDrag.svelte";
  import { Slots } from "./features/card-edit/slots";
  import type { Columns } from "./features/card-edit/sections";
  import { tx as cardTx } from "./features/card-edit/texts";
  import { cardLayout, cardMiniTree, cardSections, cardSectionsMoved, cardYears, inlineCardEditing, resetCardSections, setCardSections } from "./features/card-edit/prefs.svelte";
  import { isDirectAncestor, youngDeathAge } from "./features/marks/marks.svelte";
  import { tx as marksTx } from "./features/marks/texts";
  import type { Feature } from "./features/types";
  import { cardName } from "./features/card-name/state.svelte";
  import { announceDeleted } from "./deleted.svelte";
  import MiniTree from "./features/mini-tree/MiniTree.svelte";
  import { focusOf } from "./features/portrait-focus/focus.svelte";
  import { imageStyle } from "./features/portrait-focus/geometry";
  import SearchList from "./features/search-log/SearchList.svelte";
  import { tx as searchTx } from "./features/search-log/texts";
  import PathBar from "./features/mini-tree/PathBar.svelte";
  import type { Trail } from "./features/mini-tree/trail";

  let {
    card,
    people,
    customLabels,
    usesRegistry,
    onselect,
    onchanged,
    onerror,
    onsaveview,
    onfeature,
    onshowtree,
    ontogglehome,
    pinItem,
    trail,
    home = null,
  }: {
    card: PersonCard;
    people: PersonSummary[];
    customLabels: string[];
    /** Rodokmen používá pole Matriky (viz PersonEditor). */
    usesRegistry: boolean;
    onselect: (id: number) => void;
    /** Po úpravě: nové údaje rodokmenu a případně osoba, na kterou přejít. */
    onchanged: (edited: Edited<unknown>, goTo?: number, near?: number) => void;
    onerror: (message: string) => void;
    onsaveview?: (data: ViewData, name: string) => void;
    /** Otevře samostatnou funkci z nabídky „person“ (viz $lib/features). */
    onfeature?: (f: Feature) => void;
    /** Přepne na strom od této osoby. */
    onshowtree?: () => void;
    /** Historie procházení karet pro pruh s cestou pod záhlavím. */
    trail?: Trail;
    /** Domovská osoba 🏠 (vztah k ní v pruhu s cestou). */
    home?: number | null;
    /** Nastaví osobu jako domovskou, nebo to zruší. */
    ontogglehome?: () => void;
    /** Připnout nebo odepnout osobu (features/pins). */
    pinItem?: MenuItem;
  } = $props();

  let kinTab = $state<"kin" | "relation" | null>(null);
  /** Osoba předvybraná na záložce Vztah k jiné osobě (klik na vztah v pruhu s cestou). */
  let kinOther = $state<number | null>(null);
  /** Vztah mezi rodiči v okně Příbuzní a vztahy (z řádku „Rodiče jsou příbuzní“). */
  let parentsKin = $state<{ father: PersonRef; mother: number } | null>(null);

  // Na kartě jsou tlačítka, kterými se o osobě něco dozvíte (příbuzní, životopis, hledání),
  // v nabídce „⋯ Další“ je to, co se s osobou dá udělat.
  /** Funkce karty, které mají vlastní tlačítko; ostatní jsou v nabídce „⋯ Další“. */
  const MAIN_FEATURES = ["biography", "online-search"];
  /** Funkce z nabídky „⋯ Další“, které patří pod nadpis Tisk a export (v tomto pořadí). */
  const OUTPUT_FEATURES = ["person-form", "video"];
  let more = $state<{ x: number; y: number } | null>(null);
  /** Nabídka „⋯ Další“ (i na pravém tlačítku na jménu): akce s osobou, výstupy a dole smazání. */
  const moreItems = (): MenuItem[] => {
    const item = (f: Feature): MenuItem => ({ label: f.label, action: () => onfeature?.(f) });
    const rest = featuresIn("person", true).filter((f) => !MAIN_FEATURES.includes(f.id));
    return [
      ...(onshowtree ? [{ label: t().personMenu.showTree, action: onshowtree }] : []),
      ...(ontogglehome ? [{ label: home === card.person.id ? homeTx().unset : homeTx().set, action: ontogglehome }] : []),
      ...(pinItem ? [pinItem] : []),
      ...rest.filter((f) => !OUTPUT_FEATURES.includes(f.id)).map(item),
      {
        label: t().card.summary,
        separator: true,
        heading: t().menu.create,
        action: () => (summary = { title: t().card.personSummary, family: null, file: card.person.name }),
      },
      ...OUTPUT_FEATURES.flatMap((id) => rest.filter((f) => f.id === id)).map(item),
      { label: t().card.deletePerson, separator: true, action: deletePerson },
    ];
  };
  function openMore(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    more = { x: r.left, y: r.bottom + 4 };
  }
  function nameMenu(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    more = { x: e.clientX, y: e.clientY };
  }
  /** Údaje osoby se upravují přímo na kartě (jako v Ancestry 1), viz features/card-edit. */
  const inline = $derived(inlineCardEditing());

  /** Karta osoby načtená znovu: těsně po uložení je `card` ještě ta před ním a okno s jejími
   *  údaji by je dalším uložením vrátilo. Null, když se mezitím přešlo na jinou osobu. */
  async function freshCard(): Promise<PersonCard | null> {
    const id = p.id;
    try {
      const now = await invoke<PersonCard | null>("person_card", { id });
      return p.id === id ? now : null;
    } catch (e) {
      onerror((e as UiError).message ?? String(e));
      return null;
    }
  }

  // Otevřené dialogy
  let editing = $state<PersonData | null>(null);
  // Stav formuláře po otevření; zavření okna (Zavřít, křížek, Esc, klik mimo okno)
  // změněné údaje uloží jako jeden krok, který jde vrátit tlačítkem Zpět.
  let editingStart = "";
  async function openEditor() {
    const now = await freshCard();
    if (!now || editing) return;
    editing = editForm(now);
    editingStart = "";
    // až po prvním vykreslení, kdy formulář doplní odvozené údaje (žijící …)
    setTimeout(() => (editingStart = JSON.stringify($state.snapshot(editing))));
  }
  const editingDirty = () => !!editing && !!editingStart && JSON.stringify($state.snapshot(editing)) !== editingStart;
  let adding = $state<{
    relative: Relative;
    title: string;
    initial: PersonData;
    /** Doplnění nebo výměna partnera ve svazku místo nového svazku. */
    union?: { family: number; old: number | null; children: PersonRef[] };
  } | null>(null);
  let assigning = $state<Union | null>(null);
  let editingUnion = $state<Union | null>(null);
  let summary = $state<{ title: string; family: number | null; file: string } | null>(null);

  /** Odkaz pro e-mail, web a telefon (v Ancestry 1 tlačítka Napiš a Otevři). */
  function contactUrl(kind: string, value: string): string | null {
    const v = value.trim();
    if (!v) return null;
    if (kind === "email" && /^[^\s@]+@[^\s@]+$/.test(v)) return `mailto:${v}`;
    if (kind === "web") return /^https?:\/\//i.test(v) ? v : `https://${v}`;
    if (kind === "phone") return `tel:${v.replace(/[^\d+]/g, "")}`;
    return null;
  }
  const mine = $derived(people.find((x) => x.id === card.person.id));
  const filledPct = $derived(mine?.filled ?? null);
  let identEdit = $state<string | null>(null);
  /** Uzamčená osoba (jako v Ancestry 1): vazby a ID nejde měnit, dokud se v úpravách neodemkne. */
  const locked = $derived(card.locked || treeFile.readOnly);
  const lockTitle = $derived(treeFile.readOnly ? readOnlyNote() : card.locked ? t().card.lockedTitle : undefined);
  /** Uloží změněné ID a okno zavře (i křížkem, Esc nebo klikem mimo okno). */
  async function saveIdent() {
    if (identEdit === null) return;
    // okno se zavře vždy; když se ID uložit nedá (už je obsazené …), chyba se ukáže a ID zůstane
    if (identEdit.trim() !== String(mine?.ident ?? "").trim()) await run("set_identifier", { person: p.id, ident: identEdit });
    identEdit = null;
  }

  /** Úprava vazby po případné otázce, komu se týká (zrušená otázka nic nezmění). */
  async function runCall(call: Promise<{ cmd: string; args: Record<string, unknown> } | null>) {
    const c = await call;
    if (c) await run(c.cmd, c.args);
  }

  async function run<T>(cmd: string, args: Record<string, unknown>, goTo?: (v: T) => number | undefined, done?: (edited: Edited<T>) => void) {
    try {
      const edited = await trackSave(
        () => ({ title: displayName(p), lines: [] }),
        () => invoke<Edited<T>>(cmd, args),
      );
      onchanged(edited as Edited<unknown>, goTo?.(edited.value));
      done?.(edited);
      return true;
    } catch (e) {
      onerror((e as UiError).message ?? String(e));
      return false;
    }
  }

  function checkFor(id: number | null, relative: Relative | null) {
    return (data: PersonData) =>
      invoke<Warning[]>("check_person", {
        id,
        data,
        anchor: relative ? p.id : null,
        relative,
      });
  }

  let savingEdit = false;
  async function saveEdit() {
    if (!editing || savingEdit) return;
    if (!editingDirty()) {
      editing = null;
      return;
    }
    savingEdit = true;
    try {
      // okno se zavře vždy (nesmí se zaseknout); neuloženou změnu vysvětlí chybová hláška
      await run("update_person", { id: p.id, data: $state.snapshot(editing) });
      editing = null;
    } finally {
      savingEdit = false;
    }
  }

  async function deletePerson() {
    try {
      await deleteCardPerson(card, (edited, near) => {
        editing = null;
        onchanged(edited, undefined, near);
      });
    } catch (e) {
      onerror((e as UiError).message ?? String(e));
    }
  }

  function startAdd(relative: Relative, title: string, sex: Sex | null, surname = "") {
    if (treeFile.readOnly) {
      onerror(readOnlyNote());
      return;
    }
    // pravidla předvyplnění příjmení z nastavení (features/surname-rules)
    adding = addRequest(relative, title, sex, surname);
  }

  /** Do které rodiny rodičů se rodič přidává (osoba může mít vlastní i adoptivní). */
  const parentOf = (fam: ParentFamily | null): Relative => (fam ? { parent_in: { family: fam.family_id } } : "parent");

  /** Společný vztah k rodičům (nadpis rodiny); když se k otci a k matce liší, je u jejich jmen. */
  const familyRelation = (fam: ParentFamily): string =>
    fam.father && fam.mother
      ? fam.father_relation === fam.mother_relation
        ? fam.father_relation
        : "birth"
      : fam.father
        ? fam.father_relation
        : fam.mother
          ? fam.mother_relation
          : fam.relation;
  /** „otec“, nebo „adoptivní otec“, liší-li se vztah k otci a k matce. */
  function parentNote(fam: ParentFamily, who: "father" | "mother"): string {
    const relation = who === "father" ? fam.father_relation : fam.mother_relation;
    const differs = fam.father && fam.mother && fam.father_relation !== fam.mother_relation;
    return (differs && parentsTx()[who][relation]) || t().card[who];
  }

  /** „adoptivní syn“ u dítěte, kterému osoba z karty není vlastním rodičem; jinak nic. */
  const childNote = (u: Union, child: PersonRef): string =>
    parentsTx().child[u.child_relations[child.id]]?.[child.sex === "Male" ? 0 : child.sex === "Female" ? 1 : 2] ?? "";

  const ownFatherFamily = $derived(ownFatherSpot(card.parents));

  /** Konec nabídky pravého tlačítka u rodiče: vztah dítěte k tomuto rodiči a další rodiče. */
  function parentMenu(fam: ParentFamily, who: "father" | "mother"): MenuItem[] {
    const texts = parentsTx();
    const parent = fam[who]!;
    const current = who === "father" ? fam.father_relation : fam.mother_relation;
    const unverified = who === "father" ? fam.father_unverified : fam.mother_unverified;
    const own = card.parents.find((f) => f.relation === "birth") ?? null;
    const missing = missingOwnParent(own) ?? "Male";
    return [
      ...CHILD_RELATIONS.map((relation, i) => ({
        label: texts.relations[relation],
        separator: i === 0,
        heading: i === 0 ? texts.heading[who] : undefined,
        checked: current === relation,
        disabled: locked,
        action: () => {
          if (relation !== current) run("set_child_relation", { child: p.id, family: fam.family_id, parent: parent.id, relation });
        },
      })),
      {
        label: texts.unverifiedChoice,
        separator: true,
        checked: unverified,
        toggle: true,
        disabled: locked,
        action: () => run("set_parent_unverified", { child: p.id, parent: parent.id, unverified: !unverified }),
      },
      {
        label: `${texts.addOther}…`,
        separator: true,
        disabled: locked,
        action: () => startAdd("other_parents", `${texts.addOther}: ${missing === "Male" ? t().card.father : t().card.mother}`, missing),
      },
    ];
  }

  /** Doplnit partnera do svazku s neznámým partnerem, nebo ho vyměnit (Ancestry 1 „Změň partnera“). */
  function startSetPartner(u: Union) {
    const sex: Sex | null = p.sex === "Male" ? "Female" : p.sex === "Female" ? "Male" : null;
    startAdd("partner", u.partner ? t().card.changePartner : t().card.fillPartner, sex, primary?.surname ?? "");
    adding!.union = { family: u.family_id, old: u.partner?.id ?? null, children: u.children };
  }

  // úkol z nabídky na pravém tlačítku u osoby (seznam osob, příbuzní, výsledky hledání)
  $effect(() => {
    const r = personMenu.request;
    if (!r || r.id !== p.id) return;
    personMenu.request = null;
    if (treeFile.readOnly) {
      onerror(readOnlyNote());
      return;
    }
    if (r.action === "delete") {
      deletePerson();
      return;
    }
    // nová osoba: rovnou psát jméno
    if (r.action === "edit") {
      if (!inline) openEditor();
      else
        tick().then(() =>
          document.querySelector<HTMLInputElement>(".card-editor .name input:not(.title)")?.focus(),
        );
      return;
    }
    const req = relativeRequest(card, r.action);
    if (typeof req === "string") onerror(req);
    else adding = req;
  });

  const familySurname = () => familySurnameOf(card);
  const childSurname = (u: Union | null) => childSurnameOf(card, u);


  async function saveRelative(source: RelativeSource) {
    if (!adding) return;
    const label = scope.sourceName(source, people);
    let ok: boolean;
    if (adding.union) {
      // výměna partnera ve svazku s dětmi: i rodičem dětí, nebo jen nový svazek
      const forChildren = adding.union.old ? await scope.partnerForChildren(adding.union.children) : true;
      if (forChildren === null) return;
      ok = forChildren
        ? await run<number>("set_partner", { family: adding.union.family, old: adding.union.old, source }, () => undefined)
        : await run<number>("add_relative", { anchor: p.id, relative: "partner", source }, () => undefined);
    } else {
      // rodič osobě se sourozenci: jen jí, nebo i sourozencům
      const alone = await scope.parentAlone(card, adding.relative, label);
      if (alone === null) return;
      ok = await run<number>("add_relative", { anchor: p.id, relative: adding.relative, source, alone }, () => undefined);
    }
    if (ok) adding = null;
  }

  async function openUnion(family: number) {
    const now = await freshCard();
    if (!now || now.locked || editingUnion) return;
    editingUnion = now.unions.find((u) => u.family_id === family) ?? null;
  }

  async function saveUnion(kind: string, events: EventData[]) {
    if (!editingUnion) return false;
    const ok = await run("update_family", { family: editingUnion.family_id, kind, events });
    // okno se zavře i po chybě (ukáže ji hláška), aby se nezaseklo
    editingUnion = null;
    return ok;
  }


  /** Smaže svazek s neznámým partnerem a bez dětí (třeba po smazané duplicitní osobě). */
  async function deleteUnion(u: Union) {
    await run("delete_union", { family: u.family_id }, undefined, (e) => announceDeleted(t().card.deletedUnion, e));
  }

  const p = $derived(card.person);
  let head = $state<HTMLElement | null>(null);
  // Jakmile odjede z obrazovky nadpis se jménem, ukáže se jméno v řádku se záložkami (card-name).
  // Hlídá se nadpis, ne celé záhlaví: to je vysoké a jeho spodek zůstává vidět ještě dlouho bez jména.
  let heading = $state<HTMLElement>();
  let headingGone = $state(false);
  $effect(() => {
    if (!heading) return;
    const io = new IntersectionObserver(
      (entries) => {
        const e = entries[entries.length - 1];
        headingGone = e.intersectionRatio < 0.5 && e.boundingClientRect.top < (e.rootBounds?.top ?? 0);
      },
      { root: heading.closest("section.detail"), threshold: 0.5 },
    );
    io.observe(heading);
    return () => io.disconnect();
  });
  $effect(() => {
    cardName.shown = headingGone
      ? {
          name: titledName || t().common.noName,
          years: cardYears() ? headYears(p) : "",
          dates: lifespan(p),
          sex: p.sex,
          toTop: backToTop,
        }
      : null;
  });
  onDestroy(() => (cardName.shown = null));

  // Sloupce karty: počet podle nastavení, automaticky podle šířky karty (v rem, aby platil i pro větší písmo).
  // 52rem: i notebook 1280 px (Full HD se zvětšením 150 %) má dva sloupce; 112rem je zhruba 1 800 px.
  let host = $state<HTMLElement>();
  let root = $state<HTMLElement>();
  let autoColumns = $state<Columns>(1);
  $effect(() => {
    const node = host;
    if (!node) return;
    const measure = () => {
      const width = node.clientWidth / parseFloat(getComputedStyle(document.documentElement).fontSize);
      // skrytá karta (otevřený strom) šířku nemá, sloupce zůstanou
      if (width) autoColumns = width >= 112 ? 3 : width >= 52 ? 2 : 1;
    };
    measure();
    // až v dalším snímku: změna sloupců změní výšku karty a pozorovatel by hlásil smyčku
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(measure);
    });
    observer.observe(node);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  });
  const columns = $derived<Columns>(({ auto: autoColumns, one: 1, two: 2, three: 3 } as const)[cardLayout()]);
  const sections = $derived(cardSections(columns));
  // Oddíly se vykreslí na jednom místě a do sloupců je přesune `slot` (viz slots.ts), takže
  // přetažení ani změna počtu sloupců nic nepřekreslí. Prvky sloupců jsou proto pořád tytéž.
  const slots = new Slots();
  const slot = slots.slot;
  let top = $state<HTMLElement>();
  let col1 = $state<HTMLElement>();
  let col2 = $state<HTMLElement>();
  let col3 = $state<HTMLElement>();
  const columnNodes = $derived(
    top && col1 && col2 && col3 ? (columns === 1 ? [top, col1] : columns === 2 ? [col1, col2] : [col1, col2, col3]) : [],
  );
  $effect(() => slots.update(columnNodes, sections));

  function backToTop() {
    head?.scrollIntoView({ block: "start", behavior: "smooth" });
  }
  const exclude = $derived([p.id]);
  const primary = $derived(card.names.find((n) => n.kind === "Primary") ?? card.names[0]);
  const birthName = $derived(card.names.find((n) => n.kind === "Birth"));
  // Při volbě Jména žen › Rodné příjmení je v nadpisu rodné příjmení a pod ním drobně
  // příjmení po sňatku („provd.“, bez manželství „pozd.“), jinak naopak (jako v seznamu osob).
  const birthFirst = $derived(nameMode.birth && !!birthName?.surname && !!primary?.surname && birthName.surname !== primary.surname);
  const otherNames = $derived(card.names.filter((n) => n !== primary && !(birthFirst && n === birthName)));
  const titledName = $derived(
    primary
      ? [primary.prefix_title, primary.given, birthFirst ? birthName!.surname : primary.surname || birthName?.surname, primary.suffix_title]
          .filter(Boolean)
          .join(" ")
      : "",
  );
  const notes = $derived(card.notes.filter((n) => n.kind !== "registry"));
  const registry = $derived(card.notes.filter((n) => n.kind === "registry"));

  function eventLine(e: CardEvent): string {
    const day = weekdayOf(e.date);
    return [day ? `${e.date} (${day})` : e.date, e.place, e.description.replace(/\s*\n\s*/g, " · ")].filter(Boolean).join(", ");
  }

  function openLink(e: MouseEvent, url: string) {
    e.preventDefault();
    openUrl(url).catch((err) => onerror(String(err)));
  }

  function nameKind(kind: string): string {
    switch (kind) {
      case "Birth":
        return bySex(p.sex, t().card.bornMale, t().card.bornFemale);
      case "Married":
        return t().card.marriedName;
      case "Nickname":
        return t().card.nickname;
      default:
        return t().card.otherName;
    }
  }
</script>

{#snippet linked(text: string)}
  {#each linkify(text) as part}{#if part.url}<a href={part.url} onclick={(ev) => openLink(ev, part.url!)} title={part.url}>{part.text}</a>{:else}{part.text}{/if}{/each}
{/snippet}

{#snippet events(list: CardEvent[])}
  <dl class="events">
    {#each list as e (e.id)}
      <dt>{eventLabel(e.kind)}</dt>
      <dd>
        {eventLine(e) || "—"}{#if e.unverified}<VerifyMark note={e.verify_note} />{/if}
        {#if e.place}<MapPin place={e.place} {onerror} />{/if}
        {#if e.primary && list.filter((x) => x.kind === e.kind).length > 1}<span class="main-tag">★ {t().card.primary}</span>{/if}
        {#each e.details as d}
          <span class="detail">{detailLabel(d.kind, e.kind)}: {#if d.person}<button class="link" onclick={() => onselect(d.person!)}>{d.value}</button>{:else}{d.value}{/if}</span>
        {/each}
        {#if e.citations?.length}<CardCitations citations={e.citations} person={p.id} {locked} {onerror} />{:else}<LookIn event={e} {locked} {onerror} onadd={(source) => run("source_cite_event", { event: e.id, source })} />{/if}
      </dd>
    {/each}
  </dl>
{/snippet}

{#snippet fatherSlot(fam: ParentFamily | null)}
  <!-- Bez otce: přidat otce, nebo zapsat, že je neznámý (Ancestry 1 „otec neznámý“). -->
  {#if fam && fam.relation !== "birth"}
    <button class="placeholder add" disabled={locked} title={lockTitle} onclick={() => startAdd(parentOf(fam), t().card.addFather, "Male", familySurname())}>+ {t().card.addFather}</button>
  {:else if card.father_unknown}
    <div class="placeholder father-unknown">
      <span>{t().card.fatherUnknown}</span>
      <!-- u uzamčené osoby zůstanou odkazy vidět, jen neaktivní, aby karta neposkočila -->
      <span class="links">
        <button class="link" disabled={locked} title={lockTitle} onclick={() => startAdd(parentOf(fam), t().card.addFather, "Male", familySurname())}>{t().card.addFatherShort}</button>
        <button class="link" disabled={locked} title={lockTitle} onclick={() => run("set_father_unknown", { person: p.id, unknown: false })}>{t().card.fatherUnknownCancel}</button>
      </span>
    </div>
  {:else}
    <div class="father-slot">
      <button class="placeholder add" disabled={locked} title={lockTitle} onclick={() => startAdd(parentOf(fam), t().card.addFather, "Male", familySurname())}>+ {t().card.addFather}</button>
      <button class="link small" disabled={locked} title={lockTitle ?? t().card.fatherUnknownTitle} onclick={() => run("set_father_unknown", { person: p.id, unknown: true })}>{t().card.markFatherUnknown}</button>
    </div>
  {/if}
{/snippet}

{#snippet ownFatherLine()}
  <!-- Otec je adoptivní, nevlastní nebo pěstoun: vlastní jde přidat, nebo zapsat, že je neznámý. -->
  <div class="own-father">
    {#if card.father_unknown}<span>{parentsTx().ownFatherUnknown}</span>{/if}
    <button class="link" disabled={locked} title={lockTitle} onclick={() => startAdd("other_parents", parentsTx().addOwnFather, "Male")}>+ {parentsTx().addOwnFather}</button>
    {#if card.father_unknown}
      <button class="link" disabled={locked} title={lockTitle} onclick={() => run("set_father_unknown", { person: p.id, unknown: false })}>{t().card.fatherUnknownCancel}</button>
    {:else}
      <button class="link" disabled={locked} title={lockTitle ?? parentsTx().ownFatherUnknownTitle} onclick={() => run("set_father_unknown", { person: p.id, unknown: true })}>{parentsTx().ownFatherUnknown}</button>
    {/if}
  </div>
{/snippet}

<!-- Na širokém okně se karta rozdělí do dvou sloupců: vlevo údaje osoby, vpravo rodina,
     fotky a prameny, na velmi širokém do tří; na úzkém je sloupec jeden. V Nastavení jde zvolit
     vždy jeden, dva nebo tři sloupce. Oddíly jdou mezi sloupci přetahovat za nadpis. -->
<div class="card-host" data-card-layout={cardLayout()} bind:this={host}>
<div class="card cols-{columns}" class:card-editor={inline} bind:this={root}>
  <ColumnSplitters {columns} />
  <SectionDrag {root} columns={columnNodes} {head} {slots} layout={sections} onmove={(l) => setCardSections(columns, l)} />
  <!-- v jednom sloupci místo nad záhlavím (výchozí pro Rodiče a sourozence) -->
  <div class="col top" data-top bind:this={top}></div>
  <section class="person {p.sex}" class:direct-ancestor={isDirectAncestor(p.id)} bind:this={head}>
    <!-- portrét nebo iniciály: kliknutím nabídka Změnit / Z fotek v rodokmenu / Udělat výřez / Odebrat / Uložit na disk -->
    <div class="portrait">
      <PortraitMenu person={p.id} portrait={p.portrait ?? null} disabled={locked} title={lockTitle ?? mediaTx().portraitMenuTitle} {onchanged} {onerror}>
        {#if p.portrait}
          <img src={mediaUrl(p.portrait)} style={imageStyle(4 / 5, focusOf(p))} alt={t().card.portrait} />
        {:else}
          <span class="silhouette-bg"><Silhouette sex={p.sex} /></span>
          <span class="initials">{(primary?.given?.[0] ?? "") + ((primary && shownSurname({ surname: primary.surname, birth_surname: birthName?.surname ?? "" })[0]) ?? "")}</span>
        {/if}
      </PortraitMenu>
    </div>
    <div class="heading">
      <!-- roky života hned u jména pro rychlou orientaci: (*1860), (1860–1920), (†1920) -->
      <div class="name-line">
        <h1 bind:this={heading} oncontextmenu={nameMenu}>{titledName || t().common.noName}</h1>
        {#if cardYears() && headYears(p)}<span class="years" title={lifespan(p)} data-name="years">{headYears(p)}</span>{/if}
      </div>
      {#if birthFirst}
        <div class="muted" data-name="married">{secondSurname(p)}</div>
      {/if}
      {#each otherNames as n}
        <div class="muted">{nameKind(n.kind)} {[n.given, n.surname].filter(Boolean).join(" ")}</div>
      {/each}
      <div class="flags">
        {#if p.living}<span class="flag">{t().card.living}</span>{/if}
        {#if card.locked}<span class="flag">{t().card.locked}</span>{/if}
        {#if isDirectAncestor(p.id)}<span class="flag ancestor" title={marksTx().ancestorTitle} data-mark="ancestor">{marksTx().ancestor}</span>{/if}
        {#if youngDeathAge(p.id)}<span class="flag" data-mark="young">{marksTx().young(youngDeathAge(p.id)!, p.sex)}</span>{/if}
        {#each card.groups as g}<span class="flag group">{g}</span>{/each}
        <!-- bez štítků drží řádek místo, aby karta neposkočila po zaškrtnutí žije / uzamčeno -->
        {#if !p.living && !card.locked && !card.groups.length && !isDirectAncestor(p.id) && !youngDeathAge(p.id)}<span class="flag" aria-hidden="true" style="visibility: hidden">·</span>{/if}
      </div>
    </div>
    <div class="edit">
      {#if !inline}<button class="main" onclick={openEditor}>{t().card.edit}</button>{/if}
      <button onclick={() => ((kinOther = null), (kinTab = "kin"))} title={t().card.kinTitle}>{t().card.kin}</button>
      {#each featuresIn("person", true).filter((f) => MAIN_FEATURES.includes(f.id)) as f (f.id)}
        <button onclick={() => onfeature?.(f)} title={f.title}>{f.label}</button>
      {/each}
      <button class="more" aria-haspopup="menu" onclick={openMore} title={t().card.moreTitle}>{t().card.more}</button>
    </div>
    <!-- nejbližší rodina vpravo v záhlaví: rodiče, partneři, děti (klikací) -->
    {#if cardMiniTree()}
      <div class="mini-tree"><MiniTree {card} {onselect} /></div>
    {/if}
    {#if trail && cardMiniTree()}<div class="path-bar"><PathBar current={p} {people} {trail} {home} {onselect} onrelation={() => ((kinOther = home), (kinTab = "relation"))} /></div>{/if}
  </section>
  {#if more}<ContextMenu {...more} items={moreItems()} onclose={() => (more = null)} />{/if}
  <div class="col col-1" bind:this={col1}></div>
  <div class="col col-2" bind:this={col2}></div>
  <div class="col col-3" bind:this={col3}></div>
  <!-- oddíly: na stránce jsou ve sloupcích výš, kam je umístí akce slot -->
  <div class="sections">
    {#if inline}
      <!-- údaje osoby: CardEditor má vlastní rámečky (Osoba, Události …) -->
        <!-- i podle rodokmenu: v nově otevřeném může mít vybraná osoba stejné číslo a karta
             z předchozího rodokmenu už nic neukládá -->
        {#key `${treeEpoch()}:${p.id}`}
          <CardEditor {card} {customLabels} {usesRegistry} check={checkFor(p.id, null)} sexLock={card.unions.length ? t().card.sexLocked : null} {root} {slot} {onchanged} {onerror} />
        {/key}
    {:else if card.events.length}
      <section use:slot={"events"}>
        <h2>{t().card.events}</h2>
        {@render events(card.events)}
      </section>
    {/if}
    {#if card.attributes.length && !inline}
      <section use:slot={"details"}>
        <h2>{t().card.otherDetails}</h2>
        <dl class="events">
          {#each card.attributes as a}
            <dt>{attributeLabel(a.kind, a.label)}</dt>
            <dd>
              {#if contactUrl(a.kind, a.value)}
                <a href={contactUrl(a.kind, a.value)} onclick={(e) => { e.preventDefault(); openUrl(contactUrl(a.kind, a.value)!).catch((err) => onerror(String(err))); }} title={a.kind === "email" ? t().card.writeEmail : a.kind === "phone" ? t().card.call : t().card.openBrowser}>{a.value}</a>
              {:else}{a.value}{/if}
            </dd>
          {/each}
        </dl>
      </section>
    {/if}
    {#if (notes.length || card.searches?.length) && !inline}
      <section use:slot={"notes"}>
        {#if notes.length}
          <h2 class="with-action">{t().card.notes} <SaveTextButton text={notes.map((n) => n.text).join("\n\n")} name={t().card.notesFile(card.person.name)} {onerror} /></h2>
          {#each notes as n}<p class="note">{@render linked(n.text)}</p>{/each}
        {/if}
        {#if card.searches?.length}
          <h2>{searchTx().title}</h2>
          <SearchList searches={card.searches} />
        {/if}
      </section>
    {/if}
    {#if registry.length && !inline}
      <section use:slot={"registry"}>
        <h2 class="with-action">{t().card.registry} <SaveTextButton text={registry.map((n) => n.text).join("\n\n")} name={t().card.registryFile(card.person.name)} {onerror} /></h2>
        {#each registry as n}<p class="note">{@render linked(n.text)}</p>{/each}
      </section>
    {/if}
    <p class="muted small info" use:slot={"info"}>
      {t().card.id(String(mine?.ident ?? card.person.id))} <button class="link" disabled={locked} title={lockTitle} onclick={() => (identEdit = mine?.ident ?? "")}>{t().card.changeId}</button>{#if filledPct !== null}{t().card.filled(filledPct)}{/if}.
      {#if card.created_at || card.changed_at}
        {#if card.created_at}{t().card.created(new Date(card.created_at).toLocaleString(locale()))}{/if}
        {#if card.changed_at}{t().card.changed(new Date(card.changed_at).toLocaleString(locale()))}{/if}
      {/if}
      {#if cardSectionsMoved()}<button class="link reset" onclick={resetCardSections} title={cardTx().resetSectionsTitle} data-reset-sections>{cardTx().resetSections}</button>{/if}
    </p>
    <section class="parents" use:slot={"parents"}>
      <h2>{t().card.parentsHeading}</h2>
      {#if card.parents.length === 0}
        <div class="pair">
          {@render fatherSlot(null)}
          <button class="placeholder add" disabled={locked} title={lockTitle} onclick={() => startAdd("parent", t().card.addMother, "Female", familySurname())}>+ {t().card.addMother}</button>
        </div>
      {/if}
      {#each card.parents as fam (fam.family_id)}
        <div class="parent-family">
          {#if relationLabel(familyRelation(fam))}
            <div class="label">{relationLabel(familyRelation(fam))}</div>
          {/if}
          <div class="pair">
            {#if fam.father}
              <PersonChip
                person={fam.father}
                {onselect}
                note={parentNote(fam, "father")}
                mark={fam.father_unverified ? parentsTx().unverified : ""}
                large
                onremove={locked ? undefined : () => runCall(scope.removeParent(p, fam, fam.father!))}
                removeTitle={t().card.unlinkFather}
                menuItems={() => parentMenu(fam, "father")}
              />
            {:else}
              {@render fatherSlot(fam)}
            {/if}
            {#if fam.mother}
              <PersonChip
                person={fam.mother}
                {onselect}
                note={parentNote(fam, "mother")}
                mark={fam.mother_unverified ? parentsTx().unverified : ""}
                large
                onremove={locked ? undefined : () => runCall(scope.removeParent(p, fam, fam.mother!))}
                removeTitle={t().card.unlinkMother}
                menuItems={() => parentMenu(fam, "mother")}
              />
            {:else}
              <button class="placeholder add" disabled={locked} title={lockTitle} onclick={() => startAdd(parentOf(fam), t().card.addMother, "Female", familySurname())}>+ {t().card.addMother}</button>
            {/if}
          </div>
          {#if fam.family_id === ownFatherFamily}{@render ownFatherLine()}{/if}
          {#if fam.father && fam.mother}
            {@const father = fam.father}
            {@const mother = fam.mother}
            <ParentsKin {father} {mother} onopen={() => (parentsKin = { father, mother: mother.id })} />
          {/if}
          {#if fam.siblings.length}
            <div class="label">{t().card.siblings}</div>
            <div class="chips">
              {#each fam.siblings as s (s.id)}
                <PersonChip
                  person={s}
                  {onselect}
                  onremove={() => runCall(scope.removeChild(fam.sibling_families[s.id] ?? fam.family_id, s, [fam.father, fam.mother]))}
                  removeTitle={t().card.unlinkSibling}
                />
              {/each}
            </div>
          {/if}
          {#each [{ list: fam.paternal_half_siblings, label: t().card.halfSiblingsPaternal }, { list: fam.maternal_half_siblings, label: t().card.halfSiblingsMaternal }] as half (half.label)}
            {#if half.list.length}
              <div class="label">{half.label}</div>
              <div class="chips">
                {#each half.list as s (s.id)}
                  <PersonChip person={s} {onselect} />
                {/each}
              </div>
            {/if}
          {/each}
        </div>
      {/each}
      <div class="actions">
        <button class="link" disabled={locked} title={lockTitle} onclick={() => startAdd("sibling", t().card.addSibling, null, familySurname())}>+ {t().card.addSibling}</button>
        {#if card.parents[0]?.father && card.parents[0]?.mother}
          {@const fam = card.parents[0]}
          <button class="link" disabled={locked} title={lockTitle ?? t().card.addHalfPaternalTitle} onclick={() => startAdd({ half_sibling: { parent: fam.father!.id } }, t().card.addHalfPaternalDialog, null, familySurname())}>{t().card.addHalfPaternal}</button>
          <button class="link" disabled={locked} title={lockTitle ?? t().card.addHalfMaternalTitle} onclick={() => startAdd({ half_sibling: { parent: fam.mother!.id } }, t().card.addHalfMaternalDialog, null, "")}>{t().card.addHalfMaternal}</button>
        {/if}
      </div>
    </section>
    <section class="unions" use:slot={"unions"}>
      <h2>{t().card.unions}</h2>

      {#each card.unions as u, i (u.family_id)}
        <div class="union">
          <div class="label">
            {card.unions.length > 1 ? `${i + 1}. ` : ""}{unionLabel(u.kind)}
            <button class="link" disabled={locked} title={lockTitle} onclick={() => openUnion(u.family_id)}>{t().card.editUnion}</button>
            <button class="link" onclick={() => (summary = { title: t().card.unionSummaryDialog, family: u.family_id, file: t().card.unionFile(p.name, u.partner?.name ?? null) })}>{t().card.unionSummary}</button>
            {#if u.partner && !locked}
              <button class="link" onclick={() => startSetPartner(u)} title={t().card.changePartnerTitle}>{t().card.changePartnerShort}</button>
              <button class="link" onclick={() => (assigning = u)} title={t().card.assignChildrenTitle}>{t().card.assignChildren}</button>
            {/if}
            {#if card.unions.length > 1}
              <button class="link order" disabled={locked || i === 0} title={lockTitle ?? t().card.moveUp} onclick={() => run("move_union", { person: p.id, family: u.family_id, delta: -1 })}>▲</button>
              <button class="link order" disabled={locked || i === card.unions.length - 1} title={lockTitle ?? t().card.moveDown} onclick={() => run("move_union", { person: p.id, family: u.family_id, delta: 1 })}>▼</button>
            {/if}
          </div>
          {#if u.partner}
            <PersonChip
              person={u.partner}
              {onselect}
              large
              onremove={locked ? undefined : () => runCall(scope.removePartner(u, u.partner!))}
              removeTitle={t().card.unlinkPartner}
            />
          {:else}
            <div class="placeholder">
              {t().card.unknownPartner}
              {#if !locked}
                <button class="link" onclick={() => startSetPartner(u)}>{t().card.fillPartner}</button>
                {#if !u.children.length}<button class="link delete-union" onclick={() => deleteUnion(u)}>{t().card.deleteUnion}</button>{/if}
              {/if}
            </div>
          {/if}
          {#if u.events.length}{@render events(u.events)}{/if}
          <div class="label">{t().card.children(u.children.length)}</div>
          <div class="chips">
            {#each u.children as c (c.id)}
              <PersonChip
                person={c}
                {onselect}
                note={childNote(u, c)}
                onremove={locked ? undefined : () => runCall(scope.removeChild(u.family_id, c, [p, u.partner]))}
                removeTitle={t().card.unlinkChild}
              />
            {/each}
            <button class="placeholder add small-add" onclick={() => startAdd({ child: { family: u.family_id } }, t().card.addChildDialog, null, childSurname(u))}>{t().card.addChildShort}</button>
          </div>
        </div>
      {/each}
      <div class="actions">
        <button class="link" onclick={() => startAdd("partner", t().card.addPartner, p.sex === "Male" ? "Female" : p.sex === "Female" ? "Male" : null, primary?.surname ?? "")}>+ {t().card.addPartner}</button>
        {#if card.unions.length === 0}
          <button class="link" onclick={() => startAdd({ child: { family: null } }, t().card.addChild, null, childSurname(null))}>+ {t().card.addChild}</button>
        {:else}
          <!-- dítě jen této osobě, bez partnera z některého svazku (druhý rodič neznámý) -->
          <button class="link" onclick={() => startAdd({ child: { family: null } }, t().card.addChildAlone, null, childSurname(null))}>+ {t().card.addChildAlone}</button>
        {/if}
      </div>
    </section>
    {#if card.citations?.length && !inline}
      <section use:slot={"sources"}>
        <h2>{sourcesTx().sources}</h2>
        <CardCitations citations={card.citations} person={p.id} {locked} {onerror} />
      </section>
    {/if}
    {#if card.roles?.length}
      <div class="slot" use:slot={"roles"}>
        <CardRoles roles={card.roles} {onselect} />
      </div>
    {/if}
    <div class="slot" use:slot={"media"}>
      <PersonMedia
        {card}
        {people}
        {onchanged}
        {onerror}
        {onselect}
        ongallery={onfeature && (() => { requestGallery(p.id); onfeature(mediaFeature); })}
      />
    </div>
  </div>
</div>
</div>

{#if editing}
  <Modal title={t().card.editPerson} onclose={saveEdit} wide>
    <PersonEditor bind:data={editing} {customLabels} {usesRegistry} onedited={(e) => onchanged(e)} check={checkFor(p.id, null)} sexLock={card.unions.length ? t().card.sexLocked : null} />
    {#snippet footer()}
      <button class="danger" onclick={deletePerson}>{t().card.deletePerson}</button>
      <span style="flex: 1"></span>
      <button class="primary" onclick={saveEdit}>{t().common.close}</button>
    {/snippet}
  </Modal>
{/if}

{#if adding}
  <RelativeDialog
    title={adding.title}
    initial={adding.initial}
    {people}
    {exclude}
    {customLabels}
    check={checkFor(null, adding.relative)}
    checkLink={(other) => invoke<string[]>("check_link", { anchor: p.id, relative: adding!.relative, other })}
    livedLongAgo={() => invoke<boolean>("relative_lived_long_ago", { anchor: p.id, relative: adding!.relative, family: adding!.union?.family ?? null })}
    onsave={saveRelative}
    onclose={() => (adding = null)}
  />
{/if}

{#if assigning}
  <AssignChildrenDialog
    union={assigning}
    person={p}
    onassign={async (children) => {
      if (await run("assign_children", { family: assigning!.family_id, children })) assigning = null;
    }}
    onclose={() => (assigning = null)}
  />
{/if}

{#if editingUnion}
  <FamilyEditor union={editingUnion} onsave={saveUnion} onclose={() => (editingUnion = null)} />
{/if}

{#if identEdit !== null}
  <Modal title={t().card.changeIdTitle} onclose={saveIdent}>
    <!-- svelte-ignore a11y_autofocus -->
    <label>{t().card.idLabel} <input bind:value={identEdit} autofocus onkeydown={(e) => e.key === "Enter" && saveIdent()} /></label>
    <p class="muted small">{t().card.idHint}</p>
    {#snippet footer()}
      <button class="primary" onclick={saveIdent}>{t().common.close}</button>
    {/snippet}
  </Modal>
{/if}

{#if kinTab}
  <KinDialog person={p} {people} tab={kinTab} initialOther={kinOther} {onselect} {onsaveview} onclose={() => (kinTab = null)} />
{/if}
{#if parentsKin}
  <KinDialog person={parentsKin.father} {people} tab="relation" initialOther={parentsKin.mother} {onselect} {onsaveview} onclose={() => (parentsKin = null)} />
{/if}

{#if summary}
  <SummaryDialog title={summary.title} person={p.id} family={summary.family} fileName={summary.file} onclose={() => (summary = null)} {onerror} />
{/if}

<style>
  .father-slot { display: flex; flex-direction: column; gap: 0.2rem; min-width: 0; }
  .father-slot > .link { align-self: flex-start; }
  .father-unknown { display: flex; flex-direction: column; gap: 0.25rem; font-style: italic; }
  .father-unknown .links { display: flex; gap: 0.75rem; font-style: normal; }
  .own-father { display: flex; flex-wrap: wrap; gap: 0.25rem 1rem; margin-top: 0.4rem; font-size: 0.85rem; }
  .own-father > span { color: var(--muted); font-style: italic; }
  .card-host { container-type: inline-size; }
  .card { max-width: 52rem; display: flex; flex-direction: column; gap: 1rem; }
  .col { display: flex; flex-direction: column; gap: 1rem; min-width: 0; }
  .col.top:empty, .cols-2 .top, .cols-3 .top, .cols-1 .col-2, .cols-1 .col-3, .cols-2 .col-3 { display: none; }
  .sections { display: contents; }
  /* šířky sloupců --col-N nastavuje posuvná čára mezi nimi (ColumnSplitters) */
  .cols-2 {
    max-width: 112rem; display: grid; align-items: start;
    grid-template-columns: minmax(0, var(--col-1, 1.15fr)) minmax(0, var(--col-2, 1fr));
  }
  /* tři sloupce: Osoba, další údaje a poznámky | Události a bydliště | Rodina a média */
  .cols-3 {
    max-width: 176rem; display: grid; align-items: start;
    grid-template-columns: minmax(0, var(--col-1, 1fr)) minmax(0, var(--col-2, 1fr)) minmax(0, var(--col-3, 1fr));
  }
  .cols-2 > .person, .cols-3 > .person { grid-column: 1 / -1; grid-row: 1; }
  .col-1 { grid-column: 1; grid-row: 2; }
  .col-2 { grid-column: 2; grid-row: 2; }
  .col-3 { grid-column: 3; grid-row: 2; }
  /* oddíly karty jako panely */
  .card > :global(section), .col > :global(section), .slot > :global(section) {
    position: relative;
    padding: 1rem 1.25rem; border: 1px solid var(--border); border-radius: var(--radius-lg);
    background: var(--panel); box-shadow: var(--shadow-sm);
  }
  /* nadpisy oddílů karty: drobné verzálky v barvě programu s linkou pod nimi (stejné jako rámečky údajů) */
  .card :global(section > h2), .card :global(section > .head) {
    margin: 0 0 0.75rem; padding-bottom: 0.4rem; border-bottom: 2px solid color-mix(in srgb, var(--accent) 22%, var(--border));
  }
  .card :global(section > h2), .card :global(section > .head h2) {
    font-family: var(--font); font-size: 0.75rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--accent);
  }
  .card :global(section > .head h2) { margin: 0; }
  /* oddíly, kde pod nadpisem přidává místo ještě mezera nebo okraj obsahu */
  .card :global(section.pane > h2), .card :global(section.parents > h2), .card :global(section.unions > h2) { margin-bottom: 0.35rem; }
  /* nadpis oddílu je zároveň držadlo: oddíl jde přetáhnout jinam na kartě (SectionDrag) */
  .col > :global([data-section] > h2), .col > :global([data-section] > section > h2), .col > :global([data-section] > section > .head) {
    position: relative; cursor: grab; user-select: none; -webkit-user-select: none; touch-action: none;
  }
  .col > :global([data-section] > h2::before), .col > :global([data-section] > section > h2::before), .col > :global([data-section] > section > .head::before) {
    content: "⠿"; position: absolute; left: -1rem; top: 0; font-size: 0.85rem; font-weight: 400; line-height: 1; color: var(--muted); opacity: 0; transition: opacity 0.1s;
  }
  .col > :global([data-section] > h2:hover::before), .col > :global([data-section] > section > h2:hover::before), .col > :global([data-section] > section > .head:hover::before) { opacity: 1; }
  .info { margin: 0; }
  .info .reset { display: block; margin-top: 0.4rem; }
  .label { font-size: 0.8rem; color: var(--muted); margin: 0.4rem 0 0.25rem; }
  .placeholder {
    padding: 0.5rem 0.7rem; border: 1px dashed var(--border-strong); border-radius: var(--radius-chip);
    color: var(--muted); font-size: 0.85rem;
  }
  .add { cursor: pointer; background: transparent; text-align: left; font: inherit; font-size: 0.85rem; }
  .add:hover:not(:disabled) { border-color: var(--accent); color: var(--accent); }
  /* uzamčená osoba: nabídky zůstanou na místě, jen zašedlé */
  .add:disabled, .link:disabled { opacity: 0.45; cursor: default; }
  .small-add { padding: 0.35rem 0.6rem; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.25rem 1rem; margin-top: 0.4rem; }
  .link {
    border: none; background: transparent; color: var(--accent); padding: 0; font: inherit; font-size: 0.85rem;
    cursor: pointer; text-decoration: var(--link-decoration);
  }
  .link:hover:not(:disabled) { background: transparent; text-decoration: underline; }
  .label .link { margin-left: 0.5rem; font-size: 0.8rem; }
  .danger { color: var(--danger); }
  .parents { display: flex; flex-direction: column; gap: 0.75rem; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 0.5rem; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  /* hlavička osoby: portrét vlevo, vpravo jméno a pod ním tlačítka */
  .card > .person {
    container-type: inline-size;
    display: grid; grid-template-columns: auto auto minmax(0, 1fr); column-gap: 1.25rem; row-gap: 0.75rem; align-items: start;
    padding: 1.1rem 1.25rem; box-shadow: var(--shadow); position: relative; overflow: hidden;
  }
  .person::before { content: ""; position: absolute; inset: 0 auto 0 0; width: 5px; background: var(--unknown); }
  .person.Male::before { background: var(--male); }
  .person.Female::before { background: var(--female); }
  .portrait {
    grid-row: span 2; width: 6rem; height: 7.5rem; border-radius: var(--radius-portrait); overflow: hidden;
    display: grid; place-items: center; background: color-mix(in srgb, var(--accent) 12%, var(--panel));
  }
  .portrait img { width: 100%; height: 100%; object-fit: cover; }
  /* bez portrétu: menší silueta v barvě pohlaví nahoře a pod ní iniciály */
  .portrait { position: relative; color: var(--unknown); }
  .person.Male .portrait { color: var(--male); }
  .person.Female .portrait { color: var(--female); }
  .silhouette-bg { position: absolute; top: 6%; left: 12%; width: 76%; height: 62%; opacity: 0.32; }
  .initials {
    position: relative; align-self: end; margin-bottom: 0.4rem;
    font-size: 1.25rem; font-weight: 600; color: var(--accent); font-family: var(--font-name);
  }
  .name-line { display: flex; flex-wrap: wrap; align-items: baseline; column-gap: 0.6rem; }
  .name-line .years { font-size: 1.15rem; color: var(--muted); white-space: nowrap; font-variant-numeric: tabular-nums; }
  h1 { margin: 0.2rem 0 0.25rem; font-size: 1.75rem; font-weight: 600; font-family: var(--font-name); letter-spacing: -0.01em; }
  .flags { display: flex; flex-wrap: wrap; gap: 0.3rem; margin-top: 0.4rem; }
  .flag {
    font-size: 0.75rem; padding: 0.1rem 0.5rem; border-radius: 1rem;
    background: color-mix(in srgb, var(--muted) 16%, transparent);
  }
  .flag.group { background: color-mix(in srgb, var(--accent) 16%, transparent); }
  /* přímý předek domovské osoby (Nastavení › Karta osoby › Zvýraznění) */
  .card > .person.direct-ancestor { background: color-mix(in srgb, var(--ancestor-mark, #c0392b) 7%, var(--panel)); }
  .flag.ancestor { background: color-mix(in srgb, var(--ancestor-mark, #c0392b) 18%, transparent); color: color-mix(in srgb, var(--ancestor-mark, #c0392b) 70%, var(--ink)); }
  /* mini strom vpravo přes obě řádky; na úzké kartě pod tlačítky */
  .heading { grid-column: 2; grid-row: 1; }
  .edit { grid-column: 2; grid-row: 2; }
  .mini-tree { grid-column: 3; grid-row: 1 / span 2; align-self: center; justify-self: end; min-width: 0; }
  .path-bar { grid-column: 1 / -1; }
  @container (max-width: 56rem) {
    .mini-tree { grid-column: 1 / -1; grid-row: auto; justify-self: center; }
  }
  /* úzká tlačítka, aby se vedle nich vešel malý strom i v okně širokém 1440 bodů */
  .edit { display: flex; flex-wrap: wrap; gap: 0.3rem; align-self: end; }
  .edit button { white-space: nowrap; font-size: 0.9rem; padding-inline: 0.5rem; background: var(--panel-2); }
  .edit button.more::before { content: "⋯ "; }
  .edit button.main { background: var(--accent); color: var(--accent-ink); border-color: var(--accent); }
  .events { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 0.25rem 1rem; margin: 0.25rem 0; }
  dt { color: var(--muted); }
  dd { margin: 0; overflow-wrap: anywhere; }
  .detail { display: block; font-size: 0.85rem; color: var(--muted); }
  .union { padding: 0.5rem 0 0.75rem; border-bottom: 1px solid var(--border); }
  .union:last-child { border-bottom: none; }
  .note { white-space: pre-wrap; margin: 0 0 0.5rem; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .order { padding: 0 0.2rem; font-size: 0.75rem; }
  .order:disabled { opacity: 0.3; cursor: default; }
  .main-tag { font-size: 0.75rem; color: var(--muted); border: 1px solid var(--border); border-radius: 0.3rem; padding: 0 0.3rem; margin-left: 0.3rem; }
  .with-action { display: flex; align-items: baseline; gap: 0.75rem; }
  .delete-union { margin-left: 0.5rem; }
</style>
