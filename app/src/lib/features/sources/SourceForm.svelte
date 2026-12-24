<script lang="ts">
  // Údaje pramene od největšího k nejmenšímu: archiv se signaturou, co v knize je (narození,
  // oddaní, zemřelí, období, obce, svazek), pod tím výsledný název a sbalené Další údaje
  // (původce, odkaz, poznámka).
  // Název skládá Atavia z rozsahu („Matrika N Zhoř 1843–1892, svazek 3“, šedě), dokud ho uživatel nepřepíše;
  // vymazaný se složí znovu. Naopak z napsaného názvu se odhadne rozsah.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, untrack } from "svelte";
  import { tx } from "./texts";
  import OpenLink from "./OpenLink.svelte";
  import { SCOPE_KINDS, emptyScope, isEmptyScope, scopeOfEntry, scopeText, sourceById, sourceLabel, type CitationHeader, type SourceData, type SourceScope } from "./state.svelte";
  import { knownBook } from "./knownBook.svelte";
  import { anythingFilled, composeTitle } from "./titleSync";
  import ArchivePicker from "./ArchivePicker.svelte";
  import ArchiveDialog from "./ArchiveDialog.svelte";

  let {
    data = $bindable(),
    inferred = null,
    onexisting,
    onpage,
    onimage,
    onwebpage,
    eventKind,
    inline = false,
    guess = null,
    onknown,
    declined = null,
  }: {
    data: SourceData;
    /** Rozsah odhadnutý z citací (jen u existujícího pramene). */
    inferred?: SourceScope | null;
    /** Jen u nového pramene: průvodce našel knihu, kterou už rodokmen má, a uživatel ji chce použít. */
    onexisting?: (id: number) => void;
    /** Kniha se zakládá k zápisu: strana z řádku vloženého do názvu („…, fol. 1, č. 4“). */
    onpage?: (page: string) => void;
    /** Číslo snímku ze stránky zkopírované na webu archivu. */
    onimage?: (image: number) => void;
    /** Celá stránka webu archivu vložená do názvu; vrátí, jestli v ní okno zápisu poznalo knihu. */
    onwebpage?: (text: string) => Promise<boolean>;
    /** Událost, ke které se kniha zakládá. */
    eventKind?: string;
    /** Políčka jsou přímo v okně zápisu (ne ve vlastním okně): užší a bez vysvětlivky k rozsahu. */
    inline?: boolean;
    /** Archiv a rozsah předvyplněné podle události: název je smí přepsat, dokud je uživatel nezmění. */
    guess?: Pick<SourceData, "repository" | "scope"> | null;
    /** Vložený řádek popisuje knihu, která už v rodokmenu je: okno zápisu ji rovnou vybere. */
    onknown?: (line: CitationHeader) => void;
    /** Kniha, místo které chce uživatel přesto založit novou; znovu se nenabízí. */
    declined?: number | null;
  } = $props();

  const NO_SCOPE: SourceScope = untrack(() => $state.snapshot(guess?.scope) ?? emptyScope());
  /** Rozsah odhadnutý z názvu. Políčka, která se s ním shodují (nebo jsou prázdná), se při změně
   *  názvu doplní znovu; co uživatel nastavil sám, zůstane. */
  let synced: SourceScope = untrack(() => $state.snapshot(data.scope));
  const compose = (scope: SourceScope, index: boolean) =>
    composeTitle(scope, tx().kindShort, index ? tx().indexWord : tx().registerWord, tx().volumeOf);
  /** Rejstřík: složený název začíná „Index“, ne „Matrika“. */
  let isIndex = untrack(() => !!data.title.trim() && data.title.trim() === compose(data.scope, true));
  /** Název napsal uživatel (jinak ho skládá Atavia a po každé změně rozsahu složí znovu). */
  let ownTitled = $state(untrack(() => !!data.title.trim() && data.title.trim() !== compose(data.scope, isIndex)));
  /** Název, který jsme právě sami zapsali (ten se znovu neodhaduje). */
  let ownTitle: string | null = null;
  /** Rozsah, který formulář sám odhadl z názvu; údaje z archivu mají před odhadem přednost. */
  let titleGuess: SourceScope | null = $state(null);
  let first = untrack(() => !guess);
  let guessed = $state(false);
  let placesText = $state(untrack(() => data.scope.places.join(", ")));

  const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const title = data.title;
    if (title === ownTitle) return;
    clearTimeout(timer);
    // smazaný název o rozsahu nic neříká: vyplněný rozsah zůstane a složí se z něj nový název
    if (!title.trim()) return;
    timer = setTimeout(async () => {
      let g: SourceScope;
      try {
        g = await invoke<SourceScope>("source_guess_scope", { title });
      } catch {
        return; // odhad je jen pomoc
      }
      if (data.title !== title) return;
      const s = data.scope;
      // u existujícího pramene se při otevření nic nemění, jen se zapamatuje, co říká název
      const fill = !(first && !isEmptyScope(s));
      first = false;
      const prev = synced;
      // uložený rozsah název jen upřesní, nikdy nesmaže; smazat jde jen to, co z něj právě vzešlo
      const erase = titleGuess != null;
      let changed = false;
      if (fill && (erase || g.kinds.length) && (same(s.kinds, prev.kinds) || !s.kinds.length) && !same(s.kinds, g.kinds)) {
        s.kinds = g.kinds;
        changed = true;
      }
      const noYears = s.from == null && s.to == null;
      const years = g.from != null || g.to != null;
      if (fill && (erase || years) && ((s.from === prev.from && s.to === prev.to) || noYears) && (s.from !== g.from || s.to !== g.to)) {
        s.from = g.from;
        s.to = g.to;
        changed = true;
      }
      if (fill && (erase || g.places.length) && (same(s.places, prev.places) || !s.places.length) && !same(s.places, g.places)) {
        s.places = g.places;
        placesText = g.places.join(", ");
        changed = true;
      }
      // svazek z názvu se doplní i u pramene uloženého dřív, než pro něj bylo políčko
      if ((fill ? s.volume === prev.volume && (erase || g.volume) : g.volume) && (fill || !s.volume) && s.volume !== g.volume) {
        s.volume = g.volume;
        changed = true;
      }
      synced = ownTitled ? g : NO_SCOPE;
      titleGuess = fill ? g : null;
      if (changed) guessed = !isEmptyScope(s);
    }, 250);
    return () => clearTimeout(timer);
  });

  /** Zapíše složený název. */
  function writeTitle() {
    const next = compose($state.snapshot(data.scope) as SourceScope, isIndex);
    if (next === data.title) return;
    ownTitle = next;
    data.title = next;
  }

  /** Po změně rozsahu složí název znovu; název napsaný uživatelem zůstane, jak je. */
  function syncTitle() {
    guessed = false;
    titleGuess = null;
    if (ownTitled) return;
    synced = NO_SCOPE;
    writeTitle();
  }

  /** První klepnutí do složeného názvu ho celý označí, takže se rovnou přepíše. */
  let freshFocus = false;
  function titleClicked(e: MouseEvent & { currentTarget: HTMLInputElement }) {
    if (freshFocus && !ownTitled) e.currentTarget.select();
    freshFocus = false;
  }

  let pastedPage = $state("");
  type Split = Pick<SourceData, "title" | "call_number" | "repository" | "note">;
  /** Text vložený do názvu, který se rozdělil: políčka před rozdělením a po něm. */
  let split: { before: Split; after: Split } | null = $state(null);
  const splitFields = (): Split => ({
    title: data.title,
    call_number: data.call_number,
    repository: data.repository,
    note: data.note,
  });

  /** Vložený text měl zůstat názvem: vrátí se celý a políčka, která se z něj vyplnila, také. */
  function undoSplit() {
    if (!split) return;
    const { before, after } = split;
    split = null;
    for (const k of ["call_number", "repository", "note"] as const) {
      if (data[k] === after[k]) data[k] = before[k];
    }
    data.title = before.title;
    ownTitled = true;
    if (pastedPage) onpage?.("");
    pastedPage = "";
  }

  /** Do názvu se vložil celý popis zápisu („Gemeinde Solca 1878, V., sign. 12, fol. 1, č. 4“):
   *  signatura a strana patří do svých políček. Co své políčko nemá, zůstane v názvu. */
  async function titlePasted(e: ClipboardEvent) {
    const copied = e.clipboardData?.getData("text/plain").trim() ?? "";
    // celá stránka z webu archivu knihu vyplní znovu, ale jen dokud v ní není nic napsaného ručně
    const untouched = !ownTitled && ![data.call_number, data.author, data.url, data.note].some((x) => x.trim());
    // text se do políčka zapíše až po obsluze události
    await new Promise((r) => setTimeout(r));
    if (e.defaultPrevented) return; // vložila se fotka, ne text
    const text = data.title;
    if (untouched && copied.includes("\n") && (await onwebpage?.(copied))) return;
    const found = await invoke<CitationHeader | null>("citation_header", { text }).catch(() => null);
    if (!found || data.title !== text) return;
    const taken = (["call_number", "repository"] as const).some(
      (k) => found[k] && data[k].trim() && data[k].trim() !== found[k] && !(k === "repository" && data[k] === guess?.repository),
    );
    if (taken || (found.page && !onpage)) return;
    clearTimeout(timer);
    // co uživatel vyplnil ručně, se nezahodí: pak se známá kniha jen nabídne
    if (onknown && found.existing !== null && found.existing !== declined && ![data.author, data.url, data.note].some((x) => x.trim())) {
      onknown(found);
      return;
    }
    const before = splitFields();
    if (found.call_number) data.call_number = found.call_number;
    if (found.repository) data.repository = found.repository;
    if (found.note) data.note = [data.note.trim(), found.note].filter(Boolean).join("\n");
    if (found.page) {
      pastedPage = found.page;
      onpage?.(found.page);
    }
    const entry = await scopeOfEntry(found.title, eventKind);
    if (data.title !== text) return;
    if (!entry) {
      data.title = found.title;
      split = { before, after: splitFields() };
      return;
    }
    // popis zápisu není název knihy: vyplní prázdná políčka a název se z nich složí
    const s = data.scope;
    if (!s.kinds.length) s.kinds = entry.kinds;
    if (s.from == null && s.to == null) s.from = entry.from;
    if (!s.places.length || same(s.places, guess?.scope.places)) {
      s.places = entry.places;
      placesText = entry.places.join(", ");
    }
    if (!s.volume.trim()) s.volume = entry.volume;
    ownTitled = false;
    syncTitle();
    split = { before, after: splitFields() };
  }

  /** Opuštěný prázdný název se složí znovu. Vlastní název bez druhu zápisů („Kronika obce“)
   *  zruší druh předvyplněný podle události. */
  async function titleLeft() {
    const title = data.title;
    if (!title.trim()) return writeTitle();
    const kinds = guess?.scope.kinds;
    if (!ownTitled || !kinds?.length || !same(data.scope.kinds, kinds)) return;
    const g = await invoke<SourceScope>("source_guess_scope", { title }).catch(() => null);
    if (g && !g.kinds.length && data.title === title && same(data.scope.kinds, kinds)) data.scope.kinds = [];
  }

  function toggleKind(k: string) {
    const kinds = data.scope.kinds.includes(k) ? data.scope.kinds.filter((x) => x !== k) : [...data.scope.kinds, k];
    data.scope.kinds = SCOPE_KINDS.filter((x) => kinds.includes(x));
    syncTitle();
  }

  function year(value: string): number | null {
    const n = parseInt(value, 10);
    return Number.isFinite(n) ? n : null;
  }

  function setYear(which: "from" | "to", value: string) {
    const y = year(value);
    data.scope[which] = y;
    // název se mění až s celým letopočtem, ne při psaní „18…“
    if (y == null || y >= 1000) syncTitle();
  }

  function setPlaces(value: string) {
    placesText = value;
    data.scope.places = value.split(/[,;\n]/).map((p) => p.trim()).filter(Boolean);
    syncTitle();
  }

  function setVolume(value: string) {
    data.scope.volume = value;
    syncTitle();
  }

  let archive = $state(false);

  /** Co uživatel opravdu vyplnil: bez názvu složeného Atavií a bez rozsahu odhadnutého z názvu. */
  function filledByUser(): SourceData {
    const now = $state.snapshot(data) as SourceData;
    const s = now.scope;
    // odhad z názvu i předvyplnění podle události mají údaje z archivu nahradit
    const guesses = [titleGuess, guess?.scope].filter((g) => !!g);
    const years = guesses.some((g) => s.from === g.from && s.to === g.to);
    return {
      ...now,
      title: ownTitled ? now.title : "",
      repository: now.repository === guess?.repository ? "" : now.repository,
      scope: {
        kinds: guesses.some((g) => same(s.kinds, g.kinds)) ? [] : s.kinds,
        from: years ? null : s.from,
        to: years ? null : s.to,
        places: guesses.some((g) => same(s.places, g.places)) ? [] : s.places,
        volume: guesses.some((g) => s.volume === g.volume) ? "" : s.volume,
      },
    };
  }

  /** Údaje z průvodce. Název se složí z rozsahu, jen když ho uživatel nenapsal. */
  function fillFromArchive(next: SourceData, index: boolean) {
    isIndex = index;
    clearTimeout(timer);
    first = false;
    data = { ...next, title: data.title };
    placesText = next.scope.places.join(", ");
    guessed = false;
    titleGuess = null;
    if (!ownTitled) {
      synced = NO_SCOPE;
      writeTitle();
    } else {
      // název zůstává uživatelův, nesmí doplněný rozsah znovu přepsat
      ownTitle = data.title;
    }
  }

  /** Co citace vědí navíc: jen údaje, které ve formuláři chybí. */
  const missing = $derived.by((): SourceScope => {
    const s = data.scope;
    if (!inferred) return emptyScope();
    const years = s.from != null || s.to != null;
    return {
      kinds: s.kinds.length ? [] : inferred.kinds,
      from: years ? null : inferred.from,
      to: years ? null : inferred.to,
      places: s.places.length ? [] : inferred.places,
      volume: "",
    };
  });

  function useInferred() {
    const add = $state.snapshot(missing) as SourceScope;
    const s = data.scope;
    if (add.kinds.length) s.kinds = add.kinds;
    if (add.from != null || add.to != null) [s.from, s.to] = [add.from, add.to];
    if (add.places.length) {
      s.places = add.places;
      placesText = add.places.join(", ");
    }
    syncTitle();
  }

  /** Kniha z rodokmenu, která odpovídá tomu, co je zatím vyplněné. Jen se nabídne pod názvem;
   *  jakmile údaje přestanou sedět, nabídka zmizí. */
  let known = $state<number | null>(null);
  let knownTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (!onexisting) return;
    const draft = $state.snapshot(data) as SourceData;
    const skip = declined;
    knownTimer = setTimeout(async () => {
      const mine = knownTimer;
      const found = anythingFilled(draft) ? await knownBook(draft) : null;
      if (mine === knownTimer) known = found && found.id !== skip ? found.id : null;
    }, 500);
    return () => {
      clearTimeout(knownTimer);
      knownTimer = undefined;
    };
  });
  const knownSource = $derived(known === null ? undefined : sourceById(known));

  /** Další údaje se otevřou, jakmile je v nich něco vyplněné (i z archivu). */
  const moreCount = $derived([data.author, data.url, data.note].filter((x) => x.trim()).length);
  const moreFilled = $derived(moreCount > 0);
  let more = $state(false);
  $effect(() => {
    if (moreFilled) more = true;
  });

  /** Po otevření není vybrané žádné pole; klávesa Tab pokračuje od začátku formuláře. */
  let root: HTMLDivElement;
  let titleInput: HTMLInputElement;
  onMount(() => {
    // Nová kniha v okně zápisu: kurzor je v názvu, kam jde rovnou vložit popis knihy. Složený
    // název je označený, vložený text ho tedy nahradí; bez psaní se nezmění.
    if (!inline || ownTitled || data.call_number) return root.focus({ preventScroll: true });
    titleInput.focus({ preventScroll: true });
    titleInput.select();
    freshFocus = false;
  });
</script>

<div class="form" class:inline tabindex="-1" bind:this={root}>
  <div class="two where">
    <label>{tx().repository}<ArchivePicker bind:value={data.repository} /></label>
    <label>{tx().callNumber}<input bind:value={data.call_number} /></label>
  </div>

  <fieldset class="scope" class:guessed>
    <legend>{tx().scopeLegend}</legend>
    <div class="kinds">
      {#each SCOPE_KINDS as k (k)}
        <button
          type="button"
          class="chip"
          class:on={data.scope.kinds.includes(k)}
          aria-pressed={data.scope.kinds.includes(k)}
          onclick={() => toggleKind(k)}
        ><b>{tx().kindShort[k]}</b> {tx().kindName[k]}</button>
      {/each}
    </div>
    <div class="period">
      <label>{tx().period}
        <span class="years">
          <input type="number" min="1000" max="2100" placeholder={tx().periodFrom} value={data.scope.from ?? ""} oninput={(e) => setYear("from", e.currentTarget.value)} />
          –
          <input type="number" min="1000" max="2100" placeholder={tx().periodTo} value={data.scope.to ?? ""} oninput={(e) => setYear("to", e.currentTarget.value)} />
        </span>
      </label>
      <label class="places">{tx().places}
        <input value={placesText} placeholder={tx().placesPlaceholder} list="places" oninput={(e) => setPlaces(e.currentTarget.value)} />
      </label>
      <label class="volume" title={tx().volumeTitle}>{tx().volume}
        <input value={data.scope.volume} placeholder={tx().volumePlaceholder} oninput={(e) => setVolume(e.currentTarget.value)} />
      </label>
    </div>
    {#if guessed}
      <p class="hint">✨ {tx().guessed}</p>
    {:else if !isEmptyScope(missing)}
      <p class="hint">{tx().fromCitations(scopeText(missing))} <button type="button" class="link" onclick={useInferred}>{tx().useInferred}</button></p>
    {:else if !inline}
      <p class="muted">{tx().scopeHint}</p>
    {/if}
  </fieldset>

  <label>{tx().sourceTitle}
    <input
      class="title"
      bind:this={titleInput}
      class:auto={!ownTitled}
      bind:value={data.title}
      placeholder={tx().titlePlaceholder}
      oninput={(e) => {
        ownTitled = !!e.currentTarget.value.trim();
        split = null;
      }}
      onfocus={() => (freshFocus = true)}
      onclick={titleClicked}
      onpaste={titlePasted}
      onblur={titleLeft}
    />
    <span class="title-hint">{pastedPage ? tx().pagePasted(pastedPage) : tx().titleHint}{#if split}{" "}<button type="button" class="link" onclick={undoSplit}>{tx().undoSplit}</button>{/if}</span>
    {#if knownSource}
      <span class="known" role="status">{tx().archiveExisting(sourceLabel(knownSource))} <button type="button" class="link" onclick={() => onexisting?.(knownSource.id)}>{tx().archiveUseExisting}</button></span>
    {/if}
  </label>

  <div class="last">
    <button type="button" class="more" aria-expanded={more} onclick={() => (more = !more)}><span aria-hidden="true">{more ? "▾" : "▸"}</span> {tx().moreFields}{#if !more && moreFilled}{" "}({moreCount}){/if}</button>
    <button type="button" class="more" title={tx().archiveOpenTitle} onclick={() => (archive = true)}>{tx().archiveOpen}</button>
  </div>
  {#if more}
    <label>{tx().author}<input bind:value={data.author} placeholder={tx().authorPlaceholder} /></label>
    <label>{tx().url}<span class="url"><input bind:value={data.url} placeholder="https://…" /><OpenLink url={data.url} /></span></label>
    <label>{tx().note}<textarea rows="2" bind:value={data.note}></textarea></label>
  {/if}
</div>

{#if archive}
  <ArchiveDialog current={filledByUser()} {onexisting} {onimage} onfill={fillFromArchive} onclose={() => (archive = false)} />
{/if}

<style>
  .form { display: flex; flex-direction: column; gap: 0.5rem; }
  label { display: flex; flex-direction: column; gap: 0.15rem; font-size: 0.85rem; color: var(--muted); }
  input, textarea { font-size: 0.95rem; }
  /* nápověda v prázdném políčku se nesmí plést s vyplněnou hodnotou */
  input::placeholder, textarea::placeholder { color: var(--muted); opacity: 0.6; font-style: italic; }
  /* vyplněné údaje normální barvou, název složený Atavií šedě: je to jen návrh
     (`.form label`: silnější než společné pravidlo políček v theme.css) */
  .form label input, .form label textarea { color: var(--ink); }
  .form label .title.auto { color: var(--muted); }
  .form:focus { outline: none; }
  .more { align-self: flex-start; border: none; background: transparent; color: var(--accent); padding: 0.1rem 0; font-size: 0.85rem; }
  .last { display: flex; justify-content: space-between; gap: 1rem; }
  .title-hint { font-size: 0.75rem; color: var(--muted); }
  .known { font-size: 0.8rem; color: var(--ink); }
  .url { display: flex; align-items: center; gap: 0.25rem; }
  .url input { flex: 1; min-width: 0; }
  .two { display: grid; grid-template-columns: 2fr 1fr; gap: 0.5rem; }
  /* fieldset se jinak nezúží pod obsah a v užším okně přeteče */
  .scope { min-width: 0; border: 1px solid var(--border); border-radius: 0.4rem; padding: 0.4rem 0.6rem 0.5rem; margin: 0.2rem 0 0; display: flex; flex-direction: column; gap: 0.4rem; }
  .scope.guessed { border-color: var(--accent); }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  .kinds { display: flex; gap: 0.35rem; flex-wrap: wrap; }
  .chip { border-radius: 1rem; padding: 0.15rem 0.7rem; font-size: 0.85rem; }
  .chip.on { background: var(--accent); color: var(--accent-fg, #fff); border-color: var(--accent); }
  .period { display: grid; grid-template-columns: auto minmax(0, 1fr) 5.5rem; gap: 0.6rem; }
  /* v úzkém sloupci okna zápisu mají dlouhé názvy (archiv, obce) vlastní řádek */
  .inline .two { grid-template-columns: minmax(0, 1fr) 7.5rem; }
  .inline .period { grid-template-columns: minmax(0, 1fr) 5.5rem; }
  .inline .places { grid-column: 1 / -1; grid-row: 2; }
  .places input, .volume input { width: 100%; min-width: 0; box-sizing: border-box; }
  .years { display: flex; align-items: center; gap: 0.3rem; color: var(--muted); }
  .years input { width: 5.5rem; }
  .hint, .muted { margin: 0; font-size: 0.8rem; }
  .hint { color: var(--ink); }
  .muted { color: var(--muted); }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.8rem; }
</style>
