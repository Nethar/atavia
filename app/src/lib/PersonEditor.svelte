<script lang="ts">
  import { untrack } from "svelte";
  import { enterNext } from "./enterNext";
  import { t } from "$lib/i18n";
  // Formulář úprav osoby: pohlaví, jména, události, další údaje a poznámky.
  import EventsEditor from "./EventsEditor.svelte";
  import GroupsEditor from "./features/groups/GroupsEditor.svelte";
  import PortraitEditor from "./features/media/PortraitEditor.svelte";
  import CitationsEditor from "./features/sources/CitationsEditor.svelte";
  import { tx as sourcesTx } from "./features/sources/texts";
  import PeriodsEditor from "./features/person-fields/PeriodsEditor.svelte";
  import CustomLabelsDialog from "./features/person-fields/CustomLabelsDialog.svelte";
  import { PERIOD_KINDS } from "./features/person-fields/periods";
  import { emptyName } from "./edit";
  import { loadLimits } from "./features/check-limits/limits";
  import { ATTRIBUTE_KINDS, PERSON_EVENT_KINDS, attributeLabel } from "./labels";
  import type { Edited, Name, PersonData, Warning } from "./types";

  let {
    data = $bindable(),
    customLabels = [],
    compact = false,
    check,
    sexLock = null,
    onedited,
    lockFreezes = false,
    collapsibleEvents = false,
    panels = false,
  }: {
    data: PersonData;
    customLabels?: string[];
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
    panels?: boolean;
  } = $props();
  let naming = $state<number | null | false>(false);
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
  const frozen = $derived((wasLocked || lockFreezes) && data.locked);

  let warnings = $state<Warning[]>([]);
  let checkTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const snapshot = $state.snapshot(data) as PersonData;
    if (!check) return;
    clearTimeout(checkTimer);
    checkTimer = setTimeout(async () => {
      warnings = await check(snapshot).catch(() => []);
    }, 300);
    return () => clearTimeout(checkTimer);
  });
  const general = $derived(warnings.filter((w) => w.event === null));

  const NAME_KINDS: { kind: Name["kind"]; label: string }[] = [
    { kind: "Primary", get label() { return t().editor.namePrimary; } },
    { kind: "Birth", get label() { return t().editor.nameBirth; } },
    { kind: "Married", get label() { return t().editor.nameMarried; } },
    { kind: "Nickname", get label() { return t().editor.nameNickname; } },
  ];

  const attributeKinds = $derived([
    ...ATTRIBUTE_KINDS,
    ...customLabels.map((_, i) => `custom${i + 1}`),
  ]);

  /** Rodné příjmení a příjmení po sňatku mají jen pole pro příjmení. Celé jméno se ukáže jen
   *  u starších dat, kde je v nich jiné křestní jméno nebo titul, aby se nic neschovalo. */
  function surnameOnly(n: Name): boolean {
    if (n.kind !== "Birth" && n.kind !== "Married") return false;
    const given = n.given.trim();
    return !n.prefix_title.trim() && !n.suffix_title.trim() && (!given || given === data.names[0]?.given.trim());
  }

  let surnameHelp = $state(false);
  // muži nedostanou v nabídce příjmení ženské tvary na -ová (seznam je v hlavním okně)
  const surnameList = $derived(data.sex === "Male" ? "sg-surname-male" : "sg-surname");

  function customLabel(kind: string): string | null {
    const m = /^custom(\d)$/.exec(kind);
    return m ? customLabels[Number(m[1]) - 1] || null : null;
  }

  let noteText = $state("");
  let registryText = $state("");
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

  let addingName = $state("");
  let addingAttribute = $state("");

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
  const longAgo = $derived.by(() => {
    const birth = data.events.find((e) => e.kind === "birth" || e.kind === "baptism");
    const year = Number(/\b(\d{4})\b/.exec(birth?.date ?? "")?.[1]);
    return year > 0 && year < new Date().getFullYear() - maxAge;
  });

  /** Příjmení na „-á“ (Nováková, Malá) je ženské: pohlaví se samo přepne jako v Ancestry 1. */
  function surnameDone(n: Name) {
    const s = n.surname.trim();
    if (n.kind !== "Primary" || s.length < 2 || !s.endsWith("á") || data.sex === "Female") return;
    if (frozen || sexLocked) return;
    data.sex = "Female";
  }
  $effect(() => {
    if (hasDeath || longAgo) data.living = false;
  });
</script>

{#snippet sexRow()}
  <fieldset class="row sex">
    <legend>{t().editor.sex}</legend>
    <label title={sexLocked ? sexLock : undefined}><input type="radio" bind:group={data.sex} value="Male" disabled={frozen || (sexLocked && original !== "Male")} /> {t().editor.male}</label>
    <label title={sexLocked ? sexLock : undefined}><input type="radio" bind:group={data.sex} value="Female" disabled={frozen || (sexLocked && original !== "Female")} /> {t().editor.female}</label>
    <label title={sexLocked ? sexLock : undefined}><input type="radio" bind:group={data.sex} value={null} disabled={frozen || sexLocked} /> {t().editor.unknownSex}</label>
    <!-- pohlaví nejde změnit kvůli partnerovi nebo dětem; ne zámek osoby, proto ⓘ místo zámku -->
    {#if sexLocked}<span class="lock-note" title={sexLock}>ⓘ</span>{/if}
    <span class="spacer"></span>
    <label title={hasDeath || longAgo ? t().editor.livingDead : undefined}><input type="checkbox" bind:checked={data.living} disabled={frozen || hasDeath || longAgo} /> {t().editor.living}</label>
    {#if !compact}<label><input type="checkbox" bind:checked={data.locked} /> {t().editor.locked}</label>{/if}
  </fieldset>
{/snippet}
{#snippet namesBlock()}
    {#each data.names as n, i (i)}
      <div class="name-head">
        <span class="label">{NAME_KINDS.find((k) => k.kind === n.kind)?.label}</span>
        {#if i === 0}
          <!-- co patří do příjmení: najetím nebo kliknutím (při psaní nic nepřekrývá nabídku příjmení) -->
          <span class="hint-wrap">
            <button type="button" class="info" title={t().editor.surnameHint} aria-label={t().editor.surnameHint} aria-expanded={surnameHelp} onclick={() => (surnameHelp = !surnameHelp)} data-surname-info>ⓘ</button>
            {#if surnameHelp}<span class="surname-hint" role="note" data-surname-hint>{t().editor.surnameHint}</span>{/if}
          </span>
        {/if}
        {#if i > 0}<button class="icon" title={t().editor.removeName} onclick={() => data.names.splice(i, 1)}>✕</button>{/if}
      </div>
      {#if surnameOnly(n)}
        <!-- rodné příjmení a příjmení po sňatku: tituly a jméno má osoba jen jedny -->
        <div class="name single">
          <input bind:value={n.surname} placeholder={t().editor.surname} list={surnameList} />
        </div>
      {:else}
        <div class="name">
          <input class="title" bind:value={n.prefix_title} placeholder={t().editor.prefixTitle} list="sg-prefix" />
          <input bind:value={n.given} placeholder={t().editor.given} list="sg-given" />
          <input class="surname" bind:value={n.surname} placeholder={t().editor.surname} list={surnameList} onchange={() => surnameDone(n)} />
          <input class="title" bind:value={n.suffix_title} placeholder={t().editor.suffixTitle} list="sg-suffix" />
        </div>
      {/if}
    {/each}
    {#if !compact}
      <select
        bind:value={addingName}
        onchange={() => {
          if (addingName) data.names.push(emptyName(addingName as Name["kind"]));
          addingName = "";
        }}
      >
        <option value="">{t().editor.addName}</option>
        {#each NAME_KINDS.slice(1) as k}<option value={k.kind}>{k.label}</option>{/each}
      </select>
    {/if}
{/snippet}
{#snippet eventsBlock()}
    <EventsEditor bind:events={data.events} kinds={PERSON_EVENT_KINDS} {warnings} exclude={compact ? [] : PERIOD_KINDS} collapsible={collapsibleEvents} />
{/snippet}
{#snippet periodsBlock()}
      {#each PERIOD_KINDS as kind}<PeriodsEditor bind:events={data.events} {kind} {warnings} />{/each}
{/snippet}
{#snippet attrsBlock()}
      {#each data.attributes as a, i (i)}
        <div class="attr">
          <span class="label">
            {attributeLabel(a.kind, customLabel(a.kind))}
            {#if onedited && /^custom\d$/.test(a.kind)}
              <button class="icon rename" title={t().editor.nameCustom} onclick={() => (naming = Number(a.kind.slice(6)))}>✎</button>
            {/if}
          </span>
          <input bind:value={a.value} list="sg-attr-{a.kind}" />
          <button class="icon" title={t().editor.removeDetail} onclick={() => data.attributes.splice(i, 1)}>✕</button>
        </div>
      {/each}
      <select
        bind:value={addingAttribute}
        onchange={() => {
          if (addingAttribute) data.attributes.push({ kind: addingAttribute, value: "" });
          addingAttribute = "";
        }}
      >
        <option value="">{t().editor.addDetail}</option>
        {#each attributeKinds as k}<option value={k}>{attributeLabel(k, customLabel(k))}</option>{/each}
      </select>
      {#if onedited}
        <button class="link" onclick={() => (naming = null)}>{t().editor.customNames}</button>
      {/if}
{/snippet}
{#snippet notesBlock()}
      <textarea rows="4" bind:value={noteText} oninput={syncNotes}></textarea>
      <h3>{t().editor.registry}</h3>
      <textarea rows="2" bind:value={registryText} oninput={syncNotes} placeholder={t().editor.registryPlaceholder}></textarea>
      <h3>{sourcesTx().personSources}</h3>
      <div class="citations"><CitationsEditor bind:citations={data.citations} /></div>
{/snippet}

<div class="form" use:enterNext>
  {#if general.length}
    <ul class="warnings">
      {#each general as w}<li>⚠ {w.message}</li>{/each}
    </ul>
  {/if}
  {#if frozen && !lockFreezes}<p class="locked-note">🔒 {t().editor.lockedNote}</p>{/if}
{#if panels}
  <!-- na kartě osoby: samostatné rámečky s nadpisy (Osoba, Události, Bydliště …, Další údaje, Poznámky) -->
  <section class="pane" data-pane="person">
    <h2 class="pane-title">{t().editor.personPane}</h2>
    {@render sexRow()}
    <fieldset class="body" disabled={frozen} title={frozen ? t().editor.lockedNote : undefined}>
      <div>{@render namesBlock()}</div>
      <GroupsEditor bind:groups={data.groups} />
      <PortraitEditor bind:data />
    </fieldset>
  </section>
  <section class="pane" data-pane="events">
    <h2 class="pane-title">{t().editor.events}</h2>
    <fieldset class="body" disabled={frozen}>{@render eventsBlock()}</fieldset>
  </section>
  {#if !compact}
    <section class="pane" data-pane="periods">
      <h2 class="pane-title">{t().editor.periodsPane}</h2>
      <fieldset class="body" disabled={frozen}><div>{@render periodsBlock()}</div></fieldset>
    </section>
    <section class="pane" data-pane="details">
      <h2 class="pane-title">{t().editor.otherDetails}</h2>
      <fieldset class="body" disabled={frozen}><div>{@render attrsBlock()}</div></fieldset>
    </section>
    <section class="pane" data-pane="notes">
      <h2 class="pane-title">{t().editor.notes}</h2>
      <fieldset class="body" disabled={frozen}><div>{@render notesBlock()}</div></fieldset>
    </section>
  {/if}
  {:else}
  {@render sexRow()}

  <fieldset class="body" disabled={frozen} title={frozen ? t().editor.lockedNote : undefined}>
  <section>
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

    <section>
      <h3>{t().editor.notes}</h3>
{@render notesBlock()}
    </section>
  {/if}
  </fieldset>
  {/if}
</div>

{#if naming !== false && onedited}
  <CustomLabelsDialog labels={customLabels} apply={onedited} focus={naming} onclose={() => (naming = false)} />
{/if}

<style>
  .warnings {
    margin: 0; padding: 0.5rem 0.75rem; list-style: none; border-radius: 0.4rem; font-size: 0.85rem;
    background: var(--warn-bg); color: var(--warn-ink); border: 1px solid var(--warn-border);
  }
  .form { display: flex; flex-direction: column; gap: 1rem; }
  /* rámečky na kartě osoby (stejné jako ostatní oddíly karty) */
  .pane {
    display: flex; flex-direction: column; gap: 0.75rem; min-width: 0;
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
  legend { float: left; margin-right: 0.75rem; color: var(--muted); }
  .row { display: flex; gap: 0.9rem; align-items: center; flex-wrap: wrap; }
  .spacer { flex: 1; }
  h3 { margin: 0 0 0.4rem; font-size: 0.9rem; }
  .label { color: var(--muted); font-size: 0.85rem; }
  .name-head { display: flex; align-items: center; gap: 0.25rem; margin-top: 0.3rem; }
  .name { display: grid; grid-template-columns: 5rem 1fr 1fr 5rem; gap: 0.4rem; margin-bottom: 0.4rem; }
  .name input { min-width: 0; }
  /* rodné příjmení a příjmení po sňatku: jediné pole pod příjmením, stejně široké jako příjmení s titulem za */
  .name.single input { grid-column: 3 / 5; }
  /* ⓘ u jména: rada, co patří do příjmení, jako bublina (karta se neposune) */
  .hint-wrap { position: relative; display: inline-flex; }
  .info { border: none; background: transparent; padding: 0 0.15rem; color: var(--muted); cursor: help; font-size: 0.95rem; }
  .surname-hint {
    position: absolute; top: calc(100% + 0.2rem); left: 0; width: 22rem; max-width: 70vw; z-index: 5; margin: 0;
    padding: 0.35rem 0.55rem; font-size: 0.8rem; color: var(--ink); background: var(--panel);
    border: 1px solid var(--border-strong); border-radius: var(--radius); box-shadow: var(--shadow-sm);
  }
  .attr { display: grid; grid-template-columns: 9rem 1fr auto; gap: 0.4rem; align-items: center; margin-bottom: 0.3rem; }
  textarea { width: 100%; box-sizing: border-box; resize: vertical; margin-bottom: 0.5rem; }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0 0.5rem; font-size: 0.85rem; }
  .rename { font-size: 0.8rem; padding: 0 0.2rem; }
  .lock-note { font-size: 0.95rem; color: var(--muted); cursor: help; }
</style>
