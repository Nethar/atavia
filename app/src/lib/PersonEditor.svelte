<script lang="ts">
  import { readOnlyNote, treeFile } from "$lib/readOnly.svelte";
  import Icon from "./Icon.svelte";
  import InfoTip from "./InfoTip.svelte";
  import { tick, untrack, type Snippet } from "svelte";
  import { enterNext } from "./enterNext";
  import { rowKeys } from "./rowKeys";
  import { t } from "$lib/i18n";
  // Formulář úprav osoby: pohlaví, jména, události, další údaje a poznámky.
  import EventsEditor from "./EventsEditor.svelte";
  import GroupsEditor from "./features/groups/GroupsEditor.svelte";
  import PortraitEditor from "./features/media/PortraitEditor.svelte";
  import RecordRows from "./features/sources/RecordRows.svelte";
  import RecordWindow from "./features/sources/RecordWindow.svelte";
  import { createRecordHost } from "./features/sources/recordHost.svelte";
  import { tx as sourcesTx } from "./features/sources/texts";
  import PeriodsEditor from "./features/person-fields/PeriodsEditor.svelte";
  import CustomLabelsDialog from "./features/person-fields/CustomLabelsDialog.svelte";
  import NoteLinks from "./features/person-fields/NoteLinks.svelte";
  import NotesWindow from "./features/person-fields/NotesWindow.svelte";
  import SearchLog from "./features/search-log/SearchLog.svelte";
  import { tx as searchTx } from "./features/search-log/texts";
  import { openLinkAt } from "./features/person-fields/noteLinks";
  import { PERIOD_KINDS } from "./features/person-fields/periods";
  import { tx as fieldsTx } from "./features/person-fields/texts";
  import { emptyName } from "./edit";
  import { yearNumber } from "./util";
  import type { SlotAction } from "./features/card-edit/slots";
  import { createQuietCheck } from "./quietCheck.svelte";
  import { loadLimits } from "./features/check-limits/limits";
  import { createSexGuess } from "./features/sex-guess/editor";
  import { PERSON_EVENT_KINDS, attributeKinds, attributeLabel, attributePosition } from "./labels";
  import type { Edited, Name, PersonData, Warning } from "./types";

  let {
    data = $bindable(),
    customLabels = [],
    usesRegistry = false,
    compact = false,
    check,
    sexLock = null,
    onedited,
    lockFreezes = false,
    collapsibleEvents = false,
    panels,
    relativeLongAgo = null,
  }: {
    data: PersonData;
    customLabels?: string[];
    /** Aspoň jedna osoba rodokmenu má vyplněné Matriky: pole se ukáže u každé. */
    usesRegistry?: boolean;
    compact?: boolean;
    /** Kontrola údajů v jádře (data, časové rozpory s příbuznými). */
    check?: (data: PersonData) => Promise<Warning[]>;
    /** Důvod, proč nejde změnit pohlaví (osoba má partnera nebo děti), jako v Ancestry 1. */
    sexLock?: string | null;
    /** Úprava celého rodokmenu z formuláře (názvy vlastních údajů). */
    onedited?: (edited: Edited<unknown>) => void;
    /** Zaškrtnutí Uzamčeno zamkne údaje hned (karta ukládá každou změnu zvlášť). */
    lockFreezes?: boolean;
    /** Události na jeden řádek, rozbalí se klikem (úpravy přímo na kartě). */
    collapsibleEvents?: boolean;
    /** Na kartě osoby: části formuláře v samostatných rámečcích s nadpisy. */
    panels?: {
      /** Karta, v jejíchž sloupcích rámečky jsou. */
      root: HTMLElement | undefined;
      /** Umístí rámeček do sloupce karty. */
      slot: SlotAction;
      /** Hláška o uložení v rámečku Osoba. */
      status: Snippet;
    };
    /** Nový příbuzný: podle dat rodiny už nežije (předvyplní „žijící“); null = nepředvyplňovat. */
    relativeLongAgo?: boolean | null;
  } = $props();
  /** Seznam „Kde už jsem hledal“ otevřený odkazem (prázdný se jinak neukazuje). */
  let searchOpen = $state(false);
  let naming = $state<number | null | false>(false);
  // okno „Zápis z pramene“ mění rozepsané údaje: jeden zápis může být u víc událostí
  const records = createRecordHost({
    person: () => data.person?.id ?? null,
    family: () => null,
    name: () => {
      const n = data.names[0];
      return [n?.given, n?.surname || data.names.find((x) => x.kind === "Birth")?.surname].filter((x) => x?.trim()).join(" ");
    },
    events: () => data.events,
    general: () => data.citations ?? [],
    setGeneral: (list) => (data.citations = list),
  });
  // Pohlaví a zámek tak, jak jsou uložené. Na kartě se po každém uložení naplní formulář novými
  // daty (nový objekt `data`), proto se čtou znovu s každým načtením, ne jen při otevření;
  // úpravy ve formuláři (změna údaje v témže objektu) je nemění.
  const loaded = $derived.by(() => {
    const d = data;
    return untrack(() => ({ sex: d.sex, locked: d.locked }));
  });
  const original = $derived(loaded.sex);
  const sexLocked = $derived(!!sexLock && original !== null);
  /** Uzamčená osoba: údaje jdou měnit až po zrušení zaškrtnutí Uzamčeno (jako v Ancestry 1). */
  const wasLocked = $derived(loaded.locked);
  const frozen = $derived(treeFile.readOnly || ((wasLocked || lockFreezes) && data.locked));
  const frozenNote = $derived(treeFile.readOnly ? readOnlyNote() : t().editor.lockedNote);

  // Rozepsaný údaj se nekontroluje, až po opuštění políčka (viz quietCheck.svelte.ts).
  const quiet = createQuietCheck(
    () => $state.snapshot(data) as PersonData,
    (d) => check?.(d),
  );
  const warnings = $derived(quiet.warnings);
  const general = $derived(warnings.filter((w) => w.event === null));
  // na kartě jsou rámečky v různých sloupcích, Enter jimi prochází v pořadí na kartě
  $effect(() => {
    const root = panels?.root;
    return root ? enterNext(root, "[data-pane]").destroy : undefined;
  });

  const NAME_KINDS: { kind: Name["kind"]; label: string }[] = [
    { kind: "Primary", get label() { return t().editor.namePrimary; } },
    { kind: "Birth", get label() { return t().editor.nameBirth; } },
    { kind: "Married", get label() { return t().editor.nameMarried; } },
    { kind: "Nickname", get label() { return t().editor.nameNickname; } },
  ];

  const kinds = $derived(attributeKinds(customLabels.length));

  /** Rodné příjmení a příjmení po sňatku mají jen pole pro příjmení. Celé jméno se ukáže jen
   *  u starších dat, kde je v nich jiné křestní jméno nebo titul, aby se nic neschovalo. */
  function surnameOnly(n: Name): boolean {
    if (n.kind !== "Birth" && n.kind !== "Married") return false;
    const given = n.given.trim();
    return !n.prefix_title.trim() && !n.suffix_title.trim() && (!given || given === data.names[0]?.given.trim());
  }

  /** U ženy je rodné příjmení vždy pod příjmením („rozená …“), bez přidávání přes Další jméno.
   *  Patří k němu první rodné příjmení bez vlastního křestního jména a titulů; dokud není
   *  vyplněné, v datech není (prázdná jména jádro při uložení vynechá). */
  const female = $derived(data.sex === "Female");
  const inlineBirth = $derived(female ? data.names.findIndex((n, i) => i > 0 && n.kind === "Birth" && surnameOnly(n)) : -1);
  function getBirthSurname(): string {
    return inlineBirth >= 0 ? data.names[inlineBirth].surname : "";
  }
  function setBirthSurname(v: string) {
    if (inlineBirth >= 0) data.names[inlineBirth].surname = v;
    else if (v) data.names.push({ ...emptyName("Birth"), surname: v });
  }
  const addableNames = $derived(NAME_KINDS.slice(1).filter((k) => !(female && k.kind === "Birth")));

  // muži nedostanou v nabídce příjmení ženské tvary na -ová (seznam je v hlavním okně)
  const surnameList = $derived(data.sex === "Male" ? "sg-surname-male" : data.sex === "Female" ? "sg-surname-female" : "sg-surname");

  function customLabel(kind: string): string | null {
    const m = /^custom(\d)$/.exec(kind);
    return m ? customLabels[Number(m[1]) - 1] || null : null;
  }

  let noteText = $state("");
  let registryText = $state("");
  /** Poznámky otevřené ve velkém okně: kde v něm bude kurzor. */
  let notesCaret = $state<number | null>(null);
  /** Pole Matriky ukázané odkazem „+ Matriky“, nebo už upravované (smazáním textu nezmizí
   *  pod rukama). Vyplněné se ukazuje vždy, a používá-li ho rodokmen, i prázdné. */
  let registryOpen = $state(false);
  $effect.pre(() => {
    // Poznámky se ve formuláři upravují jako jeden text na druh.
    noteText = data.notes.filter((n) => n.kind !== "registry").map((n) => n.text).join("\n\n");
    registryText = data.notes.filter((n) => n.kind === "registry").map((n) => n.text).join("\n\n");
  });

  function syncNotes() {
    data.notes = [
      ...(noteText.trim() ? [{ kind: "note", text: noteText }] : []),
      ...(registryText.trim() ? [{ kind: "registry", text: registryText }] : []),
    ];
  }

  /** Alt+Enter v poznámkách otevře velké okno na stejném místě textu (viz rowKeys). */
  function notesKey(e: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) {
    if (e.key !== "Enter" || !e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || e.isComposing) return;
    e.preventDefault();
    notesCaret = e.currentTarget.selectionStart;
  }

  let addingName = $state("");
  let addingAttribute = $state("");
  let attributeRows = $state<HTMLDivElement>();

  /** Nový údaj se zařadí na své místo mezi ostatní, proto do něj hned skočí kurzor. */
  async function addAttribute(kind: string) {
    const at = attributePosition(data.attributes, kind);
    data.attributes.splice(at, 0, { kind, value: "" });
    await tick();
    attributeRows?.querySelectorAll<HTMLInputElement>(".attr > input")[at]?.focus();
  }

  // Zemřelá osoba nežije: s vyplněným úmrtím nebo pohřbem se zaškrtnutí zruší samo
  // a znovu zaškrtnout nejde (jádro to při uložení hlídá také).
  const hasDeath = $derived(
    data.events.some(
      (e) =>
        (e.kind === "death" || e.kind === "burial") &&
        (e.date.trim() || e.place.trim() || e.description.trim() || e.details.some((d) => d.value.trim())),
    ),
  );
  // Narození před víc lety, než je nejvyšší věk v mezích kontrol, znamená, že osoba už nežije.
  const maxAge = loadLimits().max_age;
  const birthAge = $derived.by(() => {
    const birth = data.events.find((e) => (e.kind === "birth" || e.kind === "baptism") && e.date.trim());
    const year = yearNumber(birth?.date, 9) ?? 0;
    // „194“ je při psaní nejspíš začátek roku 1940, rok před 1000 platí až po opuštění políčka
    if (year < 1000 && quiet.typing) return null;
    return year > 0 ? new Date().getFullYear() - year : null;
  });
  const longAgo = $derived(birthAge !== null && birthAge > maxAge);
  // Nový příbuzný: „žijící“ podle dat rodiny, po zapsání narození podle něj (stejná mez jako
  // living_limit v jádře). Jakmile ho uživatel zaškrtne nebo odškrtne sám, už se nemění.
  let livingChosen = $state(false);
  $effect(() => {
    if (relativeLongAgo === null || livingChosen || hasDeath || longAgo) return;
    data.living = birthAge === null ? !relativeLongAgo : birthAge <= Math.max(1, maxAge - 10);
  });

  // Neurčené pohlaví se odhadne z dopsaného jména, dokud ho uživatel nezvolí sám.
  const sexGuess = createSexGuess();
  function nameDone(n: Name, i: number, field: "given" | "surname") {
    // příjmení na -á (Nováková) určí ženu jen u neurčeného pohlaví (odhad v guess.ts);
    // otci nebo synovi, kterému se vybere ženský tvar, pohlaví nezmění
    if (field === "surname") sexGuess.surnameEdited();
    if (i !== 0 || frozen || sexLocked) return;
    sexGuess.apply(data, n);
  }
  $effect(() => {
    if (hasDeath || longAgo) data.living = false;
  });
</script>

{#snippet sexRow()}
  <!-- skupina bez fieldset/legend: legendu kreslí WebKit na vlastní řádek nad volbami -->
  <div class="row sex" role="group" aria-label={t().editor.sex}>
    <span class="sex-label">{t().editor.sex}</span>
    <label title={sexLocked ? sexLock : undefined}><input type="radio" onchange={() => sexGuess.chosen(data)} bind:group={data.sex} value="Male" disabled={frozen || (sexLocked && original !== "Male")} /> {t().editor.male}</label>
    <label title={sexLocked ? sexLock : undefined}><input type="radio" onchange={() => sexGuess.chosen(data)} bind:group={data.sex} value="Female" disabled={frozen || (sexLocked && original !== "Female")} /> {t().editor.female}</label>
    <label title={sexLocked ? sexLock : undefined}><input type="radio" onchange={() => sexGuess.chosen(data)} bind:group={data.sex} value={null} disabled={frozen || sexLocked} /> {t().editor.unknownSex}</label>
    <!-- pohlaví nejde změnit kvůli partnerovi nebo dětem; ne zámek osoby, proto ⓘ místo zámku -->
    {#if sexLocked}<InfoTip text={sexLock ?? ""} data-sex-info />{/if}
    <!-- pohromadě: v užším sloupci se zalomí obě zaškrtnutí -->
    <span class="row flags">
      <label title={hasDeath || longAgo ? t().editor.livingDead : undefined}><input type="checkbox" bind:checked={data.living} onchange={() => (livingChosen = true)} disabled={frozen || hasDeath || longAgo} /> {t().editor.living}</label>
      {#if !compact}<label><input type="checkbox" bind:checked={data.locked} disabled={treeFile.readOnly} /> {t().editor.locked}</label>{/if}
    </span>
  </div>
{/snippet}
{#snippet namesBlock()}
    {#each data.names as n, i (i)}
      {#if i !== inlineBirth}
      <div class="name-row" use:rowKeys>
      <div class="name-head">
        <span class="label">{NAME_KINDS.find((k) => k.kind === n.kind)?.label}</span>
        {#if i === 0}
          <!-- co patří do příjmení: najetím myší (při psaní nic nepřekrývá nabídku příjmení) -->
          <InfoTip text={t().editor.surnameHint} data-surname-info tabindex={-1} data-side="row" />
        {/if}
        {#if i > 0}<button class="icon" tabindex="-1" data-row-remove title={t().editor.removeName} onclick={() => data.names.splice(i, 1)}>✕</button>{/if}
      </div>
      {#if surnameOnly(n)}
        <!-- rodné příjmení a příjmení po sňatku: tituly a jméno má osoba jen jedny -->
        <div class="name single">
          <input bind:value={n.surname} placeholder={t().editor.surname} list={surnameList} />
        </div>
      {:else}
        <div class="name">
          <input class="title" bind:value={n.prefix_title} placeholder={t().editor.prefixTitle} list="sg-prefix" />
          <input bind:value={n.given} placeholder={t().editor.given} list="sg-given" onchange={() => nameDone(n, i, "given")} />
          <input class="surname" bind:value={n.surname} placeholder={t().editor.surname} list={surnameList} onchange={() => nameDone(n, i, "surname")} />
          <input class="title" bind:value={n.suffix_title} placeholder={t().editor.suffixTitle} list="sg-suffix" />
        </div>
      {/if}
      {#if i === 0 && (female || !compact)}
        <!-- řádek pod hlavním jménem: vlevo Další jméno, u ženy vpravo rodné příjmení
             („Marie Nováková, rozená Adamová“) -->
        <div class="name single under" data-birth-surname={female ? "" : undefined}>
          {#if female}
            <span class="label born" title={t().editor.nameBirth}>{t().editor.bornAs}</span>
            <input bind:value={getBirthSurname, setBirthSurname} placeholder={t().editor.nameBirth} list={surnameList} aria-label={t().editor.nameBirth} />
          {/if}
          {#if !compact}
            <select
              class="add-name"
              bind:value={addingName}
              onchange={() => {
                if (addingName) data.names.push(emptyName(addingName as Name["kind"]));
                addingName = "";
              }}
            >
              <option value="">{t().editor.addName}</option>
              {#each addableNames as k}<option value={k.kind}>{k.label}</option>{/each}
            </select>
          {/if}
        </div>
      {/if}
      </div>
      {/if}
    {/each}
{/snippet}
{#snippet eventsBlock()}
    <EventsEditor bind:events={data.events} kinds={PERSON_EVENT_KINDS} {warnings} exclude={compact ? [] : PERIOD_KINDS} collapsible={collapsibleEvents} living={data.living} offerLinks={!data.person} />
{/snippet}
{#snippet periodsBlock()}
      {#each PERIOD_KINDS as kind}<PeriodsEditor bind:events={data.events} {kind} {warnings} />{/each}
{/snippet}
{#snippet attrsBlock()}
      <div class="attrs" bind:this={attributeRows}>
      {#each data.attributes as a, i (i)}
        <div class="attr" use:rowKeys>
          <span class="label">
            {attributeLabel(a.kind, customLabel(a.kind))}
            {#if onedited && /^custom\d$/.test(a.kind)}
              <button class="icon rename" tabindex="-1" title={t().editor.nameCustom} onclick={() => (naming = Number(a.kind.slice(6)))}>✎</button>
            {/if}
          </span>
          <input bind:value={a.value} list="sg-attr-{a.kind}" />
          <button class="icon" tabindex="-1" data-row-remove title={t().editor.removeDetail} onclick={() => data.attributes.splice(i, 1)}>✕</button>
        </div>
      {/each}
      </div>
      <select
        bind:value={addingAttribute}
        onchange={() => {
          if (addingAttribute) addAttribute(addingAttribute);
          addingAttribute = "";
        }}
      >
        <option value="">{t().editor.addDetail}</option>
        {#each kinds as k}<option value={k}>{attributeLabel(k, customLabel(k))}</option>{/each}
      </select>
      {#if onedited}
        <button class="link" onclick={() => (naming = null)}>{t().editor.customNames}</button>
      {/if}
{/snippet}
{#snippet enlargeNotes()}
  <button class="link enlarge" tabindex="-1" title={fieldsTx().enlargeTitle} aria-label={fieldsTx().enlarge} onclick={() => (notesCaret = 0)}><Icon name="enlarge" /></button>
{/snippet}
{#snippet notesField()}
      <textarea rows="4" bind:value={noteText} oninput={syncNotes} onkeydown={notesKey} onclick={openLinkAt} aria-label={t().editor.notes}></textarea>
      <NoteLinks text={noteText} />
{/snippet}
{#snippet notesBlock()}
{@render notesField()}
      <!-- Matriky (volný text z Ancestry 1) u všech osob, jakmile je má v rodokmenu
           vyplněné aspoň jedna; jinak malý odkaz, doporučená cesta jsou prameny u událostí -->
      {#if usesRegistry || registryOpen || registryText.trim()}
        <h3 class="sub">{t().editor.registry}</h3>
        <textarea rows="2" bind:value={registryText} oninput={() => ((registryOpen = true), syncNotes())} onclick={openLinkAt} placeholder={t().editor.registryPlaceholder}></textarea>
        <NoteLinks text={registryText} />
      {/if}
      {#if searchOpen || data.searches?.length}
        <SearchLog bind:searches={() => data.searches ?? [], (v) => (data.searches = v)} events={data.events} adding={searchOpen} onclose={() => (searchOpen = false)} />
      {/if}
      {@const registryLink = !(usesRegistry || registryOpen || registryText.trim())}
      {@const searchLink = !searchOpen && !data.searches?.length}
      {#if registryLink || searchLink}
        <div class="more">
          {#if registryLink}<button class="link" title={t().editor.addRegistryTitle} onclick={() => (registryOpen = true)}>{t().editor.addRegistry}</button>{/if}
          {#if searchLink}<button class="link" data-open-search title={searchTx().openTitle} onclick={() => (searchOpen = true)}>{searchTx().open}</button>{/if}
        </div>
      {/if}
      <h3 class="sub">{sourcesTx().personSources}</h3>
      <div class="citations"><RecordRows bind:citations={data.citations} event={null} /></div>
{/snippet}

<RecordWindow host={records} />
{#snippet notices()}
  {#if general.length}
    <ul class="warnings">
      {#each general as w}<li>⚠ {w.message}</li>{/each}
    </ul>
  {/if}
  {#if frozen && !lockFreezes}<p class="locked-note">🔒 {frozenNote}</p>{/if}
{/snippet}
{#if panels}
  {@const slot = panels.slot}
  <!-- na kartě osoby: samostatné rámečky s nadpisy (Osoba, Události, Bydliště …, Další údaje, Poznámky);
       do sloupců karty je umístí akce slot -->
  <section class="pane" data-pane="person" use:slot={"person"} use:quiet.watch>
    <h2 class="pane-title">{t().editor.personPane}</h2>
    {@render panels.status()}
    {@render notices()}
    {@render sexRow()}
    <fieldset class="body" disabled={frozen} title={frozen ? frozenNote : undefined}>
      <div class="names">{@render namesBlock()}</div>
      <GroupsEditor bind:groups={data.groups} />
      <!-- portrét se na kartě mění kliknutím na něj v záhlaví (PortraitMenu) -->
    </fieldset>
  </section>
  <section class="pane" data-pane="events" use:slot={"events"} use:quiet.watch>
    <h2 class="pane-title">{t().editor.events}</h2>
    <fieldset class="body" disabled={frozen}>{@render eventsBlock()}</fieldset>
  </section>
  <section class="pane" data-pane="periods" use:slot={"periods"} use:quiet.watch>
    <h2 class="pane-title">{t().editor.periodsPane}</h2>
    <fieldset class="body" disabled={frozen}><div>{@render periodsBlock()}</div></fieldset>
  </section>
  <section class="pane" data-pane="details" use:slot={"details"} use:quiet.watch>
    <h2 class="pane-title">{t().editor.otherDetails}</h2>
    <fieldset class="body" disabled={frozen}><div>{@render attrsBlock()}</div></fieldset>
  </section>
  <section class="pane" data-pane="notes" use:slot={"notes"} use:quiet.watch>
    <h2 class="pane-title">{t().editor.notes}</h2>
    <!-- mimo fieldset: číst ve velkém okně jde i u uzamčené osoby -->
    {@render enlargeNotes()}
    <fieldset class="body" disabled={frozen}><div>{@render notesBlock()}</div></fieldset>
  </section>
{:else}
<div class="form" use:enterNext use:quiet.watch>
  {@render notices()}
  {@render sexRow()}

  <fieldset class="body" disabled={frozen} title={frozen ? frozenNote : undefined}>
  <section class="names">
{@render namesBlock()}
  </section>

  <GroupsEditor bind:groups={data.groups} />
  <PortraitEditor bind:data />

  <section>
    <h3>{t().editor.events}</h3>
{@render eventsBlock()}
  </section>

  {#if !compact}
    <section>
{@render periodsBlock()}
    </section>
  {/if}

  {#if !compact}
    <section>
      <h3>{t().editor.otherDetails}</h3>
{@render attrsBlock()}
    </section>
  {/if}

  <!-- u nového příbuzného jen volný text, Matriky a prameny k osobě se doplňují na kartě -->
  <section class="notes">
    <h3>{t().editor.notes}</h3>
    {@render enlargeNotes()}
{#if compact}{@render notesField()}{:else}{@render notesBlock()}{/if}
  </section>
  </fieldset>
</div>
{/if}

{#if notesCaret !== null}
  <NotesWindow
    bind:text={noteText}
    name={[data.names[0]?.given, data.names[0]?.surname].filter((x) => x?.trim()).join(" ")}
    readonly={frozen}
    caret={notesCaret}
    oninput={syncNotes}
    onclose={() => (notesCaret = null)}
  />
{/if}
{#if naming !== false && onedited}
  <CustomLabelsDialog labels={customLabels} apply={onedited} canMove={lockFreezes} focus={naming} onclose={() => (naming = false)} />
{/if}

<style>
  .warnings {
    margin: 0; padding: 0.5rem 0.75rem; list-style: none; border-radius: 0.4rem; font-size: 0.85rem;
    background: var(--warn-bg); color: var(--warn-ink); border: 1px solid var(--warn-border);
  }
  /* jen pro klávesové zkratky řádku, na rozložení nemá vliv */
  .name-row { display: contents; }
  .form { display: flex; flex-direction: column; gap: 1rem; }
  /* rámečky na kartě osoby (stejné jako ostatní oddíly karty) */
  .pane {
    position: relative; display: flex; flex-direction: column; gap: 0.75rem; min-width: 0;
    padding: 1rem 1.25rem; border: 1px solid var(--border); border-radius: var(--radius-lg);
    background: var(--panel); box-shadow: var(--shadow-sm);
  }
  .pane-title {
    margin: 0; padding-bottom: 0.4rem; border-bottom: 2px solid color-mix(in srgb, var(--accent) 22%, var(--border));
    font-size: 0.75rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--accent);
  }
  fieldset { border: none; padding: 0; margin: 0; min-width: 0; }
  .body { display: flex; flex-direction: column; gap: 1rem; }
  .body:disabled { opacity: 0.6; }
  .locked-note {
    margin: 0; padding: 0.5rem 0.75rem; border-radius: 0.4rem; font-size: 0.85rem;
    background: var(--warn-bg); color: var(--warn-ink); border: 1px solid var(--warn-border);
  }
  .citations { display: flex; flex-direction: column; gap: 0.3rem; }
  .sex-label { color: var(--muted); }
  .row { display: flex; gap: 0.9rem; align-items: center; flex-wrap: wrap; }
  .flags { margin-left: auto; }
  h3 { margin: 0 0 0.4rem; font-size: 0.9rem; }
  .label { color: var(--muted); font-size: 0.85rem; }
  .name-head { display: flex; align-items: center; gap: 0.25rem; margin-top: 0.3rem; }
  .name { display: grid; grid-template-columns: 5rem 1fr 1fr 5rem; gap: 0.4rem; margin-bottom: 0.4rem; }
  .name input { min-width: 0; }
  /* rodné příjmení a příjmení po sňatku: jediné pole pod příjmením, stejně široké jako příjmení s titulem za */
  .name.single input { grid-column: 3 / 5; }
  /* „rozená“ u rodného příjmení ženy: zarovnané doprava pod křestním jménem */
  .names { container-type: inline-size; }
  .name.under { align-items: center; }
  .name.under > * { grid-row: 1; }
  .born { grid-column: 2; justify-self: end; padding-right: 0.2rem; }
  .add-name { grid-column: 1 / 3; justify-self: start; }
  /* v úzkém sloupci se nabídka vedle „rozená“ nevejde, zůstane pod ním */
  @container (max-width: 29rem) {
    .name.under > .born ~ .add-name { grid-column: 1 / -1; grid-row: 2; }
  }
  .attr { display: grid; grid-template-columns: 9rem 1fr auto; gap: 0.4rem; align-items: center; margin-bottom: 0.3rem; }
  textarea { width: 100%; box-sizing: border-box; resize: vertical; margin-bottom: 0.5rem; }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0 0.5rem; font-size: 0.85rem; }
  /* ikonka velkého okna vpravo na řádku nadpisu Poznámky */
  .notes { position: relative; }
  .enlarge { position: absolute; right: 0; top: 0; padding: 0.2rem; }
  .pane > .enlarge { right: 1.05rem; top: 0.8rem; }
  .more { display: flex; flex-wrap: wrap; gap: 0.2rem 1.2rem; margin-bottom: 0.9rem; }
  .more .link { padding: 0; }
  /* podnadpisy v Poznámkách stejně jako popisky Pohlaví a Jméno v rámečku Osoba */
  h3.sub { margin: 0.4rem 0 0.3rem; font-size: 1rem; font-weight: 400; color: var(--muted); }
  .rename { font-size: 0.8rem; padding: 0 0.2rem; }
</style>
